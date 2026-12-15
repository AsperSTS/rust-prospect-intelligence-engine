//! Gemini assistance in the business card, the draft editor and «Hoy».
//! Everything here suggests; the user confirms contacts, edits and sends by hand.
use super::*;
use prospect_core::ai::{self, GeminiClient};
use prospect_core::assist;

fn gemini(db: &Db) -> std::result::Result<Option<GeminiClient>, String> {
    GeminiClient::from_paths(&db.paths).map_err(|e| e.to_string())
}

const NO_KEY: &str = "Agrega tu clave de Gemini en Ajustes → Tokens para usar la IA.";

/// Network work runs on the runtime, never on the interface thread.
pub(super) async fn off_ui<T: Send + 'static>(
    work: impl std::future::Future<Output = std::result::Result<T, String>> + Send + 'static,
) -> std::result::Result<T, String> {
    tokio::spawn(work)
        .await
        .unwrap_or_else(|_| Err("La tarea de IA se interrumpió".into()))
}

fn open_business(mut ui: UiState, profile: Profile, id: String, nombre: String) {
    ui.query.set(Query {
        profile,
        view: View::All,
        search: nombre,
        ..Default::default()
    });
    ui.selected.set(id);
    ui.screen.set(Screen::Base);
}

const ICON_SPARK: &str = r#"<svg viewBox="0 0 16 16"><path d="M8 1.5 9.6 6.4 14.5 8 9.6 9.6 8 14.5 6.4 9.6 1.5 8 6.4 6.4Z"/></svg>"#;

fn fact_label(key: &str) -> &str {
    match key {
        "nombre" => "nombre",
        "actividad" => "giro",
        "lugar" => "ubicación",
        "tamano" => "tamaño",
        "quien_escribe" => "tu nombre",
        "oferta" => "tu oferta",
        "senales_publicas" => "texto público",
        "diagnostico_web" => "revisión del sitio",
        "guion_dolor" | "guion_solucion" | "guion_ejemplo" => "guion del giro",
        "precio_desde" => "tu precio",
        "enlace" => "tu enlace",
        "historial" => "historial",
        "mensaje_anterior" => "mensaje anterior",
        other => other,
    }
}

