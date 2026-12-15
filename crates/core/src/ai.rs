//! Gemini as a research and writing assistant. Every output is strict JSON, cached per
//! business + task + prompt version, bounded by a daily budget and reviewed by a person.
//! Without a key the rest of the app works exactly as before.
use crate::{AppPaths, Db, Profile, Prospect, Result, Settings, config, invalid};
use regex::{Captures, Regex};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::{collections::BTreeMap, sync::LazyLock, time::Duration};

const SCHEMA: &str = r#"
CREATE TABLE ai_cache(prospect_id TEXT NOT NULL,task TEXT NOT NULL,prompt_version INTEGER NOT NULL,input_hash TEXT NOT NULL,model TEXT NOT NULL,output_json TEXT NOT NULL,sources_json TEXT NOT NULL,created_at TEXT NOT NULL,PRIMARY KEY(prospect_id,task,prompt_version,input_hash));
CREATE INDEX ix_ai_cache_prospect ON ai_cache(prospect_id,task,created_at);
CREATE TABLE ai_usage(day TEXT PRIMARY KEY,calls INTEGER NOT NULL);
CREATE TABLE discovered_contacts(id INTEGER PRIMARY KEY,prospect_id TEXT NOT NULL,channel TEXT NOT NULL,value TEXT NOT NULL,source_url TEXT NOT NULL,confidence TEXT NOT NULL,cited INTEGER NOT NULL,status TEXT NOT NULL DEFAULT 'sin_verificar' CHECK(status IN ('sin_verificar','confirmado','descartado')),created_at TEXT NOT NULL,reviewed_at TEXT,UNIQUE(prospect_id,channel,value));
CREATE INDEX ix_discovered_prospect ON discovered_contacts(prospect_id);
"#;

/// Additive migration 4. Never edit SCHEMA after release: add a migration 5 instead.
pub(crate) fn initialize(c: &Connection) -> Result<()> {
    let checksum = format!("{:x}", Sha1::digest(SCHEMA.as_bytes()));
    match c
        .query_row(
            "SELECT checksum FROM app_migrations WHERE version=4",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        Some(old) if old != checksum => {
            Err(invalid("La migración Rust 4 cambió después de aplicarse"))
        }
        Some(_) => Ok(()),
        None => {
            c.execute_batch(SCHEMA)?;
            c.execute(
                "INSERT INTO app_migrations VALUES (4,?,?)",
                params![checksum, config::now()],
            )?;
            Ok(())
        }
    }
}

/// Model ids go into the request path: lowercase letters, digits, `.` and `-` only.
pub fn model_id_ok(model: &str) -> bool {
    (3..=64).contains(&model.len())
        && model.starts_with("gemini")
        && model
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PromptFile {
    version: u32,
    system: String,
    user: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Contact,
    Brief,
    Rewrite,
    Options,
    Batch,
}
impl Task {
    pub fn id(self) -> &'static str {
        match self {
            Self::Contact => "contacto",
            Self::Brief => "resumen",
            Self::Rewrite => "redaccion",
            Self::Options => "opciones",
            Self::Batch => "lote",
        }
    }
    fn prompt(self) -> &'static PromptFile {
        static CONTACT: LazyLock<PromptFile> = LazyLock::new(|| {
            toml::from_str(include_str!("../../../config/prompts/contacto.toml"))
                .expect("Prompt contacto")
        });
        static BRIEF: LazyLock<PromptFile> = LazyLock::new(|| {
            toml::from_str(include_str!("../../../config/prompts/resumen.toml"))
                .expect("Prompt resumen")
        });
        static REWRITE: LazyLock<PromptFile> = LazyLock::new(|| {
            toml::from_str(include_str!("../../../config/prompts/redaccion.toml"))
                .expect("Prompt redaccion")
        });
        static OPTIONS: LazyLock<PromptFile> = LazyLock::new(|| {
            toml::from_str(include_str!("../../../config/prompts/opciones.toml"))
                .expect("Prompt opciones")
        });
        static BATCH: LazyLock<PromptFile> = LazyLock::new(|| {
            toml::from_str(include_str!("../../../config/prompts/lote.toml")).expect("Prompt lote")
        });
        match self {
            Self::Contact => &CONTACT,
            Self::Brief => &BRIEF,
            Self::Rewrite => &REWRITE,
            Self::Options => &OPTIONS,
            Self::Batch => &BATCH,
        }
    }
    pub fn version(self) -> u32 {
        self.prompt().version
    }
    /// Only the contact search uses Google Search grounding.
    fn grounded(self) -> bool {
        self == Self::Contact
    }
}

/// Single pass: values that contain `{x}` are never expanded again.
fn fill(template: &str, values: &BTreeMap<&str, String>) -> String {
    static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{(\w+)\}").unwrap());
    PLACEHOLDER
        .replace_all(template, |c: &Captures| {
            values
                .get(&c[1])
                .cloned()
                .unwrap_or_else(|| c[0].to_owned())
        })
        .trim()
        .to_owned()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub uri: String,
    pub title: String,
}

struct Reply {
    text: String,
    sources: Vec<Source>,
}

/// REST client for `models/{model}:generateContent`. The key travels only in a sensitive header.
#[derive(Clone)]
pub struct GeminiClient {
    client: reqwest::Client,
    base: String,
    key: String,
    retry_delay: Duration,
}
// Deliberately no Debug: the struct holds the API key.

const BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";

