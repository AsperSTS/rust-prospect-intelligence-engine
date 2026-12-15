//! Gemini assistance in the business card, the draft editor and «Hoy».
//! Everything here suggests; the user confirms contacts, edits and sends by hand.
use super::*;
use prospect_core::ai::{self, GeminiClient};

fn gemini(db: &Db) -> std::result::Result<Option<GeminiClient>, String> {
    GeminiClient::from_paths(&db.paths).map_err(|e| e.to_string())
}

const NO_KEY: &str = "Agrega tu clave de Gemini en Ajustes → Tokens para usar la IA.";

/// Network work runs on the runtime, never on the interface thread.
async fn off_ui<T: Send + 'static>(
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

#[derive(Clone, PartialEq)]
struct AiContextData {
    contacts: Vec<ai::DiscoveredContact>,
    brief: Option<ai::Brief>,
    has_key: bool,
}

/// Pre-contact brief and discovered contact channels for one business.
#[component]
pub(super) fn AiContext(id: String) -> Element {
    let db = consume_context::<Services>().db;
    let mut ui = use_context::<UiState>();
    let mut local = use_signal(|| 0u64);
    let mut working = use_signal(|| None::<&'static str>);
    let mut status = use_signal(String::new);
    let resource_id = id.clone();
    let resource_db = db.clone();
    let data = use_resource(move || {
        let _ = *local.read();
        let _ = *ui.revision.read();
        let id = resource_id.clone();
        let db = resource_db.clone();
        async move {
            Ok::<_, String>(AiContextData {
                contacts: ai::discovered(&db, id.clone())
                    .await
                    .map_err(|e| e.to_string())?,
                brief: ai::latest_brief(&db, id).await.map_err(|e| e.to_string())?,
                has_key: gemini(&db)?.is_some(),
            })
        }
    });
    let Some(Ok(d)) = data.read().as_ref().cloned() else {
        return rsx! {};
    };
    let busy = working.read().is_some();
    let mut run = move |task: &'static str| {
        let db = db.clone();
        let id = id.clone();
        let settings = ui.settings.read().clone();
        working.set(Some(task));
        status.set(String::new());
        spawn(async move {
            let result = off_ui(async move {
                let client = gemini(&db)?.ok_or_else(|| NO_KEY.to_owned())?;
                if task == "contacto" {
                    let r = ai::discover_contacts(&db, &client, &settings, &id)
                        .await
                        .map_err(|e| e.to_string())?;
                    Ok(match (r.added, r.cached) {
                        (0, true) => {
                            "Ya se había buscado este negocio; no hay datos nuevos.".to_owned()
                        }
                        (0, false) => format!(
                            "Sin contactos confiables con fuente.{}",
                            if r.notes.is_empty() {
                                String::new()
                            } else {
                                format!(" {}", r.notes)
                            }
                        ),
                        (n, _) => format!(
                            "{n} dato(s) nuevo(s) sin verificar. Revisa la fuente y confirma."
                        ),
                    })
                } else {
                    ai::brief(&db, &client, &settings, &id)
                        .await
                        .map(|_| String::new())
                        .map_err(|e| e.to_string())
                }
            })
            .await;
            working.set(None);
            status.set(result.unwrap_or_else(|e| e));
            local += 1;
        });
    };
    let mut run_brief = run.clone();
    let review_db = consume_context::<Services>().db;
    rsx! {
        div { class: "hypothesis ai-brief",
            p { class: "eyebrow", "ANTES DE ESCRIBIR · IA" }
            if let Some(b) = d.brief.clone() {
                p { strong { "Qué hacen: " } "{b.que_hacen}" }
                p { strong { "Dolor probable: " } "{b.dolor_probable}" }
                p { strong { "Para abrir la conversación:" } }
                ul { for q in b.preguntas.iter() { li { "{q}" } } }
                if !b.demo.is_empty() {
                    {
                        let link = b.demo.clone();
                        rsx! {
                            button {
                                class: "link-button small",
                                onclick: move |_| if let Err(e) = open_link(&link) { ui.toast.set(e); },
                                "Demo sugerida ↗"
                            }
                        }
                    }
                }
                p { class: "muted small", "Base: {b.base} · Confianza: {b.confianza.id()} · Sugerencia, no dato verificado." }
            } else {
                p { class: "muted small", "Resume qué hace el negocio, su dolor probable y dos preguntas para abrir." }
            }
            button {
                class: "button secondary compact",
                disabled: busy || !d.has_key,
                onclick: move |_| run_brief("resumen"),
                if *working.read() == Some("resumen") { "Resumiendo…" } else if d.brief.is_some() { "Actualizar resumen" } else { "Resumir con IA" }
            }
        }
        div { class: "ai-contacts",
            h3 { class: "section-title", "Contactos encontrados" }
            if d.contacts.is_empty() {
                p { class: "muted small", "Busca su Facebook, ficha de Maps, WhatsApp o sitio. Todo entra «sin verificar» y con su fuente." }
            }
            for c in d.contacts.iter().cloned() {
                {
                    let source = c.source_url.clone();
                    let value_link = c.value.clone();
                    let is_link = c.value.starts_with("http");
                    let confirmed = c.status == "confirmado";
                    let (db_ok, db_no) = (review_db.clone(), review_db.clone());
                    rsx! {
                        div { key: "{c.id}", class: "evidence",
                            strong { "{ai::Channel::label(&c.channel)}" }
                            p { "{c.value}" }
                            span { class: "muted small",
                                if confirmed { "Confirmado" } else { "Sin verificar" }
                                " · confianza {c.confidence}"
                                if !c.cited { " · la búsqueda no citó esta fuente" }
                            }
                            div { class: "action-row",
                                button {
                                    class: "link-button small",
                                    onclick: move |_| if let Err(e) = open_link(&source) { ui.toast.set(e); },
                                    "Ver fuente ↗"
                                }
                                if is_link {
                                    button {
                                        class: "link-button small",
                                        onclick: move |_| if let Err(e) = open_link(&value_link) { ui.toast.set(e); },
                                        "Abrir ↗"
                                    }
                                }
                                if !confirmed {
                                    button {
                                        class: "button secondary compact",
                                        onclick: move |_| {
                                            let db = db_ok.clone();
                                            spawn(async move {
                                                match ai::review_contact(&db, c.id, true).await {
                                                    Ok(()) => ui.revision += 1,
                                                    Err(e) => ui.toast.set(e.to_string()),
                                                }
                                            });
                                        },
                                        "Confirmar"
                                    }
                                }
                                button {
                                    class: "link-button small",
                                    onclick: move |_| {
                                        let db = db_no.clone();
                                        spawn(async move {
                                            match ai::review_contact(&db, c.id, false).await {
                                                Ok(()) => local += 1,
                                                Err(e) => ui.toast.set(e.to_string()),
                                            }
                                        });
                                    },
                                    "Descartar"
                                }
                            }
                        }
                    }
                }
            }
            button {
                class: "button secondary compact",
                disabled: busy || !d.has_key,
                onclick: move |_| run("contacto"),
                if *working.read() == Some("contacto") { "Buscando…" } else { "Buscar contacto con IA" }
            }
            if !d.has_key { p { class: "muted small", "{NO_KEY}" } }
            if !status.read().is_empty() { p { class: "small", role: "status", "{status}" } }
        }
    }
}

