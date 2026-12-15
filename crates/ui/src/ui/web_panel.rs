//! Web diagnosis card in the business sheet: what the site shows, and a manual re-check.
use super::*;
use prospect_core::webaudit::{self, Diagnosis, Verdict};

#[component]
pub(super) fn WebAudit(id: String, sitio: String, domain: String, diagnosis: Diagnosis) -> Element {
    let db = consume_context::<Services>().db;
    let mut ui = use_context::<UiState>();
    let mut working = use_signal(|| false);
    let mut fresh = use_signal(|| None::<Diagnosis>);
    let diagnosis = fresh.read().clone().unwrap_or(diagnosis);
    let can_check = !domain.is_empty();
    let opportunity = diagnosis.verdict.opportunity();
    rsx! {
        div { class: if opportunity { "web-audit opportunity" } else { "web-audit" },
            h3 { class: "section-title", "Su sitio web" }
            p { class: "web-verdict", "{diagnosis.verdict.label()}" }
            if !diagnosis.issues.is_empty() {
                ul { for issue in diagnosis.issues.iter() { li { "{issue.text()}" } } }
            }
            if diagnosis.verdict == Verdict::SinRevisar && !can_check {
                p { class: "muted small", "No pude identificar el dominio de su sitio." }
            }
            if can_check {
                button {
                    class: "button secondary compact",
                    disabled: *working.read(),
                    onclick: move |_| {
                        let (db, id, sitio) = (db.clone(), id.clone(), sitio.clone());
                        working.set(true);
                        spawn(async move {
                            let result = ai_panel::off_ui(async move {
                                webaudit::check_now(&db, id.clone())
                                    .await
                                    .map_err(|e| e.to_string())?;
                                webaudit::diagnose(&db, id, &sitio)
                                    .await
                                    .map_err(|e| e.to_string())
                            })
                            .await;
                            working.set(false);
                            match result {
                                Ok(found) => fresh.set(Some(found)),
                                Err(e) => ui.toast.set(e),
                            }
                        });
                    },
                    if *working.read() { "Revisando…" }
                    else if diagnosis.verdict == Verdict::SinRevisar { "Revisar su sitio" }
                    else { "Volver a revisar" }
                }
            }
        }
    }
}