/// "Sugerir con IA": four options in one call, built only from the business's saved data.
#[component]
pub(super) fn DraftTools(
    prospect: Prospect,
    channel: String,
    body: Signal<String>,
    subject: Signal<String>,
    replaced: Signal<Option<String>>,
    epoch: Signal<u32>,
) -> Element {
    let db = consume_context::<Services>().db;
    let mut ui = use_context::<UiState>();
    let mut working = use_signal(|| false);
    let mut local = use_signal(|| 0u64);
    let mut open_list = use_signal(|| false);
    let settings = ui.settings.read().clone();
    let has_key = db.paths.secrets().is_ok_and(|s| !s.gemini.is_empty());
    let link = prospect_core::niche::ref_link(&settings, &prospect);
    let link_prospect = prospect.clone();
    let mut replace = move |text: String| {
        body.set(text.clone());
        replaced.set(Some(text));
        epoch += 1;
    };
    let saved_db = db.clone();
    let (saved_id, saved_channel) = (prospect.id.clone(), channel.clone());
    let saved = use_resource(move || {
        let _ = *local.read();
        let (db, id, channel) = (saved_db.clone(), saved_id.clone(), saved_channel.clone());
        async move { assist::saved(&db, id, channel).await.unwrap_or_default() }
    });
    let options = saved.read().clone().unwrap_or_default();
    let title = if channel == "seguimiento" {
        "Cuatro opciones de seguimiento con lo que ya sabemos de este negocio y tu historial."
    } else {
        "Cuatro opciones de este mensaje, escritas solo con los datos guardados del negocio."
    };
    rsx! { div { class: "suggestion-wrap",
        div { class: "action-row",
            button {
                class: "button secondary compact with-icon",
                disabled: *working.read() || !has_key,
                title: if has_key { title } else { NO_KEY },
                onclick: move |_| {
                    let db = db.clone();
                    let settings = ui.settings.read().clone();
                    let id = prospect.id.clone();
                    let draft = body.read().clone();
                    let channel = channel.clone();
                    working.set(true);
                    spawn(async move {
                        let result = off_ui(async move {
                            let client = gemini(&db)?.ok_or_else(|| NO_KEY.to_owned())?;
                            assist::suggest(&db, &client, &settings, &id, &channel, &draft)
                                .await
                                .map_err(|e| e.to_string())
                        })
                        .await;
                        working.set(false);
                        match result {
                            Ok(_) => {
                                local += 1;
                                open_list.set(true);
                            }
                            Err(e) => ui.toast.set(e),
                        }
                    });
                },
                span { class: "fi", aria_hidden: "true", dangerous_inner_html: ICON_SPARK }
                if *working.read() { "Pensando…" } else if options.is_empty() { "Sugerir con IA" } else { "Sugerir de nuevo" }
            }
            if !options.is_empty() {
                button {
                    class: "button secondary compact",
                    aria_expanded: *open_list.read(),
                    onclick: move |_| { let now = !*open_list.read(); open_list.set(now); },
                    "Ver opciones ({options.len()})"
                }
            }
            if let Some(link) = link {
                button {
                    class: "button secondary compact",
                    title: "{link}",
                    onclick: move |_| {
                        let text = prospect_core::messages::with_ref_link(&body.read(), &ui.settings.read(), &link_prospect);
                        replace(text);
                    },
                    "Agregar enlace con código"
                }
            }
        }
        if !options.is_empty() && *open_list.read() {
            div { class: "suggestions", role: "list", aria_label: "Opciones de la IA",
                div { class: "suggestions-head",
                    strong { "Opciones de la IA" }
                    button { class: "icon-tool ghost", title: "Cerrar", aria_label: "Cerrar opciones", onclick: move |_| open_list.set(false),
                        span { class: "fi", aria_hidden: "true", dangerous_inner_html: r#"<svg viewBox="0 0 16 16"><path d="m4 4 8 8M12 4l-8 8"/></svg>"# }
                    }
                }
                for (n, option) in options.iter().cloned().enumerate() {
                    {
                        let text = option.mensaje.clone();
                        let asunto = option.asunto.clone();
                        let used = option.usa.iter().map(|k| fact_label(k)).collect::<Vec<_>>().join(", ");
                        rsx! {
                            div { key: "{n}", class: "suggestion", role: "listitem",
                                p { class: "suggestion-text", "{option.mensaje}" }
                                if !used.is_empty() { span { class: "muted small", "Usa: {used}" } }
                                for problem in option.problemas.iter() { span { class: "small warn", "{problem}" } }
                                button {
                                    class: "button secondary compact",
                                    onclick: move |_| {
                                        if !asunto.is_empty() { subject.set(asunto.clone()); }
                                        replace(text.clone());
                                        open_list.set(false);
                                    },
                                    "Usar esta"
                                }
                            }
                        }
                    }
                }
            }
        }
    } }
}

#[derive(Clone, PartialEq)]
struct TodayAiData {
    pending: Vec<ai::PendingReview>,
    used: u32,
    limit: u32,
    has_key: bool,
}

/// Batch contact search for the best businesses without contact, plus the review list.
#[component]
pub(super) fn TodayAi(profile: Profile) -> Element {
    let db = consume_context::<Services>().db;
    let mut ui = use_context::<UiState>();
    let mut working = use_signal(|| false);
    let mut status = use_signal(String::new);
    let resource_db = db.clone();
    let data = use_resource(move || {
        let _ = *ui.revision.read();
        let settings = ui.settings.read().clone();
        let db = resource_db.clone();
        async move {
            let (used, limit) = ai::usage_today(&db, &settings)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(TodayAiData {
                pending: ai::pending_review(&db).await.map_err(|e| e.to_string())?,
                used,
                limit,
                has_key: gemini(&db)?.is_some(),
            })
        }
    });
    let Some(Ok(d)) = data.read().as_ref().cloned() else {
        return rsx! {};
    };
    if !d.has_key && d.pending.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "ai-today",
            if d.has_key {
                button {
                    class: "button secondary compact with-icon",
                    disabled: *working.read(),
                    title: "Redacta de una vez el primer mensaje de los mejores negocios de hoy con teléfono o correo. Tú los revisas y envías.",
                    onclick: move |_| {
                        let db = db.clone();
                        let settings = ui.settings.read().clone();
                        working.set(true);
                        status.set(String::new());
                        spawn(async move {
                            let result = off_ui(async move {
                                let client = gemini(&db)?.ok_or_else(|| NO_KEY.to_owned())?;
                                let r = assist::prepare_today(&db, &client, &settings, profile, 10).await.map_err(|e| e.to_string())?;
                                Ok(if r.requested == 0 {
                                    "No hay negocios nuevos con contacto y sin borrador.".to_owned()
                                } else if r.skipped > 0 {
                                    format!("{} borradores listos, {} descartados por citar datos que no existen. Ábrelos desde la lista.", r.saved, r.skipped)
                                } else {
                                    format!("{} borradores listos. Ábrelos desde la lista.", r.saved)
                                })
                            })
                            .await;
                            working.set(false);
                            status.set(result.unwrap_or_else(|e| e));
                            ui.revision += 1;
                        });
                    },
                    span { class: "fi", aria_hidden: "true", dangerous_inner_html: ICON_SPARK }
                    if *working.read() { "Redactando…" } else { "Preparar mensajes de hoy" }
                }
                span { class: "muted small", "IA hoy: {d.used}/{d.limit}" }
            }
            if !status.read().is_empty() { span { class: "small", role: "status", "{status}" } }
            if !d.pending.is_empty() {
                details { class: "ai-review",
                    summary { "Contactos por revisar ({d.pending.len()})" }
                    for item in d.pending.iter().cloned() {
                        button {
                            key: "{item.id}",
                            class: "queue-item",
                            onclick: move |_| open_business(ui, profile, item.id.clone(), item.nombre.clone()),
                            div { class: "queue-title", strong { "{item.nombre}" } span { class: "score-chip", "{item.count}" } }
                            p { "{item.municipio}" }
                        }
                    }
                }
            }
        }
    }
}