/// "Mejorar con IA" and "Agregar enlace" for the editable draft.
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
    let settings = ui.settings.read().clone();
    let has_key = db.paths.secrets().is_ok_and(|s| !s.gemini.is_empty());
    let link = prospect_core::niche::ref_link(&settings, &prospect);
    let link_prospect = prospect.clone();
    let mut replace = move |text: String| {
        body.set(text.clone());
        replaced.set(Some(text));
        epoch += 1;
    };
    rsx! {
        div { class: "action-row",
            button {
                class: "button secondary compact",
                disabled: *working.read() || !has_key,
                title: if has_key { "Reescribe con el guion del nicho y el resumen; luego lo revisas tú." } else { NO_KEY },
                onclick: move |_| {
                    let db = db.clone();
                    let settings = ui.settings.read().clone();
                    let id = prospect.id.clone();
                    let draft = body.read().clone();
                    let subj = subject.read().clone();
                    let channel = channel.clone();
                    working.set(true);
                    spawn(async move {
                        let result = off_ui(async move {
                            let client = gemini(&db)?.ok_or_else(|| NO_KEY.to_owned())?;
                            ai::rewrite(&db, &client, &settings, &id, &channel, &draft, &subj)
                                .await
                                .map_err(|e| e.to_string())
                        })
                        .await;
                        working.set(false);
                        match result {
                            Ok((text, problems)) => {
                                replace(text);
                                ui.toast.set(if problems.is_empty() {
                                    "Borrador mejorado. Revísalo antes de enviarlo.".into()
                                } else {
                                    "Borrador mejorado con avisos: corrígelos antes de enviar.".into()
                                });
                            }
                            Err(e) => ui.toast.set(e),
                        }
                    });
                },
                if *working.read() { "Mejorando…" } else { "Mejorar con IA" }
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
    }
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
    let goal = 20usize;
    rsx! {
        div { class: "ai-today",
            if d.has_key {
                button {
                    class: "button secondary compact",
                    disabled: *working.read(),
                    title: "Busca Facebook, Maps, WhatsApp o sitio de los {goal} negocios con mejor prioridad que no tienen contacto.",
                    onclick: move |_| {
                        let db = db.clone();
                        let settings = ui.settings.read().clone();
                        working.set(true);
                        status.set(String::new());
                        spawn(async move {
                            let result = off_ui(async move {
                                let client = gemini(&db)?.ok_or_else(|| NO_KEY.to_owned())?;
                                let ids = ai::discovery_candidates(&db, profile, goal).await.map_err(|e| e.to_string())?;
                                if ids.is_empty() {
                                    return Ok("No hay negocios nuevos sin contacto por buscar.".to_owned());
                                }
                                let total = ids.len();
                                let r = ai::discover_batch(&db, &client, &settings, ids).await.map_err(|e| e.to_string())?;
                                let mut text = format!("Busqué {} de {total} negocios: {} dato(s) por revisar.", r.searched, r.added);
                                if r.stopped_by_budget { text.push_str(" Se detuvo por el límite diario."); }
                                if r.failed > 0 { text.push_str(&format!(" {} fallaron: {}", r.failed, r.last_error)); }
                                Ok(text)
                            })
                            .await;
                            working.set(false);
                            status.set(result.unwrap_or_else(|e| e));
                            ui.revision += 1;
                        });
                    },
                    if *working.read() { "Buscando contactos…" } else { "Buscar contacto para los {goal} de hoy" }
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