impl GeminiClient {
    /// `None` when the user has not configured `GEMINI_API_KEY`.
    pub fn from_paths(paths: &AppPaths) -> Result<Option<Self>> {
        let key = paths.secrets()?.gemini;
        if key.is_empty() {
            return Ok(None);
        }
        Self::new(key).map(Some)
    }
    pub fn new(key: String) -> Result<Self> {
        Self::build(key, BASE_URL.into(), true, Duration::from_secs(2))
    }
    fn build(key: String, base: String, https_only: bool, retry_delay: Duration) -> Result<Self> {
        if !config::gemini_key_shape_ok(&key) {
            return Err(invalid(
                "La clave de Gemini no tiene el formato esperado. Cópiala de nuevo desde Google AI Studio.",
            ));
        }
        let client = reqwest::Client::builder()
            .https_only(https_only)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(90))
            .user_agent("ProspectIntelligence/0.2")
            .build()
            .map_err(|_| invalid("No se pudo preparar el cliente de Gemini"))?;
        Ok(Self {
            client,
            base,
            key,
            retry_delay,
        })
    }

    /// Free metadata request: confirms the key and that the configured model exists.
    pub async fn check(&self, model: &str) -> Result<()> {
        if !model_id_ok(model) {
            return Err(invalid("Modelo de Gemini inválido"));
        }
        let mut header = reqwest::header::HeaderValue::from_str(&self.key)
            .map_err(|_| invalid("Clave de Gemini inválida"))?;
        header.set_sensitive(true);
        let response = self
            .client
            .get(format!("{}/models/{model}", self.base))
            .header("x-goog-api-key", header)
            .send()
            .await
            .map_err(|_| invalid("Gemini no respondió; revisa tu conexión y reintenta."))?;
        match response.status().as_u16() {
            200..=299 => Ok(()),
            400 | 401 | 403 => Err(invalid("Google no reconoce esta clave de Gemini.")),
            404 => Err(invalid(format!(
                "La clave funciona, pero el modelo «{model}» no existe. Cámbialo en Ajustes → Mi oferta."
            ))),
            status => Err(invalid(format!(
                "Gemini no está disponible (HTTP {status})"
            ))),
        }
    }

    async fn generate(
        &self,
        model: &str,
        system: &str,
        user: &str,
        grounded: bool,
    ) -> Result<Reply> {
        if !model_id_ok(model) {
            return Err(invalid("Modelo de Gemini inválido en Ajustes"));
        }
        let mut body = json!({
            "systemInstruction": {"parts": [{"text": system}]},
            "contents": [{"role": "user", "parts": [{"text": user}]}],
        });
        if grounded {
            body["tools"] = json!([{"google_search": {}}]);
        } else {
            body["generationConfig"] = json!({"responseMimeType": "application/json"});
        }
        let url = format!("{}/models/{model}:generateContent", self.base);
        let mut header = reqwest::header::HeaderValue::from_str(&self.key)
            .map_err(|_| invalid("Clave de Gemini inválida"))?;
        header.set_sensitive(true);
        for attempt in 0..3u32 {
            let sent = self
                .client
                .post(&url)
                .header("x-goog-api-key", header.clone())
                .json(&body)
                .send()
                .await;
            let response = match sent {
                Ok(r) => r,
                Err(_) if attempt < 2 => {
                    tokio::time::sleep(self.retry_delay * (attempt + 1)).await;
                    continue;
                }
                Err(_) => {
                    return Err(invalid(
                        "No se pudo conectar con Gemini. Revisa tu conexión.",
                    ));
                }
            };
            let status = response.status().as_u16();
            if (status == 429 || status >= 500) && attempt < 2 {
                tokio::time::sleep(self.retry_delay * (attempt + 1)).await;
                continue;
            }
            let bytes = response
                .bytes()
                .await
                .map_err(|_| invalid("Gemini cortó la respuesta"))?;
            if bytes.len() > 4_000_000 {
                return Err(invalid("Respuesta de Gemini demasiado grande"));
            }
            return match status {
                200..=299 => parse_reply(&bytes),
                400 | 403 | 429 if grounded => Err(invalid(format!(
                    "Gemini rechazó la búsqueda con Google (HTTP {status}). En el plan gratuito de AI Studio esa búsqueda no está disponible; el resumen y «Mejorar con IA» sí funcionan."
                ))),
                400 => Err(invalid(
                    "Gemini rechazó la solicitud (400). Revisa el modelo configurado en Ajustes.",
                )),
                401 | 403 => Err(invalid(
                    "Gemini rechazó la clave (sin permiso). Revisa tu clave en Ajustes → Tokens.",
                )),
                404 => Err(invalid(
                    "Gemini no encontró el modelo configurado. Cámbialo en Ajustes → Mi oferta.",
                )),
                429 => Err(invalid(
                    "Gemini alcanzó su límite de uso. Intenta más tarde o revisa tu plan.",
                )),
                _ => Err(invalid(format!(
                    "Gemini no está disponible (HTTP {status})"
                ))),
            };
        }
        Err(invalid("Gemini no está disponible"))
    }
}

