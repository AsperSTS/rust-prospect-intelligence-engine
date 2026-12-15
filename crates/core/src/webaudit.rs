//! Web diagnosis of a business, for people who sell websites.
//! Every finding comes from the page the app downloaded; nothing is guessed.
use crate::{Db, Result, config, jobs::JobControl};
use chrono::Datelike;
use rusqlite::{Connection, OptionalExtension, params};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::sync::LazyLock;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS web_audit(
  domain TEXT PRIMARY KEY,
  status TEXT NOT NULL CHECK(status IN ('ok','no_abre')),
  issues TEXT NOT NULL DEFAULT '[]',
  checked_at TEXT NOT NULL
);";

/// Additive migration 5. Never edit SCHEMA after release: add a migration 6 instead.
pub(crate) fn initialize(c: &Connection) -> Result<()> {
    let checksum = format!("{:x}", Sha1::digest(SCHEMA.as_bytes()));
    match c
        .query_row(
            "SELECT checksum FROM app_migrations WHERE version=5",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        Some(old) if old != checksum => Err(crate::invalid(
            "La migración Rust 5 cambió después de aplicarse",
        )),
        Some(_) => Ok(()),
        None => {
            c.execute_batch(SCHEMA)?;
            c.execute(
                "INSERT INTO app_migrations VALUES (5,?,?)",
                params![checksum, config::now()],
            )?;
            Ok(())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", content = "dato", rename_all = "snake_case")]
pub enum Issue {
    SinHttps,
    SinCelular,
    Constructor(String),
    Desactualizado(i32),
    SinContacto,
}
impl Issue {
    pub fn text(&self) -> String {
        match self {
            Self::SinHttps => "No usa HTTPS: el navegador lo marca como no seguro.".into(),
            Self::SinCelular => "No está adaptado para celular.".into(),
            Self::Constructor(name) => format!("Está hecho con {name}."),
            Self::Desactualizado(year) => format!("El pie de página dice {year}."),
            Self::SinContacto => "No vi teléfono, WhatsApp ni correo en la portada.".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    SinSitio,
    SoloRedes,
    ConstructorGratis,
    NoAbre,
    Mejorable,
    SinProblemas,
    SinRevisar,
}
impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Self::SinSitio => "No tiene sitio web",
            Self::SoloRedes => "Solo tiene redes sociales",
            Self::ConstructorGratis => "Su sitio está en un constructor gratuito",
            Self::NoAbre => "Su sitio no abrió cuando lo revisé",
            Self::Mejorable => "Su sitio tiene puntos por mejorar",
            Self::SinProblemas => "Su sitio no muestra problemas evidentes",
            Self::SinRevisar => "Su sitio aún no se ha revisado",
        }
    }
    /// A website could be offered to this business.
    pub fn opportunity(self) -> bool {
        matches!(
            self,
            Self::SinSitio
                | Self::SoloRedes
                | Self::ConstructorGratis
                | Self::NoAbre
                | Self::Mejorable
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnosis {
    pub verdict: Verdict,
    pub issues: Vec<Issue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub ok: bool,
    pub issues: Vec<Issue>,
    pub checked_at: String,
}

const SOCIAL: [&str; 9] = [
    "facebook.com",
    "fb.com",
    "instagram.com",
    "linktr.ee",
    "wa.me",
    "tiktok.com",
    "youtube.com",
    "x.com",
    "twitter.com",
];
const FREE_HOSTS: [(&str, &str); 5] = [
    ("wixsite.com", "Wix"),
    ("wordpress.com", "WordPress.com"),
    ("blogspot.com", "Blogger"),
    ("business.site", "Google Business"),
    ("negocio.site", "Google Business"),
];

fn host_of(sitio: &str) -> String {
    crate::contacts::normalize_url(sitio)
        .and_then(|u| u.host_str().map(str::to_lowercase))
        .unwrap_or_default()
}
fn under(host: &str, base: &str) -> bool {
    host == base || host.ends_with(&format!(".{base}"))
}

/// Verdict from what the record says and, when there is a site, the stored check.
pub fn assess(sitio: &str, stored: Option<&Stored>) -> Diagnosis {
    let sitio = sitio.trim();
    let done = |verdict, issues| Diagnosis { verdict, issues };
    if sitio.is_empty() {
        return done(Verdict::SinSitio, vec![]);
    }
    let host = host_of(sitio);
    if SOCIAL.iter().any(|s| under(&host, s)) {
        return done(Verdict::SoloRedes, vec![]);
    }
    if let Some((_, name)) = FREE_HOSTS.iter().find(|(h, _)| under(&host, h)) {
        return done(
            Verdict::ConstructorGratis,
            vec![Issue::Constructor((*name).into())],
        );
    }
    match stored {
        None => done(Verdict::SinRevisar, vec![]),
        Some(s) if !s.ok => done(Verdict::NoAbre, vec![]),
        Some(s) if s.issues.iter().any(|i| matches!(i, Issue::Constructor(_))) => {
            done(Verdict::ConstructorGratis, s.issues.clone())
        }
        Some(s) if s.issues.is_empty() => done(Verdict::SinProblemas, vec![]),
        Some(s) => done(Verdict::Mejorable, s.issues.clone()),
    }
}

const BUILDERS: [(&str, &str); 8] = [
    ("wixstatic.com", "Wix"),
    ("parastorage.com", "Wix"),
    ("squarespace.com", "Squarespace"),
    ("weebly.com", "Weebly"),
    ("wsimg.com", "GoDaddy"),
    ("jimdo", "Jimdo"),
    ("webnode", "Webnode"),
    ("strikingly.com", "Strikingly"),
];

/// Findings from one downloaded home page. `final_url` is where redirects ended.
pub fn inspect(final_url: &str, html: &str, this_year: i32) -> Vec<Issue> {
    static VIEWPORT: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse("meta[name=viewport i]").unwrap());
    static COPYRIGHT: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)(?:©|&copy;|copyright)[^0-9<]{0,40}((?:19|20)\d{2})(\s*(?:-|–|&ndash;|&#8211;))?",
        )
        .unwrap()
    });
    let mut issues = Vec::new();
    if final_url.starts_with("http://") {
        issues.push(Issue::SinHttps);
    }
    let doc = Html::parse_document(html);
    if doc.select(&VIEWPORT).next().is_none() {
        issues.push(Issue::SinCelular);
    }
    let lower = html.to_lowercase();
    if let Some((_, name)) = BUILDERS.iter().find(|(needle, _)| lower.contains(needle)) {
        issues.push(Issue::Constructor((*name).into()));
    }
    let latest = COPYRIGHT
        .captures_iter(html)
        .filter(|c| c.get(2).is_none())
        .filter_map(|c| c[1].parse::<i32>().ok())
        .max();
    if let Some(year) = latest.filter(|y| *y <= this_year - 3) {
        issues.push(Issue::Desactualizado(year));
    }
    let contact = ["tel:", "mailto:", "wa.me/", "api.whatsapp.com", "whatsapp"];
    if !contact.iter().any(|c| lower.contains(c)) {
        issues.push(Issue::SinContacto);
    }
    issues
}

pub(crate) fn record(c: &Connection, domain: &str, status: &str, issues: &[Issue]) -> Result<()> {
    let status = match status {
        "ok" => "ok",
        "error" | "bloqueado" => "no_abre",
        _ => return Ok(()),
    };
    let issues = if status == "ok" { issues } else { &[] };
    c.execute(
        "INSERT INTO web_audit(domain,status,issues,checked_at) VALUES (?,?,?,?) ON CONFLICT(domain) DO UPDATE SET status=excluded.status,issues=excluded.issues,checked_at=excluded.checked_at",
        params![domain, status, serde_json::to_string(issues)?, config::now()],
    )?;
    Ok(())
}

/// Stored result for the domain of this business, if it was ever checked.
pub async fn stored(db: &Db, prospect_id: String) -> Result<Option<Stored>> {
    db.call(move |c| {
        let row = c
            .query_row(
                "SELECT a.status,a.issues,a.checked_at FROM prospectos p JOIN web_audit a ON a.domain=p.dominio WHERE p.id=?",
                [&prospect_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
            )
            .optional()?;
        Ok(row.map(|(status, issues, checked_at)| Stored {
            ok: status == "ok",
            issues: serde_json::from_str(&issues).unwrap_or_default(),
            checked_at,
        }))
    })
    .await
}

pub async fn diagnose(db: &Db, prospect_id: String, sitio: &str) -> Result<Diagnosis> {
    let stored = stored(db, prospect_id).await?;
    Ok(assess(sitio, stored.as_ref()))
}

/// Opens one business's site now (a few requests). Triggered by the user, never in the background.
pub async fn check_now(db: &Db, prospect_id: String) -> Result<()> {
    let Some(domain) = db
        .call(move |c| {
            Ok(c.query_row(
                "SELECT dominio FROM prospectos WHERE id=?",
                [&prospect_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?)
        })
        .await?
        .filter(|d| !d.is_empty())
    else {
        return Err(crate::invalid("Este negocio no tiene un sitio que revisar"));
    };
    let control = JobControl::new("sitio");
    let result = crate::enrich::domain(&domain, &control).await?;
    if result.status != "ok" && !online().await {
        return Err(crate::invalid(
            "No hay conexión a internet. Intenta de nuevo cuando vuelva.",
        ));
    }
    db.apply_enrichment(domain, result).await?;
    Ok(())
}

/// A failed check means "the site is down" only if the rest of the internet answers.
async fn online() -> bool {
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio::net::lookup_host(("www.google.com", 443)),
    )
    .await
    .is_ok_and(|r| r.is_ok_and(|mut a| a.next().is_some()))
}

pub fn this_year() -> i32 {
    chrono::Local::now().year()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"<html><head><meta name="viewport" content="width=device-width"><title>Taller</title></head><body><a href="tel:2221234567">Llámanos</a><footer>© 2026 Taller</footer></body></html>"#;

    #[test]
    fn a_healthy_page_has_no_findings() {
        assert!(inspect("https://taller.mx/", GOOD, 2026).is_empty());
    }

    #[test]
    fn each_finding_comes_from_the_page() {
        let old = r#"<html><head><link href="https://static.wixstatic.com/x.css"></head><body><p>Bienvenidos</p><footer>Copyright 2017 Taller</footer></body></html>"#;
        let issues = inspect("http://taller.mx/", old, 2026);
        assert_eq!(
            issues,
            vec![
                Issue::SinHttps,
                Issue::SinCelular,
                Issue::Constructor("Wix".into()),
                Issue::Desactualizado(2017),
                Issue::SinContacto,
            ]
        );
        assert!(
            !inspect("https://t.mx/", GOOD.replace("2026", "2024").as_str(), 2026)
                .iter()
                .any(|i| matches!(i, Issue::Desactualizado(_)))
        );
    }

    #[test]
    fn a_year_range_is_a_start_year_not_the_last_update() {
        let page = r#"<meta name="viewport" content="width=device-width"><a href="tel:2221234567">x</a><footer>Taller &copy; 2004&ndash;<span id="y"></span></footer>"#;
        assert!(inspect("https://t.mx/", page, 2026).is_empty());
    }

    #[test]
    fn verdict_follows_the_record_and_the_stored_check() {
        let ok = |issues| Stored {
            ok: true,
            issues,
            checked_at: String::new(),
        };
        assert_eq!(assess("", None).verdict, Verdict::SinSitio);
        assert_eq!(
            assess("https://www.facebook.com/taller", None).verdict,
            Verdict::SoloRedes
        );
        assert_eq!(
            assess("taller.wixsite.com/inicio", None).verdict,
            Verdict::ConstructorGratis
        );
        assert_eq!(assess("taller.mx", None).verdict, Verdict::SinRevisar);
        let bad = Stored {
            ok: false,
            issues: vec![],
            checked_at: String::new(),
        };
        assert_eq!(assess("taller.mx", Some(&bad)).verdict, Verdict::NoAbre);
        assert_eq!(
            assess("taller.mx", Some(&ok(vec![]))).verdict,
            Verdict::SinProblemas
        );
        let found = assess("taller.mx", Some(&ok(vec![Issue::SinCelular])));
        assert_eq!(found.verdict, Verdict::Mejorable);
        assert!(found.verdict.opportunity());
        assert!(!Verdict::SinProblemas.opportunity());
    }

    #[tokio::test]
    async fn enrichment_stores_the_check_and_a_failure_replaces_it() {
        let temp = tempfile::tempdir().unwrap();
        let db = Db::open(config::AppPaths::at(temp.path()).unwrap()).unwrap();
        db.import_records(vec![crate::Prospect {
            id: "a".into(),
            nombre: "Taller".into(),
            sitio: "https://taller.mx".into(),
            dominio: "taller.mx".into(),
            ..Default::default()
        }])
        .await
        .unwrap();
        assert_eq!(
            diagnose(&db, "a".into(), "https://taller.mx")
                .await
                .unwrap()
                .verdict,
            Verdict::SinRevisar
        );
        db.apply_enrichment(
            "taller.mx".into(),
            crate::enrich::Enrichment {
                status: "ok".into(),
                audit: vec![Issue::SinCelular],
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let found = diagnose(&db, "a".into(), "https://taller.mx")
            .await
            .unwrap();
        assert_eq!(
            (found.verdict, found.issues),
            (Verdict::Mejorable, vec![Issue::SinCelular])
        );
        db.apply_enrichment(
            "taller.mx".into(),
            crate::enrich::Enrichment {
                status: "error".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            diagnose(&db, "a".into(), "https://taller.mx")
                .await
                .unwrap()
                .verdict,
            Verdict::NoAbre
        );
    }

    #[tokio::test]
    async fn web_filter_counts_each_situation() {
        let temp = tempfile::tempdir().unwrap();
        let db = Db::open(config::AppPaths::at(temp.path()).unwrap()).unwrap();
        let site = |id: &str, domain: &str| crate::Prospect {
            id: id.into(),
            nombre: id.into(),
            sitio: if domain.is_empty() {
                String::new()
            } else {
                format!("https://{domain}")
            },
            dominio: domain.into(),
            ..Default::default()
        };
        db.import_records(vec![
            site("a", ""),
            site("b", "caido.mx"),
            site("c", "flojo.mx"),
            site("d", "bien.mx"),
        ])
        .await
        .unwrap();
        for (domain, status, audit) in [
            ("caido.mx", "error", vec![]),
            ("flojo.mx", "ok", vec![Issue::SinCelular]),
            ("bien.mx", "ok", vec![]),
        ] {
            db.apply_enrichment(
                domain.into(),
                crate::enrich::Enrichment {
                    status: status.into(),
                    audit,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        }
        let count = |web: &str| {
            let db = db.clone();
            let web = web.to_owned();
            async move {
                db.page(crate::Query {
                    view: crate::View::All,
                    web,
                    size: 50,
                    ..Default::default()
                })
                .await
                .unwrap()
                .total
            }
        };
        assert_eq!(
            (
                count("").await,
                count("sin_sitio").await,
                count("con_sitio").await,
                count("no_abre").await,
                count("mejorable").await
            ),
            (4, 1, 3, 1, 1)
        );
        assert!(
            db.page(crate::Query {
                web: "x".into(),
                ..Default::default()
            })
            .await
            .is_err()
        );
    }

    #[test]
    fn migration_5_is_additive_and_repeatable() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE app_migrations(version INTEGER PRIMARY KEY, checksum TEXT, applied_at TEXT);")
            .unwrap();
        initialize(&c).unwrap();
        initialize(&c).unwrap();
        c.execute("INSERT INTO web_audit VALUES ('x.mx','ok','[]','now')", [])
            .unwrap();
        assert!(
            c.execute(
                "INSERT INTO web_audit VALUES ('y.mx','raro','[]','now')",
                []
            )
            .is_err()
        );
    }

    /// Manual acceptance against live sites: `cargo test --locked -- --ignored --nocapture live_sites`.
    #[tokio::test]
    #[ignore = "uses the network"]
    async fn live_sites() {
        for domain in ["afuego.com", "tresamfood.com", "example.com"] {
            let control = JobControl::new("sitio");
            let found = crate::enrich::domain(domain, &control).await.unwrap();
            let stored = Stored {
                ok: found.status == "ok",
                issues: found.audit.clone(),
                checked_at: String::new(),
            };
            let d = assess(&format!("https://{domain}"), Some(&stored));
            println!("{domain}: {} {:?}", d.verdict.label(), d.issues);
        }
    }

    #[tokio::test]
    async fn several_states_can_be_selected_at_once() {
        let temp = tempfile::tempdir().unwrap();
        let db = Db::open(config::AppPaths::at(temp.path()).unwrap()).unwrap();
        let at = |id: &str, entidad: &str| crate::Prospect {
            id: id.into(),
            nombre: id.into(),
            entidad: entidad.into(),
            ..Default::default()
        };
        db.import_records(vec![
            at("a", "Puebla"),
            at("b", "Nuevo León"),
            at("c", "Jalisco"),
        ])
        .await
        .unwrap();
        let total = |entidad: &str| {
            let db = db.clone();
            let entidad = entidad.to_owned();
            async move {
                db.page(crate::Query {
                    view: crate::View::All,
                    entidad,
                    size: 50,
                    ..Default::default()
                })
                .await
                .unwrap()
                .total
            }
        };
        assert_eq!(total("").await, 3);
        assert_eq!(total("Puebla").await, 1);
        assert_eq!(total("Puebla|Nuevo León").await, 2);
        let (entities, _) = db.present_filters().await.unwrap();
        assert_eq!(entities.len(), 3);
    }

    #[tokio::test]
    async fn map_rows_keep_stage_and_specific_activity() {
        let temp = tempfile::tempdir().unwrap();
        let db = Db::open(config::AppPaths::at(temp.path()).unwrap()).unwrap();
        db.import_records(vec![crate::Prospect {
            id: "m".into(),
            nombre: "m".into(),
            estado: "revisado".into(),
            clase_id: "722514".into(),
            clase_actividad: "Restaurantes de autoservicio".into(),
            latitud: Some(19.0),
            longitud: Some(-98.2),
            ..Default::default()
        }])
        .await
        .unwrap();
        let rows = db.map_businesses(crate::Profile::MiOferta).await.unwrap();
        assert_eq!(rows[0].estado, "nuevo");
        assert_eq!(rows[0].actividad_or_giro(), "Restaurantes de autoservicio");
        assert_eq!(rows[0].clase_id, "722514");
    }
}
