//! Access tokens for the official sources and the portable backup.
use super::*;
use crate::onboarding::{
    BANXICO_GUIDE, DENUE_GUIDE, INEGI_INDICATORS_GUIDE, TokenInput, TokenSourceGuide,
    use_token_form,
};

#[component]
fn TokenRow(
    id: &'static str,
    title: &'static str,
    purpose: &'static str,
    required: bool,
    ok: bool,
    ok_note: &'static str,
    guide: TokenSourceGuide,
    value: Signal<String>,
    error: Signal<String>,
) -> Element {
    let mut ui = use_context::<UiState>();
    rsx! {
        div { class: "st-token",
            div { class: "st-token-head",
                label { r#for: id, "{title}" }
                span { class: "muted small", if required { "Obligatorio" } else { "Opcional" } }
                if ok {
                    span { class: "st-status ok", {svg_check()} "Ok" }
                } else {
                    span { class: if required { "st-status missing" } else { "st-status" },
                        if required { "Falta" } else { "Sin configurar" }
                    }
                }
            }
            p { class: "muted small",
                "{purpose}"
                if ok && !ok_note.is_empty() { " {ok_note}" }
            }
            TokenInput {
                id: id.to_owned(),
                value,
                error,
                required,
                placeholder: if ok { "Pega otro token sólo si quieres reemplazarlo" } else { "Pega aquí tu token" },
            }
            button {
                class: "link-button small",
                r#type: "button",
                onclick: move |_| {
                    if let Err(e) = open_link(guide.url) {
                        ui.toast.set(e);
                    }
                },
                "{guide.link_label} ↗"
            }
        }
    }
}

#[component]
pub(super) fn TokensTab(mut pane: Signal<usize>) -> Element {
    let service = consume_context::<Services>();
    let paths = service.db.paths.clone();
    let mut ui = use_context::<UiState>();
    let onboarding = try_use_context::<OnboardingControl>();
    if let Some(o) = onboarding {
        let _ = *o.revision.read();
    }
    let _ = *ui.revision.read();
    let configured = paths.secrets().unwrap_or_default();
    let form = use_token_form();
    let on_saved = use_callback(move |()| {
        if let Some(mut o) = onboarding {
            o.revision += 1;
        }
        ui.revision += 1;
        ui.toast.set("Tokens guardados.".into());
    });
    let checking = *form.checking.read();
    let save_paths = paths.clone();
    let skip_paths = paths.clone();
    let backup_db = service.db.clone();
    let shares_denue = !configured.inegi.is_empty() && configured.inegi == configured.denue;
    let advanced = ui.settings.read().advanced_mode;
    let inegi_note: &'static str = if shares_denue {
        "Hoy usa tu token DENUE."
    } else {
        ""
    };

    rsx! {
        div { class: "st-grid st-grid-tokens",
            section { class: "panel st-tokens",
                div { class: "panel-heading",
                    h2 { "Tokens" }
                    span { class: "muted small st-head-meta", "Gratuitos y a tu nombre" }
                    super::HelpButton { topic: super::HelpTopic::Tokens, label: "Tokens" }
                }
                div { class: "form-body",
                    TokenRow {
                        id: "token-denue",
                        title: "DENUE (INEGI)",
                        purpose: "Descarga los negocios de cada estado. Sin él no puedes crear ni actualizar tu base.",
                        required: true,
                        ok: !configured.denue.is_empty(),
                        ok_note: "",
                        guide: DENUE_GUIDE,
                        value: form.denue,
                        error: form.denue_error,
                    }
                    GeminiKeyRow { configured: !configured.gemini.is_empty() }
                    if advanced {
                    TokenRow {
                        id: "token-inegi",
                        title: "INEGI Indicadores",
                        purpose: "Trae indicadores económicos para la pantalla Indicadores.",
                        required: false,
                        ok: !configured.inegi.is_empty(),
                        ok_note: inegi_note,
                        guide: INEGI_INDICATORS_GUIDE,
                        value: form.inegi,
                        error: form.inegi_error,
                    }
                    TokenRow {
                        id: "token-banxico",
                        title: "Banxico SIE",
                        purpose: "Trae el tipo de cambio oficial dólar–peso para tus oportunidades.",
                        required: false,
                        ok: !configured.banxico.is_empty(),
                        ok_note: "",
                        guide: BANXICO_GUIDE,
                        value: form.banxico,
                        error: form.banxico_error,
                    }
                    }
                    div { class: "st-footer",
                        span { class: "muted small", "Cada token se comprueba con su fuente antes de guardarse." }
                        if *form.unverified.read() {
                            button {
                                class: "button secondary",
                                onclick: move |_| form.submit(skip_paths.clone(), false, true, on_saved),
                                "Guardar sin verificar"
                            }
                        }
                        button {
                            class: "button primary",
                            disabled: checking || form.is_empty(),
                            onclick: move |_| form.submit(save_paths.clone(), false, false, on_saved),
                            if checking { "Verificando…" } else { "Verificar y guardar" }
                        }
                    }
                }
            }
            section { class: "panel st-backup",
                div { class: "panel-heading",
                    h2 { "Respaldo" }
                    super::HelpButton { topic: super::HelpTopic::Backup, label: "Respaldo" }
                }
                div { class: "form-body",
                    div { class: "st-block",
                        strong { "Llévate todo en un archivo" }
                        p { class: "muted small",
                            "Un .zip con tus empresas, contactos, notas, plantillas, ajustes y tokens. Tú eliges dónde guardarlo."
                        }
                        div { class: "st-actions",
                            button {
                                class: "button backup",
                                disabled: ui.heavy_task.read().is_some(),
                                onclick: move |_| run_backup(backup_db.clone(), ui),
                                {svg_backup_shield()}
                                span { "Crear respaldo" }
                            }
                        }
                        p { class: "st-warning small",
                            "Incluye tus tokens: guárdalo en un lugar privado y no lo compartas."
                        }
                    }
                    div { class: "st-block",
                        strong { "Cómo recuperarlo" }
                        p { class: "muted small",
                            "En una instalación nueva, la primera pantalla ofrece «Cargar respaldo». Elige tu .zip y continúas donde te quedaste, también al cambiar de equipo o de versión."
                        }
                    }
                    div { class: "st-block",
                        strong { "100% local y sin telemetría" }
                        p { class: "muted small",
                            "La base, tus notas y tus tokens se guardan sólo en este equipo. El autor no recopila telemetría ni tiene acceso a tus datos; la app únicamente consulta las fuentes oficiales cuando tú lo pides."
                        }
                        p { class: "muted small",
                            "Fuente: INEGI, API del DENUE. Los puntajes, filtros y análisis comerciales son propios de esta aplicación y no cuentan con aval del INEGI."
                        }
                        div { class: "st-actions",
                            button {
                                class: "link-button small",
                                onclick: move |_| {
                                    let mut u = ui;
                                    if let Err(e) = crate::ui::open_link("https://www.inegi.org.mx/servicios/api_denue.html") {
                                        u.toast.set(e);
                                    }
                                },
                                "API del DENUE (INEGI) ↗"
                            }
                            button {
                                class: "link-button small",
                                onclick: move |_| {
                                    let mut u = ui;
                                    if let Err(e) = crate::ui::open_link("https://github.com/AsperSTS/rust-prospect-intelligence-engine/blob/main/PRIVACY.md") {
                                        u.toast.set(e);
                                    }
                                },
                                "Política de privacidad ↗"
                            }
                            button {
                                class: "link-button small",
                                onclick: move |_| pane.set(1),
                                "Ver el estado de tu base →"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Optional Google AI Studio key. Checked with a free metadata request before saving.
#[component]
fn GeminiKeyRow(configured: bool) -> Element {
    let service = consume_context::<Services>();
    let mut ui = use_context::<UiState>();
    let value = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut checking = use_signal(|| false);
    let paths = service.db.paths.clone();
    let remove_paths = paths.clone();
    rsx! {
        div { class: "st-token",
            div { class: "st-token-head",
                label { r#for: "token-gemini", "Gemini (Google AI Studio)" }
                span { class: "muted small", "Opcional" }
                if configured {
                    span { class: "st-status ok", {svg_check()} "Ok" }
                } else {
                    span { class: "st-status", "Sin configurar" }
                }
            }
            p { class: "muted small",
                "Busca contactos, resume negocios y mejora borradores. Tú revisas y envías todo. Sin clave, la app funciona igual."
            }
            TokenInput {
                id: "token-gemini".to_owned(),
                value,
                error,
                required: false,
                placeholder: if configured { "Pega otra clave sólo si quieres reemplazarla" } else { "Pega aquí tu clave de Gemini" },
            }
            div { class: "st-actions",
                button {
                    class: "link-button small",
                    r#type: "button",
                    onclick: move |_| {
                        if let Err(e) = open_link("https://aistudio.google.com/apikey") {
                            ui.toast.set(e);
                        }
                    },
                    "Crear clave en Google AI Studio ↗"
                }
                if configured {
                    button {
                        class: "link-button small",
                        r#type: "button",
                        onclick: move |_| {
                            match prospect_core::ai::save_key(&remove_paths, "") {
                                Ok(()) => { ui.revision += 1; ui.toast.set("Clave de Gemini eliminada.".into()); }
                                Err(e) => error.set(e.to_string()),
                            }
                        },
                        "Quitar clave"
                    }
                }
                button {
                    class: "button secondary compact",
                    r#type: "button",
                    disabled: *checking.read() || value.read().trim().is_empty(),
                    onclick: move |_| {
                        let key = value.read().trim().to_owned();
                        let model = ui.settings.read().ai_model.clone();
                        let paths = paths.clone();
                        let mut value = value;
                        checking.set(true);
                        error.set(String::new());
                        spawn(async move {
                            let check_key = key.clone();
                            let checked = tokio::spawn(async move {
                                let client = prospect_core::ai::GeminiClient::new(check_key).map_err(|e| e.to_string())?;
                                client.check(&model).await.map_err(|e| e.to_string())
                            })
                            .await
                            .unwrap_or_else(|_| Err("La verificación se interrumpió".into()));
                            checking.set(false);
                            match checked.and_then(|()| prospect_core::ai::save_key(&paths, &key).map_err(|e| e.to_string())) {
                                Ok(()) => {
                                    value.set(String::new());
                                    ui.revision += 1;
                                    ui.toast.set("Clave de Gemini verificada y guardada.".into());
                                }
                                Err(e) => error.set(e),
                            }
                        });
                    },
                    if *checking.read() { "Verificando…" } else { "Verificar y guardar" }
                }
            }
        }
    }
}
