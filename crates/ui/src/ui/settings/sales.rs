//! «Ventas e IA» inside Mi oferta: niche prices, tracking link, vetoed words and Gemini limits.
use super::*;
use prospect_core::{config, niche};

fn parse_words(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in raw
        .split([',', '\n'])
        .map(str::trim)
        .filter(|w| !w.is_empty())
    {
        let word: String = word.chars().take(60).collect();
        if !out.iter().any(|w| w.eq_ignore_ascii_case(&word)) && out.len() < 100 {
            out.push(word);
        }
    }
    out
}

#[component]
pub(super) fn SalesBlock(mut draft: Signal<Settings>) -> Element {
    let snapshot = draft.read().clone();
    let mut words_epoch = use_signal(|| 0u32);
    let niches = niche::NICHES
        .iter()
        .map(|n| (n.id, n.label))
        .chain([(niche::GENERIC, "Cualquier otro giro")])
        .collect::<Vec<_>>();
    let limit = snapshot.ai_daily_limit.to_string();
    rsx! {
        div { class: "st-block st-offer",
            div { class: "st-block-head",
                strong { "Ventas e IA" }
                span { class: "muted small", "Guiones por nicho, enlace con código y ayuda de Gemini" }
            }
            div { class: "st-offer-grid",
                div { class: "st-offer-wide",
                    span { class: "st-field-label", "Precio «desde» por nicho" }
                    p { class: "muted small", "Con precio, ese nicho usa su guion: dolor concreto, qué le armas, ejemplo, desde cuánto y una pregunta. Vacío: se usa tu mensaje general." }
                }
                for (id, label) in niches {
                    label { key: "{id}",
                        "{label}"
                        TextEntry {
                            initial: snapshot.offer_prices.get(id).cloned().unwrap_or_default(),
                            placeholder: "Ej. $799",
                            oninput: move |e: FormEvent| {
                                let value: String = e.value().trim().chars().take(30).collect();
                                let mut d = draft.write();
                                if value.is_empty() {
                                    d.offer_prices.remove(id);
                                } else {
                                    d.offer_prices.insert(id.to_owned(), value);
                                }
                            },
                        }
                    }
                }
                label { class: "st-offer-wide",
                    "Enlace con código (opcional)"
                    TextEntry {
                        initial: snapshot.offer_ref_url.clone(),
                        placeholder: "https://tusitio.com/sectores/{{nicho}}/?ref={{ref}}",
                        oninput: move |e: FormEvent| draft.write().offer_ref_url = e.value().trim().chars().take(300).collect(),
                    }
                    span { class: "muted small", "Usa {{ref}} (código corto por negocio) y, si quieres, {{nicho}}. Tu sitio puede leer el código para saber de qué mensaje vino la visita." }
                    if !niche::ref_url_ok(&snapshot.offer_ref_url) {
                        span { class: "error small", "Debe empezar con https:// e incluir {{ref}}." }
                    }
                }
                label { class: "st-offer-wide",
                    "Palabras vetadas en tus mensajes"
                    TextEntry {
                        key: "vetoed:{words_epoch}",
                        multiline: true,
                        rows: 3,
                        initial: snapshot.offer_vetoed.join(", "),
                        placeholder: "Separadas por coma",
                        oninput: move |e: FormEvent| draft.write().offer_vetoed = parse_words(&e.value()),
                    }
                    span { class: "muted small", "Un mensaje con alguna de estas palabras se marca para corregir, también el que redacta la IA." }
                }
                div { class: "st-offer-wide",
                    button {
                        r#type: "button",
                        class: "link-button small",
                        onclick: move |_| {
                            let mut d = draft.write();
                            let mut merged = d.offer_vetoed.join(",");
                            merged.push(',');
                            merged.push_str(&config::YS_STUDIO_VETOED.join(","));
                            d.offer_vetoed = parse_words(&merged);
                            words_epoch += 1;
                        },
                        "Agregar lista sugerida de YS Studio"
                    }
                }
                label {
                    "Modelo de Gemini"
                    TextEntry {
                        initial: snapshot.ai_model.clone(),
                        placeholder: config::DEFAULT_AI_MODEL,
                        oninput: move |e: FormEvent| draft.write().ai_model = e.value().trim().to_lowercase(),
                    }
                    if !prospect_core::ai::model_id_ok(&snapshot.ai_model) {
                        span { class: "error small", "Usa un id de modelo de Gemini, p. ej. {config::DEFAULT_AI_MODEL}." }
                    }
                }
                label {
                    "Llamadas a la IA por día"
                    select {
                        value: limit.clone(),
                        onchange: move |e| {
                            if let Ok(v) = e.value().parse::<u32>() {
                                draft.write().ai_daily_limit = v;
                            }
                        },
                        for n in [0u32, 20, 60, 120, 300] {
                            option { key: "{n}", value: "{n}", selected: limit == n.to_string(),
                                if n == 0 { "Apagada" } else { "Hasta {n}" }
                            }
                        }
                    }
                }
                label { class: "st-check st-offer-wide",
                    input {
                        r#type: "checkbox",
                        checked: snapshot.ai_share_private,
                        onchange: move |e| draft.write().ai_share_private = e.checked(),
                    }
                    "Enviar a Gemini mis notas del CRM y respuestas de prospectos"
                }
                p { class: "muted small st-offer-wide",
                    "Apagado, sólo se envían datos públicos del negocio (DENUE y texto de su sitio). En el plan gratuito de Google AI Studio, Google puede usar lo que envías para mejorar sus productos; si activas esta opción, usa una clave del plan de pago."
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn vetoed_words_split_trim_and_dedupe() {
        assert_eq!(
            super::parse_words("control, Caos\n caos ,, sin sorpresas"),
            vec!["control", "Caos", "sin sorpresas"]
        );
    }
}
