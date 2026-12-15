//! Sales niches, per-prospect tracking codes and the user's vetoed words.
use crate::{Prospect, Settings};
use regex::Regex;
use sha1::{Digest, Sha1};

pub struct Niche {
    pub id: &'static str,
    pub label: &'static str,
    /// SCIAN prefixes (sector, subsector or rama). Pending verification against the
    /// official INEGI catalog before claiming coverage.
    pub scian: &'static [&'static str],
    /// Rule-engine giro names that map to this niche when the class code is missing.
    pub giros: &'static [&'static str],
}

pub const NICHES: &[Niche] = &[
    Niche {
        id: "construccion",
        label: "Construcción",
        scian: &["23"],
        giros: &["Constructora / contratista"],
    },
    Niche {
        id: "transporte",
        label: "Transporte y fletes",
        scian: &["484", "488", "492", "493"],
        giros: &["Transporte", "Logística", "Almacén"],
    },
    Niche {
        id: "distribuidoras",
        label: "Distribuidoras",
        scian: &["43"],
        giros: &["Comercializadora B2B"],
    },
    Niche {
        id: "contadores",
        label: "Despachos contables (aliados)",
        scian: &["5412"],
        giros: &[],
    },
];

pub const GENERIC: &str = "generico";

/// Niche id for a business: SCIAN class first, then the rule-engine giro, else `generico`.
pub fn of(p: &Prospect) -> &'static str {
    let clase = p.clase_id.trim();
    NICHES
        .iter()
        .find(|n| !clase.is_empty() && n.scian.iter().any(|s| clase.starts_with(s)))
        .or_else(|| NICHES.iter().find(|n| n.giros.contains(&p.giro.as_str())))
        .map(|n| n.id)
        .unwrap_or(GENERIC)
}

pub fn label(id: &str) -> &'static str {
    NICHES
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.label)
        .unwrap_or("Genérico")
}

/// Short, stable, case-insensitive code for a prospect (7 chars, no look-alike letters).
pub fn ref_code(prospect_id: &str) -> String {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let digest = Sha1::digest(format!("ref:{prospect_id}").as_bytes());
    let mut n = u64::from_be_bytes(digest[..8].try_into().unwrap_or([0; 8]));
    let mut out = String::with_capacity(7);
    for _ in 0..7 {
        out.push(char::from(ALPHABET[(n % ALPHABET.len() as u64) as usize]));
        n /= ALPHABET.len() as u64;
    }
    out
}

/// Empty, or an https link that carries `{ref}` and only the `{ref}`/`{nicho}` placeholders.
pub fn ref_url_ok(template: &str) -> bool {
    let t = template.trim();
    if t.is_empty() {
        return true;
    }
    if t.chars().count() > 300 || t.chars().any(char::is_whitespace) || !t.contains("{ref}") {
        return false;
    }
    let filled = t.replace("{ref}", "abc2345").replace("{nicho}", GENERIC);
    if filled.contains(['{', '}']) {
        return false;
    }
    url::Url::parse(&filled)
        .map(|u| u.scheme() == "https" && u.host_str().is_some())
        .unwrap_or(false)
}

/// The tracking link for one prospect, if the user configured one.
pub fn ref_link(settings: &Settings, p: &Prospect) -> Option<String> {
    let t = settings.offer_ref_url.trim();
    if t.is_empty() || !ref_url_ok(t) {
        return None;
    }
    Some(
        t.replace("{ref}", &ref_code(&p.id))
            .replace("{nicho}", of(p)),
    )
}

/// Host of the configured tracking link: links to it are allowed in first messages.
pub fn ref_host(settings: &Settings) -> Option<String> {
    let t = settings.offer_ref_url.trim();
    if t.is_empty() || !ref_url_ok(t) {
        return None;
    }
    let filled = t.replace("{ref}", "x").replace("{nicho}", GENERIC);
    url::Url::parse(&filled)
        .ok()
        .and_then(|u| u.host_str().map(str::to_lowercase))
}

/// Vetoed words or phrases present in `text`, matched as whole words, ignoring case and accents.
pub fn vetoed_hits(text: &str, vetoed: &[String]) -> Vec<String> {
    let haystack = crate::catalog::fold(text);
    vetoed
        .iter()
        .filter(|word| {
            let needle = crate::catalog::fold(word.trim());
            if needle.is_empty() {
                return false;
            }
            let pattern = format!(
                r"(?:^|[^\p{{L}}\p{{N}}]){}(?:$|[^\p{{L}}\p{{N}}])",
                regex::escape(&needle)
            );
            Regex::new(&pattern).is_ok_and(|re| re.is_match(&haystack))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prospect(clase: &str, giro: &str) -> Prospect {
        Prospect {
            id: "p1".into(),
            clase_id: clase.into(),
            giro: giro.into(),
            ..Default::default()
        }
    }

    #[test]
    fn niche_uses_scian_then_giro_then_generic() {
        assert_eq!(of(&prospect("236110", "")), "construccion");
        assert_eq!(of(&prospect("484121", "")), "transporte");
        assert_eq!(of(&prospect("431110", "")), "distribuidoras");
        assert_eq!(of(&prospect("541211", "")), "contadores");
        assert_eq!(of(&prospect("", "Logística")), "transporte");
        assert_eq!(of(&prospect("621211", "Otro")), GENERIC);
    }

    #[test]
    fn ref_codes_are_short_stable_and_distinct() {
        let a = ref_code("denue-1");
        assert_eq!(a.len(), 7);
        assert_eq!(a, ref_code("denue-1"));
        assert_ne!(a, ref_code("denue-2"));
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn ref_url_requires_https_and_ref_placeholder() {
        assert!(ref_url_ok(""));
        assert!(ref_url_ok(
            "https://www.ystudiomx.com/sectores/{nicho}/?ref={ref}"
        ));
        assert!(!ref_url_ok("http://www.ystudiomx.com/?ref={ref}"));
        assert!(!ref_url_ok("https://www.ystudiomx.com/"));
        assert!(!ref_url_ok("https://x.com/?ref={ref}&u={otro}"));
        let settings = Settings {
            offer_ref_url: "https://www.ystudiomx.com/sectores/{nicho}/?ref={ref}".into(),
            ..Default::default()
        };
        let link = ref_link(&settings, &prospect("236110", "")).unwrap();
        assert!(link.starts_with("https://www.ystudiomx.com/sectores/construccion/?ref="));
        assert_eq!(ref_host(&settings).as_deref(), Some("www.ystudiomx.com"));
    }

    #[test]
    fn vetoed_words_match_whole_words_without_accents() {
        let words: Vec<String> = ["control", "diagnóstico", "sin sorpresas", "Y&S"]
            .map(String::from)
            .to_vec();
        let hits = vetoed_hits(
            "Te doy un DIAGNOSTICO y control total, sin sorpresas.",
            &words,
        );
        assert_eq!(hits, vec!["control", "diagnóstico", "sin sorpresas"]);
        assert!(vetoed_hits("¿Cómo controlan hoy sus obras?", &words).is_empty());
        assert_eq!(vetoed_hits("Soy de Y&S.", &words), vec!["Y&S"]);
    }
}
