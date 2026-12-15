//! Redacción asistida: herramientas de solo lectura que reúnen los datos del negocio y una sola
//! llamada a la IA que devuelve varias opciones. La IA solo redacta; no calcula ni investiga.
use crate::ai::{self, GeminiClient, Task};
use crate::{
    Db, Profile, Prospect, Query, Result, Settings, View, config, invalid, messages, niche,
    webaudit,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS ai_suggestions(
  prospect_id TEXT NOT NULL,
  channel TEXT NOT NULL,
  options_json TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY(prospect_id, channel)
);";

/// Additive migration 6. Never edit SCHEMA after release: add a migration 7 instead.
pub(crate) fn initialize(c: &Connection) -> Result<()> {
    use sha1::{Digest, Sha1};
    let checksum = format!("{:x}", Sha1::digest(SCHEMA.as_bytes()));
    match c
        .query_row(
            "SELECT checksum FROM app_migrations WHERE version=6",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        Some(old) if old != checksum => {
            Err(invalid("La migración Rust 6 cambió después de aplicarse"))
        }
        Some(_) => Ok(()),
        None => {
            c.execute_batch(SCHEMA)?;
            c.execute(
                "INSERT INTO app_migrations VALUES (6,?,?)",
                params![checksum, config::now()],
            )?;
            Ok(())
        }
    }
}

/// What the read-only tools found about one business, ready to paste into a prompt.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub text: String,
    pub keys: Vec<String>,
}

struct Builder {
    lines: Vec<String>,
    keys: Vec<String>,
}
impl Builder {
    fn add(&mut self, key: &str, value: &str) {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() {
            return;
        }
        self.lines.push(format!("[{key}] {value}"));
        self.keys.push(key.to_owned());
    }
}