fn parse_reply(bytes: &[u8]) -> Result<Reply> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|_| invalid("Gemini devolvió una respuesta ilegible"))?;
    let candidate = &value["candidates"][0];
    if candidate.is_null() {
        return Err(invalid(
            "Gemini no devolvió respuesta (posible bloqueo por políticas)",
        ));
    }
    let text = candidate["content"]["parts"]
        .as_array()
        .map(|parts| {
            parts
                .iter()
                .filter(|p| p["thought"].as_bool() != Some(true))
                .filter_map(|p| p["text"].as_str())
                .collect::<String>()
        })
        .unwrap_or_default();
    if text.trim().is_empty() {
        return Err(invalid("Gemini devolvió una respuesta vacía"));
    }
    let sources = candidate["groundingMetadata"]["groundingChunks"]
        .as_array()
        .map(|chunks| {
            chunks
                .iter()
                .filter_map(|c| {
                    Some(Source {
                        uri: c["web"]["uri"].as_str()?.to_owned(),
                        title: c["web"]["title"].as_str().unwrap_or("").to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Reply { text, sources })
}

/// The JSON object inside a reply, tolerating code fences around it.
fn json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (end > start).then(|| &text[start..=end])
}

pub(crate) fn strict<T: DeserializeOwned>(text: &str) -> Result<T> {
    json_object(text)
        .and_then(|raw| serde_json::from_str(raw).ok())
        .ok_or_else(|| {
            invalid(
                "La respuesta de la IA no tenía el formato esperado; se descartó sin guardar nada.",
            )
        })
}

/// Calls used today and the configured daily limit.
pub async fn usage_today(db: &Db, settings: &Settings) -> Result<(u32, u32)> {
    let day = config::today().to_string();
    let used = db
        .call(move |c| {
            Ok(
                c.query_row("SELECT calls FROM ai_usage WHERE day=?", [day], |r| {
                    r.get::<_, u32>(0)
                })
                .optional()?
                .unwrap_or(0),
            )
        })
        .await?;
    Ok((used, settings.ai_daily_limit))
}

pub const BUDGET_EXHAUSTED: &str =
    "Se agotó el límite diario de llamadas a Gemini. Súbelo en Ajustes → Mi oferta o sigue mañana.";

pub(crate) fn reserve_call(c: &Connection, limit: u32) -> Result<()> {
    let day = config::today().to_string();
    c.execute(
        "INSERT INTO ai_usage(day,calls) VALUES(?,0) ON CONFLICT(day) DO NOTHING",
        [&day],
    )?;
    let changed = c.execute(
        "UPDATE ai_usage SET calls=calls+1 WHERE day=? AND calls<?",
        params![day, limit],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(invalid(BUDGET_EXHAUSTED))
    }
}

pub(crate) struct Outcome<T> {
    pub(crate) value: T,
    pub(crate) sources: Vec<Source>,
    pub(crate) cached: bool,
}

/// Cache → budget → one bounded request → strict JSON → validated → cached.
pub(crate) async fn run<T: DeserializeOwned + Serialize>(
    db: &Db,
    client: &GeminiClient,
    settings: &Settings,
    prospect_id: &str,
    task: Task,
    values: &BTreeMap<&str, String>,
    check: impl FnOnce(T) -> Result<T>,
) -> Result<Outcome<T>> {
    let prompt = task.prompt();
    let user = fill(&prompt.user, values);
    let system = fill(&prompt.system, values);
    let hash = format!(
        "{:x}",
        Sha1::digest(format!("{}\n{system}\n{user}", settings.ai_model).as_bytes())
    );
    let key = (prospect_id.to_owned(), task.id(), prompt.version, hash);
    let lookup = key.clone();
    let cached = db
        .call(move |c| {
            Ok(c.query_row(
                "SELECT output_json,sources_json FROM ai_cache WHERE prospect_id=? AND task=? AND prompt_version=? AND input_hash=?",
                params![lookup.0, lookup.1, lookup.2, lookup.3],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?)
        })
        .await?;
    if let Some((output, sources)) = cached
        && let (Ok(value), Ok(sources)) = (
            serde_json::from_str::<T>(&output),
            serde_json::from_str(&sources),
        )
    {
        return Ok(Outcome {
            value,
            sources,
            cached: true,
        });
    }
    if settings.ai_daily_limit == 0 {
        return Err(invalid(
            "La IA está apagada (límite diario en 0). Actívala en Ajustes → Mi oferta.",
        ));
    }
    let limit = settings.ai_daily_limit;
    db.call(move |c| reserve_call(c, limit)).await?;
    let reply = client
        .generate(&settings.ai_model, &system, &user, task.grounded())
        .await?;
    let value = check(strict::<T>(&reply.text)?)?;
    let output = serde_json::to_string(&value)?;
    let sources_json = serde_json::to_string(&reply.sources)?;
    let model = settings.ai_model.clone();
    db.call(move |c| {
        c.execute(
            "INSERT INTO ai_cache(prospect_id,task,prompt_version,input_hash,model,output_json,sources_json,created_at) VALUES (?,?,?,?,?,?,?,?) ON CONFLICT(prospect_id,task,prompt_version,input_hash) DO UPDATE SET output_json=excluded.output_json,sources_json=excluded.sources_json,created_at=excluded.created_at",
            params![key.0, key.1, key.2, key.3, model, output, sources_json, config::now()],
        )?;
        Ok(())
    })
    .await?;
    Ok(Outcome {
        value,
        sources: reply.sources,
        cached: false,
    })
}

pub(crate) fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(max).collect()
}

/// Public data only: DENUE fields and public website text.
pub(crate) async fn public_values(
    db: &Db,
    settings: &Settings,
    id: &str,
) -> Result<(Prospect, BTreeMap<&'static str, String>)> {
    let p = db.get(id.to_owned(), Profile::MiOferta).await?;
    let signals = db.signals(id.to_owned()).await?;
    let mut v = BTreeMap::new();
    v.insert("nombre", short(&p.nombre, 200));
    v.insert("razon_social", short(&p.razon_social, 200));
    v.insert("giro", short(&p.clase_actividad, 200));
    v.insert("direccion", short(&p.direccion, 300));
    v.insert("municipio", short(&p.municipio, 120));
    v.insert("entidad", short(&p.entidad, 80));
    v.insert("estrato", short(&p.estrato, 60));
    v.insert("fecha_alta", short(&p.fecha_alta, 20));
    let niche = crate::niche::of(&p);
    v.insert("nicho", crate::niche::label(niche).to_owned());
    v.insert("oferta", short(&settings.offer_text, 300));
    let senales = signals
        .iter()
        .map(|s| short(&s.signal_text, 200))
        .collect::<Vec<_>>()
        .join(" | ");
    v.insert(
        "senales",
        if senales.is_empty() {
            "sin texto público revisado".into()
        } else {
            short(&senales, 1500)
        },
    );
    v.insert(
        "notas",
        if settings.ai_share_private && !p.notas.trim().is_empty() {
            short(&p.notas, 800)
        } else {
            "no compartidas".into()
        },
    );
    Ok((p, v))
}

// ---------- Contact discovery ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Telefono,
    Whatsapp,
    Correo,
    Facebook,
    Instagram,
    GoogleMaps,
    Sitio,
}
impl Channel {
    pub fn id(self) -> &'static str {
        match self {
            Self::Telefono => "telefono",
            Self::Whatsapp => "whatsapp",
            Self::Correo => "correo",
            Self::Facebook => "facebook",
            Self::Instagram => "instagram",
            Self::GoogleMaps => "google_maps",
            Self::Sitio => "sitio",
        }
    }
    pub fn label(id: &str) -> &'static str {
        match id {
            "telefono" => "Teléfono",
            "whatsapp" => "WhatsApp",
            "correo" => "Correo",
            "facebook" => "Facebook",
            "instagram" => "Instagram",
            "google_maps" => "Google Maps",
            _ => "Sitio web",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Alta,
    Media,
    Baja,
}
impl Confidence {
    pub fn id(self) -> &'static str {
        match self {
            Self::Alta => "alta",
            Self::Media => "media",
            Self::Baja => "baja",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundContact {
    pub canal: Channel,
    pub valor: String,
    pub url_fuente: String,
    pub confianza: Confidence,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactSearch {
    pub contactos: Vec<FoundContact>,
    #[serde(default)]
    pub notas: String,
}

fn public_url(raw: &str) -> Option<url::Url> {
    let u = url::Url::parse(raw.trim()).ok()?;
    (matches!(u.scheme(), "https" | "http") && crate::contacts::safe_url(&u)).then_some(u)
}

fn host_is(u: &url::Url, domains: &[&str]) -> bool {
    u.host_str().is_some_and(|h| {
        let h = h.to_lowercase();
        domains
            .iter()
            .any(|d| h == *d || h.ends_with(&format!(".{d}")))
    })
}

/// Normalized value, or `None` when the value does not look like its channel.
fn normalize_found(found: &FoundContact) -> Option<String> {
    let value = found.valor.trim();
    match found.canal {
        Channel::Telefono | Channel::Whatsapp => {
            let digits = crate::contacts::phone(value);
            (!digits.is_empty()).then_some(digits)
        }
        Channel::Correo => crate::contacts::email_valid(value).then(|| value.to_lowercase()),
        Channel::Facebook => public_url(value)
            .filter(|u| host_is(u, &["facebook.com", "fb.com"]))
            .map(|u| u.to_string()),
        Channel::Instagram => public_url(value)
            .filter(|u| host_is(u, &["instagram.com"]))
            .map(|u| u.to_string()),
        Channel::GoogleMaps => public_url(value)
            .filter(|u| {
                host_is(u, &["maps.app.goo.gl", "goo.gl", "maps.google.com"])
                    || (host_is(u, &["google.com", "google.com.mx"])
                        && u.path().starts_with("/maps"))
            })
            .map(|u| u.to_string()),
        Channel::Sitio => public_url(value).map(|u| u.to_string()),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiscoveredContact {
    pub id: i64,
    pub prospect_id: String,
    pub channel: String,
    pub value: String,
    pub source_url: String,
    pub confidence: String,
    /// The source domain appears among the pages Google Search returned for this answer.
    pub cited: bool,
    pub status: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscoveryReport {
    pub added: usize,
    pub discarded: usize,
    pub notes: String,
    pub cached: bool,
}

fn cited(source: &url::Url, sources: &[Source]) -> bool {
    let Some(host) = source
        .host_str()
        .map(|h| h.trim_start_matches("www.").to_lowercase())
    else {
        return false;
    };
    sources.iter().any(|s| {
        let title = s.title.to_lowercase();
        let uri_host = url::Url::parse(&s.uri)
            .ok()
            .and_then(|u| {
                u.host_str()
                    .map(|h| h.trim_start_matches("www.").to_lowercase())
            })
            .unwrap_or_default();
        title.contains(&host) || host.ends_with(&title) && !title.is_empty() || uri_host == host
    })
}

/// Search public contact channels for one business. Results enter as "sin verificar".
pub async fn discover_contacts(
    db: &Db,
    client: &GeminiClient,
    settings: &Settings,
    id: &str,
) -> Result<DiscoveryReport> {
    let (p, mut values) = public_values(db, settings, id).await?;
    let known = [
        p.telefono.as_str(),
        p.whatsapp.as_str(),
        p.correo.as_str(),
        p.correo_web.as_str(),
        p.sitio.as_str(),
    ]
    .iter()
    .filter(|s| !s.trim().is_empty())
    .map(|s| short(s, 120))
    .collect::<Vec<_>>();
    values.insert(
        "conocidos",
        if known.is_empty() {
            "ninguno".into()
        } else {
            known.join(", ")
        },
    );
    let outcome =
        run::<ContactSearch>(db, client, settings, id, Task::Contact, &values, |mut s| {
            s.contactos.truncate(12);
            s.notas = short(&s.notas, 300);
            Ok(s)
        })
        .await?;
    let known_phone = [
        crate::contacts::phone(&p.telefono),
        crate::contacts::phone(&p.whatsapp),
    ];
    let known_mail = [p.correo.to_lowercase(), p.correo_web.to_lowercase()];
    let mut rows = Vec::new();
    let mut discarded = 0;
    for found in &outcome.value.contactos {
        let (Some(value), Some(source)) = (normalize_found(found), public_url(&found.url_fuente))
        else {
            discarded += 1;
            continue;
        };
        let duplicate = match found.canal {
            Channel::Telefono | Channel::Whatsapp => known_phone.contains(&value),
            Channel::Correo => known_mail.contains(&value),
            _ => false,
        };
        if duplicate {
            continue;
        }
        rows.push((
            found.canal.id(),
            value,
            source.to_string(),
            found.confianza.id(),
            cited(&source, &outcome.sources),
        ));
    }
    let pid = id.to_owned();
    let added = db
        .call(move |c| {
            let now = config::now();
            let mut added = 0;
            for (channel, value, source, confidence, cited) in rows {
                added += c.execute(
                    "INSERT INTO discovered_contacts(prospect_id,channel,value,source_url,confidence,cited,created_at) VALUES (?,?,?,?,?,?,?) ON CONFLICT(prospect_id,channel,value) DO NOTHING",
                    params![pid, channel, value, source, confidence, cited, now],
                )?;
            }
            Ok(added)
        })
        .await?;
    Ok(DiscoveryReport {
        added,
        discarded,
        notes: outcome.value.notas,
        cached: outcome.cached,
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchReport {
    pub searched: usize,
    pub added: usize,
    pub failed: usize,
    pub stopped_by_budget: bool,
    pub last_error: String,
}

/// Contact search for a list of businesses, stopping cleanly when the daily budget ends.
pub async fn discover_batch(
    db: &Db,
    client: &GeminiClient,
    settings: &Settings,
    ids: Vec<String>,
) -> Result<BatchReport> {
    let mut report = BatchReport::default();
    for id in ids {
        match discover_contacts(db, client, settings, &id).await {
            Ok(r) => {
                report.searched += 1;
                report.added += r.added;
            }
            Err(e) if e.to_string() == BUDGET_EXHAUSTED => {
                report.stopped_by_budget = true;
                break;
            }
            Err(e) => {
                // Key, plan or quota problems repeat for every business: stop instead of wasting calls.
                report.failed += 1;
                report.last_error = e.to_string();
                break;
            }
        }
    }
    Ok(report)
}

/// Best-priority fresh businesses with no phone or email that were never searched.
pub async fn discovery_candidates(db: &Db, profile: Profile, limit: usize) -> Result<Vec<String>> {
    let limit = limit.min(100);
    db.call(move |c| {
        let mut st = c.prepare(
            "SELECT p.id,COALESCE(p.telefono,''),COALESCE(p.whatsapp,''),COALESCE(p.correo,''),COALESCE(p.correo_web,'') FROM prospectos p LEFT JOIN profile_scores s ON s.prospect_id=p.id AND s.profile_id=? WHERE p.estado IN ('nuevo','revisado') AND NOT EXISTS(SELECT 1 FROM ai_cache a WHERE a.prospect_id=p.id AND a.task='contacto') AND NOT EXISTS(SELECT 1 FROM discovered_contacts d WHERE d.prospect_id=p.id) ORDER BY COALESCE(s.priority_score,p.priority_score) DESC, COALESCE(s.fit_score,p.fit_score) DESC LIMIT 2000",
        )?;
        let rows = st
            .query_map([profile.id()], |r| {
                Ok(Prospect {
                    id: r.get(0)?,
                    telefono: r.get(1)?,
                    whatsapp: r.get(2)?,
                    correo: r.get(3)?,
                    correo_web: r.get(4)?,
                    ..Default::default()
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter(|p| !p.contactable())
            .take(limit)
            .map(|p| p.id)
            .collect())
    })
    .await
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingReview {
    pub id: String,
    pub nombre: String,
    pub municipio: String,
    pub count: usize,
}

/// Businesses with discovered contacts still waiting for a human check.
pub async fn pending_review(db: &Db) -> Result<Vec<PendingReview>> {
    db.call(|c| {
        let mut st = c.prepare(
            "SELECT p.id,p.nombre,COALESCE(p.municipio,''),COUNT(*) FROM discovered_contacts d JOIN prospectos p ON p.id=d.prospect_id WHERE d.status='sin_verificar' GROUP BY p.id ORDER BY MAX(d.id) DESC LIMIT 50",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(PendingReview {
                    id: r.get(0)?,
                    nombre: r.get(1)?,
                    municipio: r.get(2)?,
                    count: r.get::<_, i64>(3)? as usize,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    })
    .await
}

/// Validate and store the Gemini key; an empty key removes it. Never logged or echoed.
pub fn save_key(paths: &AppPaths, key: &str) -> Result<()> {
    let key = key.trim();
    if !key.is_empty() && !config::gemini_key_shape_ok(key) {
        return Err(invalid(
            "La clave de Gemini no tiene el formato esperado. Cópiala de nuevo desde Google AI Studio.",
        ));
    }
    let mut secrets = paths.secrets()?;
    secrets.gemini = key.to_owned();
    paths.write_secrets(&secrets)
}

pub async fn discovered(db: &Db, id: String) -> Result<Vec<DiscoveredContact>> {
    db.call(move |c| {
        let mut st = c.prepare(
            "SELECT id,prospect_id,channel,value,source_url,confidence,cited,status,created_at FROM discovered_contacts WHERE prospect_id=? AND status<>'descartado' ORDER BY status='confirmado' DESC,id",
        )?;
        let rows = st
            .query_map([id], |r| {
                Ok(DiscoveredContact {
                    id: r.get(0)?,
                    prospect_id: r.get(1)?,
                    channel: r.get(2)?,
                    value: r.get(3)?,
                    source_url: r.get(4)?,
                    confidence: r.get(5)?,
                    cited: r.get::<_, i64>(6)? != 0,
                    status: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    })
    .await
}

/// Confirm or discard a discovered contact. Confirming fills only EMPTY web-contact fields
/// (`whatsapp`, `correo_web`); DENUE and hand-typed data are never overwritten.
pub async fn review_contact(db: &Db, contact_id: i64, confirm: bool) -> Result<()> {
    db.call(move |c| {
        let tx = c.transaction()?;
        let (pid, channel, value): (String, String, String) = tx
            .query_row(
                "SELECT prospect_id,channel,value FROM discovered_contacts WHERE id=?",
                [contact_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| invalid("Contacto descubierto inexistente"))?;
        let status = if confirm { "confirmado" } else { "descartado" };
        tx.execute(
            "UPDATE discovered_contacts SET status=?,reviewed_at=? WHERE id=?",
            params![status, config::now(), contact_id],
        )?;
        if confirm {
            match channel.as_str() {
                "telefono" | "whatsapp" => {
                    tx.execute(
                        "UPDATE prospectos SET whatsapp=? WHERE id=? AND COALESCE(whatsapp,'')=''",
                        params![value, pid],
                    )?;
                }
                "correo" => {
                    tx.execute(
                        "UPDATE prospectos SET correo_web=? WHERE id=? AND COALESCE(correo_web,'')=''",
                        params![value, pid],
                    )?;
                }
                _ => (),
            }
        }
        tx.commit()?;
        Ok(())
    })
    .await
}

// ---------- Pre-contact brief ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    pub que_hacen: String,
    pub dolor_probable: String,
    pub preguntas: Vec<String>,
    pub demo: String,
    pub confianza: Confidence,
    pub base: String,
}

fn demos(settings: &Settings, p: &Prospect) -> Vec<String> {
    let mut list = settings
        .owner_links
        .iter()
        .map(|l| l.trim().to_owned())
        .filter(|l| l.starts_with("https://"))
        .collect::<Vec<_>>();
    if let Some(link) = crate::niche::ref_link(settings, p) {
        list.push(link);
    }
    list
}

fn check_brief(b: Brief, allowed: &[String]) -> Result<Brief> {
    let fields = [&b.que_hacen, &b.dolor_probable, &b.base];
    if fields
        .iter()
        .any(|f| f.trim().is_empty() || f.chars().count() > 400)
        || b.preguntas.len() != 2
        || b.preguntas
            .iter()
            .any(|q| q.chars().count() > 200 || !q.trim_end().ends_with('?'))
        || (!b.demo.is_empty() && !allowed.contains(&b.demo))
    {
        return Err(invalid(
            "El resumen de la IA no cumplió el formato (dos preguntas, demo de tu lista); se descartó.",
        ));
    }
    Ok(b)
}

pub async fn brief(db: &Db, client: &GeminiClient, settings: &Settings, id: &str) -> Result<Brief> {
    let (p, mut values) = public_values(db, settings, id).await?;
    let allowed = demos(settings, &p);
    values.insert(
        "demos",
        if allowed.is_empty() {
            "ninguna".into()
        } else {
            allowed.join(", ")
        },
    );
    let templates = crate::messages::Templates::load(&db.paths.home)
        .or_else(|_| crate::messages::Templates::parse_toml(crate::messages::BUNDLED_TEMPLATES))?;
    let script = crate::messages::script_for(&templates, crate::niche::of(&p));
    values.insert(
        "dolor_nicho",
        script
            .get("dolor")
            .cloned()
            .unwrap_or_else(|| "no definido".into()),
    );
    let out = run::<Brief>(db, client, settings, id, Task::Brief, &values, |b| {
        check_brief(b, &allowed)
    })
    .await?;
    Ok(out.value)
}

/// Latest stored brief for a business, without calling Gemini.
pub async fn latest_brief(db: &Db, id: String) -> Result<Option<Brief>> {
    let raw = db
        .call(move |c| {
            Ok(c.query_row(
                "SELECT output_json FROM ai_cache WHERE prospect_id=? AND task='resumen' ORDER BY created_at DESC LIMIT 1",
                [id],
                |r| r.get::<_, String>(0),
            )
            .optional()?)
        })
        .await?;
    Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
}

// ---------- Assisted writing ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rewrite {
    pub mensaje: String,
}

/// Rewritten draft plus the problems `messages::validate` still reports. The user edits and sends.
pub async fn rewrite(
    db: &Db,
    client: &GeminiClient,
    settings: &Settings,
    id: &str,
    channel: &str,
    draft: &str,
    subject: &str,
) -> Result<(String, Vec<String>)> {
    if !["whatsapp", "email", "seguimiento"].contains(&channel) {
        return Err(invalid("Canal inválido para redacción"));
    }
    if draft.trim().is_empty() || draft.chars().count() > 3000 {
        return Err(invalid("Escribe o genera un borrador antes de mejorarlo"));
    }
    let (p, mut values) = public_values(db, settings, id).await?;
    let templates = crate::messages::Templates::load(&db.paths.home)
        .or_else(|_| crate::messages::Templates::parse_toml(crate::messages::BUNDLED_TEMPLATES))?;
    let niche = crate::niche::of(&p);
    let script = crate::messages::script_for(&templates, niche);
    for key in ["dolor", "solucion", "ejemplo"] {
        let text = script.get(key).cloned().unwrap_or_default();
        let text = if text.trim().is_empty() && key == "solucion" {
            short(&settings.offer_text, 300)
        } else {
            text
        };
        values.insert(key, text);
    }
    values.insert(
        "desde",
        settings
            .offer_prices
            .get(niche)
            .cloned()
            .unwrap_or_else(|| "sin precio".into()),
    );
    let summary = latest_brief(db, id.to_owned())
        .await?
        .map(|b| format!("{} {}", b.que_hacen, b.dolor_probable))
        .unwrap_or_else(|| "sin resumen".into());
    values.insert("resumen", summary);
    values.insert("canal", channel.into());
    values.insert("owner", short(&settings.owner_name, 120));
    values.insert("borrador", draft.trim().to_owned());
    values.insert(
        "max_palabras",
        match channel {
            "whatsapp" => "65",
            "email" => "120",
            _ => "80",
        }
        .into(),
    );
    values.insert("preguntas", "1".into());
    values.insert(
        "vetadas",
        if settings.offer_vetoed.is_empty() {
            "ninguna".into()
        } else {
            settings.offer_vetoed.join(", ")
        },
    );
    let out = run::<Rewrite>(db, client, settings, id, Task::Rewrite, &values, |r| {
        if r.mensaje.trim().is_empty() || r.mensaje.chars().count() > 3000 {
            Err(invalid("La IA devolvió un mensaje vacío o demasiado largo"))
        } else {
            Ok(r)
        }
    })
    .await?;
    let text = out.value.mensaje.trim().to_owned();
    let problems = crate::messages::validate(&text, channel, subject, false, settings);
    Ok((text, problems))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const KEY: &str = "AIzaTEST_key-0000000000000000000000";

    /// Minimal HTTP server: answers each connection with the next scripted (status, body).
    async fn mock(
        responses: Vec<(u16, String)>,
    ) -> (String, Arc<AtomicUsize>, Arc<std::sync::Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (h, reqs) = (hits.clone(), requests.clone());
        tokio::spawn(async move {
            for (status, body) in responses {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
                loop {
                    let n = socket.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&buf);
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text[..end]
                            .lines()
                            .find_map(|l| {
                                l.to_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if buf.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                h.fetch_add(1, Ordering::SeqCst);
                reqs.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buf).into_owned());
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
        (format!("http://{addr}/v1beta"), hits, requests)
    }

    fn reply(text: &str, sources: &[(&str, &str)]) -> String {
        let chunks = sources
            .iter()
            .map(|(uri, title)| json!({"web": {"uri": uri, "title": title}}))
            .collect::<Vec<_>>();
        json!({"candidates": [{"content": {"parts": [{"text": text}]}, "groundingMetadata": {"groundingChunks": chunks, "webSearchQueries": ["q"]}}]}).to_string()
    }

    async fn setup() -> (tempfile::TempDir, Db, Settings) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(AppPaths::at(dir.path()).unwrap()).unwrap();
        db.call(|c| {
            c.execute(
                "INSERT INTO prospectos(id,nombre,entidad,municipio,clase_id,clase_actividad,telefono,notas) VALUES('p1','Constructora Alfa','Puebla','Puebla','236110','Edificación de vivienda','2221234567','nota privada del CRM')",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let settings = Settings {
            ai_daily_limit: 5,
            owner_name: "Persona".into(),
            ..Default::default()
        };
        (dir, db, settings)
    }

    fn client(base: String) -> GeminiClient {
        GeminiClient::build(KEY.into(), base, false, Duration::from_millis(1)).unwrap()
    }

    #[tokio::test]
    async fn discovery_stores_only_valid_sourced_contacts_as_unverified_and_caches() {
        let (_dir, db, settings) = setup().await;
        let answer = r#"```json
{"contactos":[
 {"canal":"facebook","valor":"https://www.facebook.com/constructoraalfa","url_fuente":"https://www.facebook.com/constructoraalfa","confianza":"alta"},
 {"canal":"whatsapp","valor":"222 765 4321","url_fuente":"https://www.facebook.com/constructoraalfa","confianza":"media"},
 {"canal":"telefono","valor":"2221234567","url_fuente":"https://maps.app.goo.gl/x","confianza":"alta"},
 {"canal":"correo","valor":"sin-arroba","url_fuente":"https://alfa.mx","confianza":"baja"},
 {"canal":"sitio","valor":"https://alfa.mx","url_fuente":"","confianza":"baja"}
],"notas":"ok"}
```"#;
        let (base, hits, requests) = mock(vec![(
            200,
            reply(
                answer,
                &[(
                    "https://vertexaisearch.cloud.google.com/r/1",
                    "facebook.com",
                )],
            ),
        )])
        .await;
        let c = client(base);
        let report = discover_contacts(&db, &c, &settings, "p1").await.unwrap();
        assert_eq!(report.added, 2);
        assert_eq!(report.discarded, 2);
        let found = discovered(&db, "p1".into()).await.unwrap();
        assert!(
            found
                .iter()
                .all(|f| f.status == "sin_verificar" && !f.source_url.is_empty())
        );
        assert!(found.iter().all(|f| f.cited));
        let raw = requests.lock().unwrap()[0].clone();
        assert!(raw.to_lowercase().contains("x-goog-api-key"));
        assert!(raw.contains("google_search"));
        assert!(
            !raw.contains("nota privada"),
            "CRM notes leaked without the switch"
        );
        // Second call is served from cache: no new request, no budget used.
        let again = discover_contacts(&db, &c, &settings, "p1").await.unwrap();
        assert!(again.cached);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(usage_today(&db, &settings).await.unwrap().0, 1);
        // Confirming fills only the empty WhatsApp field, never DENUE's phone.
        let wa = found.iter().find(|f| f.channel == "whatsapp").unwrap();
        review_contact(&db, wa.id, true).await.unwrap();
        let p = db.get("p1".into(), Profile::MiOferta).await.unwrap();
        assert_eq!(p.whatsapp, "2227654321");
        assert_eq!(p.telefono, "2221234567");
    }

    #[tokio::test]
    async fn invalid_json_is_discarded_and_retries_then_errors_are_clear() {
        let (_dir, db, settings) = setup().await;
        let (base, hits, _) = mock(vec![
            (503, "{}".into()),
            (200, reply(r#"{"contactos":[],"extra":1}"#, &[])),
        ])
        .await;
        let err = discover_contacts(&db, &client(base), &settings, "p1")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("no tenía el formato esperado"));
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        let stored: i64 = db
            .call(|c| Ok(c.query_row("SELECT COUNT(*) FROM ai_cache", [], |r| r.get(0))?))
            .await
            .unwrap();
        assert_eq!(stored, 0);
        let (base, _, _) = mock(vec![(403, "{}".into())]).await;
        let err = discover_contacts(&db, &client(base), &settings, "p1")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("HTTP 403"));
        assert!(!err.to_string().contains(KEY));
    }

    #[tokio::test]
    async fn free_tier_search_error_is_clear_and_batch_stops_at_first_failure() {
        let (_dir, db, settings) = setup().await;
        db.call(|c| {
            c.execute(
                "INSERT INTO prospectos(id,nombre) VALUES('p2','Fletes Beta')",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let (base, hits, _) = mock(vec![(400, "{}".into()), (400, "{}".into())]).await;
        let report = discover_batch(
            &db,
            &client(base),
            &settings,
            vec!["p1".into(), "p2".into()],
        )
        .await
        .unwrap();
        assert_eq!((report.failed, report.searched), (1, 0));
        assert!(report.last_error.contains("plan gratuito"));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn budget_stops_calls_and_batch_reports_it() {
        let (_dir, db, mut settings) = setup().await;
        settings.ai_daily_limit = 1;
        let ok = reply(r#"{"contactos":[],"notas":""}"#, &[]);
        let (base, hits, _) = mock(vec![(200, ok.clone()), (200, ok)]).await;
        let c = client(base);
        db.call(|c| {
            c.execute(
                "INSERT INTO prospectos(id,nombre) VALUES('p2','Fletes Beta')",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let report = discover_batch(&db, &c, &settings, vec!["p1".into(), "p2".into()])
            .await
            .unwrap();
        assert_eq!(report.searched, 1);
        assert!(report.stopped_by_budget);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        settings.ai_daily_limit = 0;
        assert!(discover_contacts(&db, &c, &settings, "p2").await.is_err());
    }

    #[tokio::test]
    async fn privacy_switch_controls_crm_notes_and_brief_is_validated() {
        let (_dir, db, mut settings) = setup().await;
        settings.ai_share_private = true;
        settings.owner_links = vec!["https://www.ystudiomx.com/demos/obra".into()];
        let good = r#"{"que_hacen":"Construyen vivienda en Puebla.","dolor_probable":"Saber el gasto real de cada obra.","preguntas":["¿Cómo llevan hoy el gasto por obra?","¿Quién arma las estimaciones?"],"demo":"https://www.ystudiomx.com/demos/obra","confianza":"media","base":"Giro y tamaño de DENUE"}"#;
        let (base, _, requests) = mock(vec![(200, reply(good, &[]))]).await;
        let b = brief(&db, &client(base), &settings, "p1").await.unwrap();
        assert_eq!(b.preguntas.len(), 2);
        assert_eq!(latest_brief(&db, "p1".into()).await.unwrap(), Some(b));
        let raw = requests.lock().unwrap()[0].clone();
        assert!(raw.contains("nota privada"));
        assert!(raw.contains("responseMimeType"));
        assert!(!raw.contains("google_search"));
        let invented = good.replace(
            "https://www.ystudiomx.com/demos/obra\",\"confianza",
            "https://otro.com\",\"confianza",
        );
        settings.offer_text = "cambia el hash".into();
        let (base, _, _) = mock(vec![(200, reply(&invented, &[]))]).await;
        assert!(brief(&db, &client(base), &settings, "p1").await.is_err());
    }

    #[tokio::test]
    async fn rewrite_runs_message_validation_with_vetoed_words() {
        let (_dir, db, mut settings) = setup().await;
        settings.offer_vetoed = vec!["control".into()];
        let text = r#"{"mensaje":"Hola, soy Persona. Armo tableros para llevar el control del gasto de cada obra, desde $799. ¿Te muestro un ejemplo?"}"#;
        let (base, _, requests) = mock(vec![(200, reply(text, &[]))]).await;
        let (message, problems) = rewrite(
            &db,
            &client(base),
            &settings,
            "p1",
            "whatsapp",
            "Hola, borrador",
            "",
        )
        .await
        .unwrap();
        assert!(message.starts_with("Hola, soy Persona"));
        assert!(problems.iter().any(|p| p.contains("control")));
        assert!(requests.lock().unwrap()[0].contains("control"));
    }

    #[tokio::test]
    async fn migration_4_is_additive_on_an_old_database_with_crm_data() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path()).unwrap();
        {
            let db = Db::open(paths.clone()).unwrap();
            db.call(|c| {
                c.execute_batch("DROP TABLE ai_cache; DROP TABLE ai_usage; DROP TABLE discovered_contacts; DELETE FROM app_migrations WHERE version=4;")?;
                c.execute("INSERT INTO prospectos(id,nombre,estado,notas) VALUES('old','Fletes Viejos','contactado','nota previa')", [])?;
                c.execute("INSERT INTO interactions(prospect_id,created_at,interaction_type,sequence_step,channel) VALUES('old','2026-01-01','contacto',0,'whatsapp')", [])?;
                Ok(())
            })
            .await
            .unwrap();
        }
        let db = Db::open(paths).unwrap();
        let (estado, notas, interactions, version): (String, String, i64, i64) = db
            .call(|c| {
                Ok(c.query_row(
                    "SELECT estado,notas,(SELECT COUNT(*) FROM interactions),(SELECT MAX(version) FROM app_migrations) FROM prospectos WHERE id='old'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(
            (estado.as_str(), notas.as_str(), interactions, version),
            ("contactado", "nota previa", 1, 6)
        );
        assert!(discovered(&db, "old".into()).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn no_key_means_no_client_and_candidates_skip_contactable_or_searched() {
        let (dir, db, settings) = setup().await;
        let paths = AppPaths::at(dir.path()).unwrap();
        assert!(GeminiClient::from_paths(&paths).unwrap().is_none());
        assert!(save_key(&paths, "mal formato!").is_err());
        save_key(&paths, KEY).unwrap();
        assert!(GeminiClient::from_paths(&paths).unwrap().is_some());
        let raw = std::fs::read_to_string(dir.path().join("credentials.env")).unwrap();
        assert!(raw.contains("GEMINI_API_KEY="));
        save_key(&paths, "").unwrap();
        assert!(GeminiClient::from_paths(&paths).unwrap().is_none());
        db.call(|c| {
            c.execute(
                "INSERT INTO prospectos(id,nombre,estado) VALUES('n1','Sin Contacto','nuevo')",
                [],
            )?;
            c.execute(
                "INSERT INTO prospectos(id,nombre,estado) VALUES('n2','Cerrado','cliente')",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        // p1 has a DENUE phone: excluded. n1 is fresh and has no contact.
        assert_eq!(
            discovery_candidates(&db, Profile::MiOferta, 20)
                .await
                .unwrap(),
            vec!["n1".to_owned()]
        );
        let (base, _, _) = mock(vec![(200, reply(r#"{"contactos":[{"canal":"facebook","valor":"https://facebook.com/sc","url_fuente":"https://facebook.com/sc","confianza":"media"}]}"#, &[]))]).await;
        discover_contacts(&db, &client(base.clone()), &settings, "n1")
            .await
            .unwrap();
        assert!(
            discovery_candidates(&db, Profile::MiOferta, 20)
                .await
                .unwrap()
                .is_empty()
        );
        let pending = pending_review(&db).await.unwrap();
        assert_eq!((pending[0].id.as_str(), pending[0].count), ("n1", 1));
        let (base, _, _) = mock(vec![(404, "{}".into())]).await;
        assert!(
            client(base)
                .check("gemini-3.8-flash")
                .await
                .unwrap_err()
                .to_string()
                .contains("modelo")
        );
    }

    #[test]
    fn keys_models_and_migration_are_strict() {
        assert!(model_id_ok("gemini-3.8-flash"));
        assert!(!model_id_ok("gemini/../../x"));
        assert!(!model_id_ok("gpt-5"));
        assert!(GeminiClient::new("corta".into()).is_err());
        assert!(config::gemini_key_shape_ok(
            "AQ.Ab8RN0000000000000000-abc_DEF.xyz"
        ));
        assert!(!config::gemini_key_shape_ok(
            "AQ.con espacio 000000000000000"
        ));
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE app_migrations(version INTEGER PRIMARY KEY,checksum TEXT NOT NULL,applied_at TEXT NOT NULL);").unwrap();
        initialize(&c).unwrap();
        initialize(&c).unwrap();
        c.execute("UPDATE app_migrations SET checksum='x' WHERE version=4", [])
            .unwrap();
        assert!(initialize(&c).is_err());
    }
}