/// The tools: every value comes from the local base, the saved web check, the niche script,
/// the user's own prices or the CRM history. Nothing here is generated.
pub async fn gather(db: &Db, settings: &Settings, id: &str) -> Result<Facts> {
    let (p, values) = ai::public_values(db, settings, id).await?;
    let mut b = Builder {
        lines: vec![],
        keys: vec![],
    };
    b.add("nombre", &p.nombre);
    b.add("actividad", &values["giro"]);
    b.add("lugar", &format!("{}, {}", p.municipio, p.entidad));
    b.add("tamano", &p.estrato);
    b.add("quien_escribe", &settings.owner_name);
    b.add("oferta", &settings.offer_text);
    let senales = &values["senales"];
    if !senales.starts_with("sin texto") {
        b.add("senales_publicas", senales);
    }
    let diagnosis = webaudit::diagnose(db, p.id.clone(), &p.sitio).await?;
    if diagnosis.verdict != webaudit::Verdict::SinRevisar {
        let mut text = diagnosis.verdict.label().to_owned();
        for issue in &diagnosis.issues {
            text.push(' ');
            text.push_str(&issue.text());
        }
        b.add("diagnostico_web", &text);
    }
    let kind = niche::of(&p);
    let templates = messages::Templates::load(&db.paths.home)
        .or_else(|_| messages::Templates::parse_toml(messages::BUNDLED_TEMPLATES))?;
    let script = messages::script_for(&templates, kind);
    for (key, name) in [
        ("dolor", "guion_dolor"),
        ("solucion", "guion_solucion"),
        ("ejemplo", "guion_ejemplo"),
    ] {
        if let Some(text) = script.get(key) {
            b.add(name, text);
        }
    }
    if let Some(price) = settings.offer_prices.get(kind) {
        b.add("precio_desde", price);
    }
    if let Some(link) = niche::ref_link(settings, &p) {
        b.add("enlace", &link);
    }
    let history = db.history(id.to_owned()).await?;
    let recent = history
        .iter()
        .rev()
        .take(4)
        .map(|h| {
            let day = h.created_at.get(..10).unwrap_or_default();
            let step = h
                .sequence_step
                .map(|s| format!(" paso {s}"))
                .unwrap_or_default();
            let answer = h
                .response_type
                .as_deref()
                .filter(|r| !r.is_empty())
                .map(|r| format!(", respuesta {r}"))
                .unwrap_or_default();
            format!(
                "{day} {} {}{step}{answer}",
                h.channel.as_deref().unwrap_or("sin canal"),
                h.interaction_type
            )
        })
        .collect::<Vec<_>>();
    if !recent.is_empty() {
        b.add("historial", &recent.join("; "));
    }
    if let Some(last) = history.iter().rev().find_map(|h| {
        h.message_rendered
            .as_deref()
            .filter(|m| !m.trim().is_empty())
    }) {
        b.add("mensaje_anterior", &ai::short(last, 400));
    }
    Ok(Facts {
        text: b.lines.join("\n"),
        keys: b.keys,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub mensaje: String,
    pub asunto: String,
    /// Keys of the facts this option used, so the user can see what it is based on.
    pub usa: Vec<String>,
    /// Problems `messages::validate` still reports. The user fixes them before sending.
    pub problemas: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct RawOption {
    mensaje: String,
    #[serde(default)]
    asunto: String,
    #[serde(default)]
    usa: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
struct RawOptions {
    opciones: Vec<RawOption>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
struct RawDraft {
    id: String,
    mensaje: String,
    #[serde(default)]
    asunto: String,
    #[serde(default)]
    usa: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
struct RawBatch {
    borradores: Vec<RawDraft>,
}

/// Keeps an option only when it has text of sane size and cites facts that were really provided.
fn accept(
    raw: RawOption,
    keys: &[String],
    channel: &str,
    settings: &Settings,
) -> Option<Suggestion> {
    let text = raw.mensaje.trim().to_owned();
    if text.is_empty() || text.chars().count() > 3000 {
        return None;
    }
    let usa = raw
        .usa
        .iter()
        .map(|k| k.trim().trim_matches(['[', ']']).trim().to_owned())
        .collect::<Vec<_>>();
    if usa.iter().any(|k| !keys.contains(k)) {
        return None;
    }
    let asunto = if channel == "email" {
        raw.asunto.trim().to_owned()
    } else {
        String::new()
    };
    let problemas = messages::validate(&text, channel, &asunto, false, settings);
    Some(Suggestion {
        mensaje: text,
        asunto,
        usa,
        problemas,
    })
}

fn limits(channel: &str) -> &'static str {
    match channel {
        "whatsapp" | "seguimiento" => "65",
        _ => "120",
    }
}

fn vetoed(settings: &Settings) -> String {
    if settings.offer_vetoed.is_empty() {
        "ninguna".into()
    } else {
        settings.offer_vetoed.join(", ")
    }
}

/// Four options for the same message in one call. `draft` may be empty.
pub async fn suggest(
    db: &Db,
    client: &GeminiClient,
    settings: &Settings,
    id: &str,
    channel: &str,
    draft: &str,
) -> Result<Vec<Suggestion>> {
    if !["whatsapp", "email", "seguimiento"].contains(&channel) {
        return Err(invalid("Canal inválido para redacción"));
    }
    if draft.chars().count() > 3000 {
        return Err(invalid("El borrador es demasiado largo para mejorarlo"));
    }
    let facts = gather(db, settings, id).await?;
    let mut values = BTreeMap::new();
    values.insert(
        "modo",
        if channel == "seguimiento" {
            "seguimiento".to_owned()
        } else {
            "primer contacto".to_owned()
        },
    );
    values.insert("canal", channel.to_owned());
    values.insert("datos", facts.text.clone());
    values.insert(
        "borrador",
        if draft.trim().is_empty() {
            "(vacío)".to_owned()
        } else {
            draft.trim().to_owned()
        },
    );
    values.insert("max_palabras", limits(channel).to_owned());
    values.insert("preguntas", "1".to_owned());
    values.insert("vetadas", vetoed(settings));
    let out = ai::run::<RawOptions>(db, client, settings, id, Task::Options, &values, |r| {
        if r.opciones.is_empty() {
            Err(invalid("La IA no devolvió opciones"))
        } else {
            Ok(r)
        }
    })
    .await?;
    let options = out
        .value
        .opciones
        .into_iter()
        .take(4)
        .filter_map(|o| accept(o, &facts.keys, channel, settings))
        .collect::<Vec<_>>();
    if options.is_empty() {
        return Err(invalid(
            "La IA citó datos que no existen o no devolvió texto usable; no se guardó nada.",
        ));
    }
    save(db, id, channel, &options).await?;
    Ok(options)
}

async fn save(db: &Db, id: &str, channel: &str, options: &[Suggestion]) -> Result<()> {
    let (id, channel) = (id.to_owned(), channel.to_owned());
    let json = serde_json::to_string(options)?;
    db.call(move |c| {
        c.execute(
            "INSERT INTO ai_suggestions(prospect_id,channel,options_json,created_at) VALUES (?,?,?,?) ON CONFLICT(prospect_id,channel) DO UPDATE SET options_json=excluded.options_json,created_at=excluded.created_at",
            params![id, channel, json, config::now()],
        )?;
        Ok(())
    })
    .await
}

/// Options saved earlier for this business and channel, newest call only.
pub async fn saved(db: &Db, id: String, channel: String) -> Result<Vec<Suggestion>> {
    db.call(move |c| {
        let json = c
            .query_row(
                "SELECT options_json FROM ai_suggestions WHERE prospect_id=? AND channel=?",
                params![id, channel],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(json
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    })
    .await
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchReport {
    pub requested: usize,
    pub saved: usize,
    pub skipped: usize,
}

fn channel_for(p: &Prospect) -> Option<&'static str> {
    if !p.phone().is_empty() {
        Some("whatsapp")
    } else if !p.email().is_empty() {
        Some("email")
    } else {
        None
    }
}

/// One call for the best businesses of the day that have a contact channel and no saved draft.
pub async fn prepare_today(
    db: &Db,
    client: &GeminiClient,
    settings: &Settings,
    profile: Profile,
    limit: usize,
) -> Result<BatchReport> {
    let limit = limit.clamp(1, 10);
    let page = db
        .page(Query {
            profile,
            view: View::Today,
            contactable: true,
            size: 60,
            ..Default::default()
        })
        .await?;
    let mut chosen: Vec<(Prospect, &'static str)> = vec![];
    for p in page.items {
        if chosen.len() >= limit {
            break;
        }
        let Some(channel) = channel_for(&p) else {
            continue;
        };
        if saved(db, p.id.clone(), channel.to_owned())
            .await?
            .is_empty()
        {
            chosen.push((p, channel));
        }
    }
    if chosen.is_empty() {
        return Ok(BatchReport::default());
    }
    let mut blocks = vec![];
    let mut keys: BTreeMap<String, (Vec<String>, &'static str)> = BTreeMap::new();
    for (p, channel) in &chosen {
        let facts = gather(db, settings, &p.id).await?;
        blocks.push(format!(
            "NEGOCIO id={} canal={channel}\n{}",
            p.id, facts.text
        ));
        keys.insert(p.id.clone(), (facts.keys, channel));
    }
    let mut values = BTreeMap::new();
    values.insert("owner", ai::short(&settings.owner_name, 120));
    values.insert("oferta", ai::short(&settings.offer_text, 300));
    values.insert("datos", blocks.join("\n\n"));
    values.insert("max_whatsapp", limits("whatsapp").to_owned());
    values.insert("max_email", limits("email").to_owned());
    values.insert("vetadas", vetoed(settings));
    let out = ai::run::<RawBatch>(db, client, settings, "lote", Task::Batch, &values, Ok).await?;
    let mut report = BatchReport {
        requested: chosen.len(),
        ..Default::default()
    };
    for draft in out.value.borradores {
        let Some((allowed, channel)) = keys.get(&draft.id) else {
            continue;
        };
        let option = RawOption {
            mensaje: draft.mensaje,
            asunto: draft.asunto,
            usa: draft.usa,
        };
        match accept(option, allowed, channel, settings) {
            Some(s) => {
                save(db, &draft.id, channel, &[s]).await?;
                report.saved += 1;
            }
            None => report.skipped += 1,
        }
    }
    report.skipped += report
        .requested
        .saturating_sub(report.saved + report.skipped);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Vec<String> {
        ["nombre", "diagnostico_web", "oferta"]
            .map(String::from)
            .to_vec()
    }
    fn raw(text: &str, usa: &[&str]) -> RawOption {
        RawOption {
            mensaje: text.into(),
            asunto: "Hola".into(),
            usa: usa.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn an_option_citing_a_fact_that_was_not_given_is_dropped() {
        let s = Settings::default();
        let go = |text: &str, usa: &[&str]| accept(raw(text, usa), &keys(), "whatsapp", &s);
        assert!(go("Hola, ¿platicamos?", &["nombre", "precio_desde"]).is_none());
        assert!(go("Hola, ¿platicamos?", &["nombre"]).is_some());
        assert!(go("   ", &["nombre"]).is_none());
        let bracketed = go("Hola, ¿platicamos?", &["[nombre]", " [oferta] "]).unwrap();
        assert_eq!(bracketed.usa, ["nombre", "oferta"]);
    }

    #[test]
    fn subject_only_travels_with_email() {
        let s = Settings::default();
        let wa = accept(raw("Hola, ¿platicamos?", &[]), &keys(), "whatsapp", &s).unwrap();
        assert!(wa.asunto.is_empty());
        let mail = accept(raw("Hola, ¿platicamos?", &[]), &keys(), "email", &s).unwrap();
        assert_eq!(mail.asunto, "Hola");
    }

    #[tokio::test]
    async fn migration_6_stores_and_returns_the_latest_options() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(config::AppPaths::at(dir.path()).unwrap()).unwrap();
        let one = Suggestion {
            mensaje: "Hola".into(),
            asunto: String::new(),
            usa: vec!["nombre".into()],
            problemas: vec![],
        };
        assert!(
            saved(&db, "p".into(), "whatsapp".into())
                .await
                .unwrap()
                .is_empty()
        );
        save(&db, "p", "whatsapp", std::slice::from_ref(&one))
            .await
            .unwrap();
        let two = Suggestion {
            mensaje: "Otro".into(),
            ..one.clone()
        };
        save(&db, "p", "whatsapp", &[one, two]).await.unwrap();
        assert_eq!(
            saved(&db, "p".into(), "whatsapp".into())
                .await
                .unwrap()
                .len(),
            2
        );
        assert!(
            saved(&db, "p".into(), "email".into())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn facts_come_only_from_local_data_and_never_invent_missing_ones() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(config::AppPaths::at(dir.path()).unwrap()).unwrap();
        db.import_records(vec![Prospect {
            id: "f".into(),
            nombre: "Taquería Uno".into(),
            municipio: "Puebla".into(),
            entidad: "Puebla".into(),
            clase_actividad: "Restaurantes de autoservicio".into(),
            ..Default::default()
        }])
        .await
        .unwrap();
        let settings = Settings {
            owner_name: "Persona".into(),
            ..Default::default()
        };
        let facts = gather(&db, &settings, "f").await.unwrap();
        assert!(facts.keys.contains(&"nombre".to_owned()));
        assert!(facts.text.contains("[diagnostico_web] No tiene sitio web"));
        assert!(
            !facts.keys.contains(&"precio_desde".to_owned()) || !settings.offer_prices.is_empty()
        );
        assert!(!facts.keys.contains(&"historial".to_owned()));
        assert!(!facts.keys.contains(&"enlace".to_owned()));
    }
}
