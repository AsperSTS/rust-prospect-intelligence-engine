use super::*;
use crate::onboarding::OnboardingControl;
use prospect_core::{config::AutoUpdatePeriod, messages::Templates};
use std::collections::BTreeMap;

mod sales;
mod scope;
mod templates;
mod tokens;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HelpTopic {
    Profile,
    Templates,
    Scope,
    Base,
    Tokens,
    Backup,
}

#[derive(Clone, Copy)]
struct HelpContext {
    topic: Signal<Option<HelpTopic>>,
}

#[component]
pub(super) fn HelpButton(topic: HelpTopic, label: &'static str) -> Element {
    let mut help = try_use_context::<HelpContext>();
    rsx! {
        button {
            class: "st-help-btn",
            r#type: "button",
            title: "Ayuda sobre {label}",
            aria_label: "Ayuda sobre {label}",
            onclick: move |_| {
                if let Some(ref mut ctx) = help {
                    ctx.topic.set(Some(topic));
                }
            },
            "?"
        }
    }
}

#[component]
pub(super) fn InlineTag(label: &'static str, own: bool) -> Element {
    rsx! {
        span { class: if own { "st-inline-pill own" } else { "st-inline-pill biz" },
            span { class: "st-chip-dot", "aria-hidden": "true" }
            "{label}"
        }
    }
}

#[derive(Clone, Copy)]
enum HelpSegment {
    Text(&'static str),
    Tag(&'static str, bool),
}

struct HelpCopy {
    title: &'static str,
    lead: &'static str,
    points: &'static [&'static [HelpSegment]],
    note: &'static str,
}

const PROFILE_POINT_1: &[HelpSegment] = &[
    HelpSegment::Text("Tus datos en plantillas: llenan los bloques "),
    HelpSegment::Tag("Nombre completo", true),
    HelpSegment::Text(", "),
    HelpSegment::Tag("Primer nombre", true),
    HelpSegment::Text(", "),
    HelpSegment::Tag("Número WhatsApp", true),
    HelpSegment::Text(", "),
    HelpSegment::Tag("Diferenciador", true),
    HelpSegment::Text(", "),
    HelpSegment::Tag("Portafolio", true),
    HelpSegment::Text(", "),
    HelpSegment::Tag("LinkedIn", true),
    HelpSegment::Text(", "),
    HelpSegment::Tag("Página web", true),
    HelpSegment::Text(" y cualquier dato extra que crees."),
];
const PROFILE_POINT_2: &[HelpSegment] = &[
    HelpSegment::Text(
        "Diferenciador: es una frase breve que explica qué problema resuelves o qué beneficio concreto ofreces. Lo insertas en cualquier plantilla con ",
    ),
    HelpSegment::Tag("Diferenciador", true),
    HelpSegment::Text("."),
];
const PROFILE_POINT_3: &[HelpSegment] = &[HelpSegment::Text(
    "Metas diarias y apariencia: tus metas ajustan el progreso diario; el modo claro/oscuro se aplica y guarda al instante.",
)];
const PROFILE_POINTS: &[&[HelpSegment]] = &[PROFILE_POINT_1, PROFILE_POINT_2, PROFILE_POINT_3];

const TPL_POINT_1: &[HelpSegment] = &[HelpSegment::Text(
    "Pestañas superiores: cambia entre WhatsApp, Correos (cada correo edita su Asunto y su Mensaje juntos), Seguimientos y Giros.",
)];
const TPL_POINT_2: &[HelpSegment] = &[HelpSegment::Text(
    "Lienzo único en vivo: ves el mensaje con datos de ejemplo y editas cualquier tramo con un clic.",
)];
const TPL_POINT_3: &[HelpSegment] = &[HelpSegment::Text(
    "Bloques interactivos: haz clic arriba para añadir, arrástralos dentro del texto para moverlos, pasa el cursor para ver qué bloque es o pulsa × para quitarlo.",
)];
const TPL_POINTS: &[&[HelpSegment]] = &[TPL_POINT_1, TPL_POINT_2, TPL_POINT_3];

const SCOPE_POINT_1: &[HelpSegment] = &[HelpSegment::Text(
    "Estados: marca uno o varios estados. Si agregas estados nuevos y ya tienes token DENUE, al guardar puede iniciar la descarga.",
)];
const SCOPE_POINT_2: &[HelpSegment] = &[HelpSegment::Text(
    "Tamaño del negocio: filtra según personal ocupado de acuerdo con la oferta seleccionada (Automatización o Web y marketing).",
)];
const SCOPE_POINT_3: &[HelpSegment] = &[HelpSegment::Text(
    "Actualización automática: elige revisión semanal, quincenal, mensual o sólo manual.",
)];
const SCOPE_POINTS: &[&[HelpSegment]] = &[SCOPE_POINT_1, SCOPE_POINT_2, SCOPE_POINT_3];

const BASE_POINT_1: &[HelpSegment] = &[HelpSegment::Text(
    "Por lotes sin perder avance: cada clic en «Actualizar todo» o «Actualizar» descarga el presupuesto seguro y guarda un punto de reanudación.",
)];
const BASE_POINT_2: &[HelpSegment] = &[HelpSegment::Text(
    "Notas y CRM protegidos: actualizar datos públicos de DENUE nunca borra tus notas, estados ni historial de contactos.",
)];
const BASE_POINT_3: &[HelpSegment] = &[HelpSegment::Text(
    "Historial: consulta cuántas altas, cambios o bajas hubo en cada corrida real.",
)];
const BASE_POINTS: &[&[HelpSegment]] = &[BASE_POINT_1, BASE_POINT_2, BASE_POINT_3];

const TOKENS_POINT_1: &[HelpSegment] = &[HelpSegment::Text(
    "DENUE (INEGI): obligatorio para descargar el directorio oficial de establecimientos por estado.",
)];
const TOKENS_POINT_2: &[HelpSegment] = &[HelpSegment::Text(
    "INEGI Indicadores y Banxico SIE: opcionales; enriquecen Indicadores y convierten cifras en Oportunidades.",
)];
const TOKENS_POINT_3: &[HelpSegment] = &[HelpSegment::Text(
    "Comprobación previa: cada clave se valida con su fuente antes de guardarse localmente en tu carpeta privada.",
)];
const TOKENS_POINTS: &[&[HelpSegment]] = &[TOKENS_POINT_1, TOKENS_POINT_2, TOKENS_POINT_3];

const BACKUP_POINT_1: &[HelpSegment] = &[HelpSegment::Text(
    "Qué incluye: toda tu base de negocios, historial CRM, notas, plantillas personalizadas, ajustes y tokens.",
)];
const BACKUP_POINT_2: &[HelpSegment] = &[HelpSegment::Text(
    "Cuándo hacerlo: antes de experimentar cambios grandes en plantillas o al mover tu trabajo a otra computadora.",
)];
const BACKUP_POINTS: &[&[HelpSegment]] = &[BACKUP_POINT_1, BACKUP_POINT_2];

fn help_copy(topic: HelpTopic) -> HelpCopy {
    match topic {
        HelpTopic::Profile => HelpCopy {
            title: "Perfil y diferenciador",
            lead: "Estos datos personalizan automáticamente cada mensaje y definen el ritmo de trabajo que ves en la barra superior.",
            points: PROFILE_POINTS,
            note: "Si editas texto en Perfil o en Plantillas, confirma al final con «Guardar cambios».",
        },
        HelpTopic::Templates => HelpCopy {
            title: "Plantillas de mensajes",
            lead: "Escribe una base por cada situación; la aplicación rota variantes de forma determinista y reemplaza los bloques de color con los datos de cada negocio.",
            points: TPL_POINTS,
            note: "Usa el botón «Nueva plantilla» para duplicar y adaptar un enfoque; luego podrás medir resultados en Analítica.",
        },
        HelpTopic::Scope => HelpCopy {
            title: "Alcance de prospección",
            lead: "Define en qué estados de México buscar prospectos, qué tamaños de negocio te interesan y cada cuánto revisar novedades.",
            points: SCOPE_POINTS,
            note: "Cada cambio en Alcance queda listo al pulsar «Guardar cambios».",
        },
        HelpTopic::Base => HelpCopy {
            title: "Tu base y actualizaciones",
            lead: "Supervisa cuántos negocios reales ya tienes guardados por estado y cuántos giros o segmentos quedan por explorar.",
            points: BASE_POINTS,
            note: "Si un estado dice «Por explorar», vuelve a actualizar cuando quieras seguir avanzando con la siguiente tanda.",
        },
        HelpTopic::Tokens => HelpCopy {
            title: "Tokens de fuentes públicas",
            lead: "Son claves gratuitas a tu nombre para consultar fuentes oficiales directamente desde tu equipo.",
            points: TOKENS_POINTS,
            note: "La aplicación nunca incluye tokens compartidos ni envía tus claves fuera de las fuentes oficiales.",
        },
        HelpTopic::Backup => HelpCopy {
            title: "Respaldo portátil (.zip)",
            lead: "Genera una copia completa de tu operación en un solo archivo comprimido donde tú decidas guardarlo.",
            points: BACKUP_POINTS,
            note: "Guarda el archivo .zip en un lugar privado porque incluye tus tokens personales.",
        },
    }
}

#[component]
fn HelpModal(mut topic: Signal<Option<HelpTopic>>) -> Element {
    let Some(current) = *topic.read() else {
        return rsx! {};
    };
    let copy = help_copy(current);
    rsx! {
        div {
            class: "modal-backdrop",
            tabindex: "-1",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    topic.set(None);
                }
            },
            onclick: move |_| topic.set(None),
            div {
                class: "modal-card st-help-modal",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "st-help-title",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "modal-card-head",
                    h2 { id: "st-help-title", "{copy.title}" }
                    button {
                        class: "toast-close",
                        r#type: "button",
                        aria_label: "Cerrar ayuda",
                        onclick: move |_| topic.set(None),
                        "×"
                    }
                }
                p { class: "st-help-lead", "{copy.lead}" }
                ul { class: "st-help-list",
                    for point in copy.points {
                        li {
                            for seg in *point {
                                match *seg {
                                    HelpSegment::Text(text) => rsx! { "{text}" },
                                    HelpSegment::Tag(label, own) => rsx! { InlineTag { label, own } },
                                }
                            }
                        }
                    }
                }
                p { class: "notice small st-help-tip", "{copy.note}" }
                div { class: "modal-card-footer",
                    button {
                        class: "button primary",
                        r#type: "button",
                        onclick: move |_| topic.set(None),
                        "Entendido"
                    }
                }
            }
        }
    }
}

fn svg_chevron(open: bool) -> Element {
    let d = if open {
        "M3.5 10L8 5.5 12.5 10"
    } else {
        "M3.5 6L8 10.5 12.5 6"
    };
    rsx! {
        svg {
            view_box: "0 0 16 16",
            width: "14",
            height: "14",
            fill: "none",
            "aria-hidden": "true",
            path {
                d: d,
                stroke: "currentColor",
                stroke_width: "1.9",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

fn svg_check() -> Element {
    rsx! {
        svg {
            view_box: "0 0 16 16",
            width: "13",
            height: "13",
            fill: "none",
            "aria-hidden": "true",
            path {
                d: "M3.2 8.4l3 3 6.6-6.8",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

fn svg_backup_shield() -> Element {
    rsx! {
        svg {
            view_box: "0 0 16 16",
            width: "14",
            height: "14",
            fill: "none",
            "aria-hidden": "true",
            path {
                d: "M8 1.5l5 2.1v4c0 3.3-2.1 5.8-5 6.9-2.9-1.1-5-3.6-5-6.9v-4l5-2.1z",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linejoin: "round",
            }
            path {
                d: "M8 5.2v4.3m0 0l-1.8-1.8M8 9.5l1.8-1.8",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

/// Desktop: one .zip (base, ajustes, plantillas y tokens) saved where the user chooses.
/// iOS keeps the private SQLite copy shared through Archivos.
fn run_backup(db: Db, mut ui: UiState) {
    if ui.heavy_task.peek().is_some() {
        return;
    }
    #[cfg(not(target_os = "ios"))]
    {
        let settings = ui.settings.peek().clone();
        spawn(async move {
            let name = format!("prospect-respaldo-{}.zip", prospect_core::config::today());
            let Some(file) = rfd::AsyncFileDialog::new()
                .set_title("Guardar respaldo")
                .set_file_name(name)
                .add_filter("Respaldo de Prospect Intelligence", &["zip"])
                .save_file()
                .await
            else {
                return;
            };
            let mut destination = file.path().to_path_buf();
            if destination
                .extension()
                .is_none_or(|e| !e.eq_ignore_ascii_case("zip"))
            {
                destination.set_extension("zip");
            }
            ui.heavy_task.set(Some("Creando respaldo…".into()));
            let message = match db.backup_archive(destination, settings).await {
                Ok(path) => format!("Respaldo guardado: {}", path.display()),
                Err(e) => e.to_string(),
            };
            ui.heavy_task.set(None);
            ui.toast.set(message);
        });
    }
    #[cfg(target_os = "ios")]
    {
        ui.heavy_task
            .set(Some("Creando respaldo privado de SQLite…".into()));
        spawn(async move {
            let message = match db.backup().await {
                Ok(path) => available_file(path).unwrap_or_else(|e| e),
                Err(e) => e.to_string(),
            };
            ui.heavy_task.set(None);
            ui.toast.set(message);
        });
    }
}

/// Two-to-four mutually exclusive choices shown as one compact control.
#[component]
fn Segmented(
    name: &'static str,
    options: Vec<(String, &'static str)>,
    value: String,
    onpick: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "st-toggle", role: "group", aria_label: name,
            for (code, label) in options {
                {
                    let active = code == value;
                    rsx! {
                        button {
                            key: "{code}",
                            class: if active { "active" } else { "" },
                            r#type: "button",
                            aria_pressed: active,
                            onclick: move |_| onpick.call(code.clone()),
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

fn normalized(mut settings: Settings, profile: &str) -> Settings {
    settings.profile = profile.to_owned();
    settings.entities.sort();
    settings.entities.dedup();
    settings.estratos.sort();
    settings.estratos.dedup();
    settings
}

#[component]
fn ProfilePanel(
    mut draft: Signal<Settings>,
    tpl: templates::DraftState,
    datos_rows: Memo<Vec<(String, String, bool)>>,
    mut open: Signal<bool>,
) -> Element {
    let mut ui = use_context::<UiState>();
    let paths = consume_context::<Services>().db.paths;
    let paths_mode = paths.clone();
    let snapshot = draft.read().clone();
    let datos = datos_rows.read();
    let error = use_signal(String::new);
    let is_open = *open.read();

    rsx! {
        section {
            class: if is_open { "panel st-profile" } else { "panel st-profile collapsed" },
            div { class: "panel-heading",
                h2 { "Perfil" }
                if !is_open {
                    span { class: "muted small st-head-meta",
                        "Oculto · despliega para editar"
                    }
                }
                button {
                    class: "button secondary compact st-collapse-btn",
                    r#type: "button",
                    aria_expanded: if is_open { "true" } else { "false" },
                    title: if is_open { "Ocultar perfil y subir plantillas" } else { "Desplegar perfil" },
                    onclick: move |_| {
                        let next = !*open.peek();
                        open.set(next);
                    },
                    {svg_chevron(is_open)}
                    span {
                        if is_open { "Ocultar perfil" } else { "Desplegar perfil" }
                    }
                }
                HelpButton { topic: HelpTopic::Profile, label: "Perfil" }
            }
            div {
                class: "form-body st-profile-body",
                hidden: !is_open,
                OfferBlock { draft }
                sales::SalesBlock { draft }
                div { class: "st-block-head st-section-head",
                    strong { "Tus datos" }
                    span { class: "muted small", "Se usan en tus mensajes" }
                }
                div { class: "st-profile-grid",
                    label {
                        "Nombre completo"
                        TextEntry {
                            initial: snapshot.owner_name.clone(),
                            placeholder: "Ej. Sofía Méndez",
                            oninput: move |e: FormEvent| draft.write().owner_name = e.value(),
                        }
                    }
                    label {
                        "Número WhatsApp (10 dígitos)"
                        input {
                            r#type: "tel",
                            inputmode: "numeric",
                            maxlength: "12",
                            placeholder: "551-234-5678",
                            value: "{snapshot.owner_whatsapp}",
                            oninput: move |e: FormEvent| {
                                draft.write().owner_whatsapp = crate::wizard::format_mx_phone(&e.value());
                            },
                        }
                    }
                    LinksEditor { draft }
                    for (label, value, in_use) in datos.iter().cloned() {
                        {
                            let edit_label = label.clone();
                            let remove_label = label.clone();
                            rsx! {
                                div { key: "dato-{label}", class: "st-datum",
                                    label {
                                        "{label}"
                                        TextEntry {
                                            initial: value,
                                            oninput: move |e: FormEvent| templates::mutate(tpl, error, |t| {
                                                t.datos.insert(edit_label.clone(), e.value());
                                            }),
                                        }
                                    }
                                    button {
                                        class: "st-icon-btn",
                                        r#type: "button",
                                        disabled: in_use,
                                        aria_label: format!("Eliminar {label}"),
                                        title: if in_use { "En uso: quítalo de tus plantillas para eliminarlo" } else { "Eliminar dato" },
                                        onclick: move |_| templates::mutate(tpl, error, |t| {
                                            t.datos.remove(&remove_label);
                                        }),
                                        "×"
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "st-profile-bottom",
                    div { class: "st-field-wrap st-profile-diff",
                        label {
                            "¿Qué problema resuelves?"
                            TextEntry {
                                initial: snapshot.owner_credential.clone(),
                                placeholder: "Ej. Te ayudo a recibir más clientes por WhatsApp",
                                oninput: move |e: FormEvent| draft.write().owner_credential = e.value(),
                            }
                        }
                    }
                    div { class: "st-block st-profile-goals",
                        div { class: "st-block-head",
                            strong { "Metas diarias" }
                            span { class: "muted small", "0 desactiva" }
                        }
                        div { class: "st-goals",
                            label {
                                hidden: !snapshot.advanced_mode,
                                "Revisar"
                                TextEntry {
                                    kind: "number",
                                    inputmode: "numeric",
                                    initial: snapshot.daily_research.to_string(),
                                    oninput: move |e: FormEvent| if let Ok(goal) = e.value().trim().parse() { draft.write().daily_research = goal; },
                                }
                            }
                            label {
                                "Contactar"
                                TextEntry {
                                    kind: "number",
                                    inputmode: "numeric",
                                    initial: snapshot.daily_contacts.to_string(),
                                    oninput: move |e: FormEvent| if let Ok(goal) = e.value().trim().parse() { draft.write().daily_contacts = goal; },
                                }
                            }
                            label {
                                hidden: !snapshot.advanced_mode,
                                "Seguimientos"
                                TextEntry {
                                    kind: "number",
                                    inputmode: "numeric",
                                    initial: snapshot.daily_followups.to_string(),
                                    oninput: move |e: FormEvent| if let Ok(goal) = e.value().trim().parse() { draft.write().daily_followups = goal; },
                                }
                            }
                        }
                    }
                    div { class: "st-block st-profile-theme",
                        div { class: "st-block-head", strong { "Apariencia" } }
                        Segmented {
                            name: "Apariencia",
                            options: vec![("light".to_owned(), "Claro"), ("dark".to_owned(), "Oscuro")],
                            value: snapshot.theme.clone(),
                            onpick: move |theme: String| {
                                // The theme applies and persists at once; other edits wait for "Guardar cambios".
                                draft.write().theme = theme.clone();
                                let mut applied = ui.settings.peek().clone();
                                if applied.theme != theme {
                                    applied.theme = theme;
                                    if let Err(e) = applied.save(&paths) {
                                        ui.toast.set(e.to_string());
                                    }
                                    ui.settings.set(applied);
                                }
                            },
                        }
                    }
                    div { class: "st-block st-profile-mode",
                        div { class: "st-block-head",
                            strong { "Modo avanzado" }
                            span { class: "muted small", "Métricas, mapa, oportunidades, indicadores y perfiles de oferta" }
                        }
                        Segmented {
                            name: "Modo avanzado",
                            options: vec![("off".to_owned(), "Apagado"), ("on".to_owned(), "Encendido")],
                            value: if snapshot.advanced_mode { "on".to_owned() } else { "off".to_owned() },
                            onpick: move |mode: String| {
                                // Like the theme, the mode applies and persists at once.
                                let on = mode == "on";
                                draft.write().advanced_mode = on;
                                let mut applied = ui.settings.peek().clone();
                                if applied.advanced_mode != on {
                                    applied.advanced_mode = on;
                                    if let Err(e) = applied.save(&paths_mode) {
                                        ui.toast.set(e.to_string());
                                    }
                                    ui.settings.set(applied);
                                }
                            },
                        }
                    }
                }
                if !error.read().is_empty() {
                    p { class: "error small", role: "alert", "{error}" }
                }
            }
        }
    }
}

/// Editable list of the user's own links (web, portfolio, social), max 10.
#[component]
fn LinksEditor(mut draft: Signal<Settings>) -> Element {
    let mut epoch = use_signal(|| 0u32);
    let links = draft.read().owner_links.clone();
    let count = links.len();
    let rows = links.iter().cloned().enumerate().collect::<Vec<_>>();
    rsx! {
        div { class: "st-links st-offer-wide",
            span { class: "st-field-label", "Tus enlaces" }
            for (i, link) in rows {
                div { key: "link-{epoch}-{i}", class: "st-link-row",
                    TextEntry {
                        kind: "url",
                        label: format!("Enlace {}", i + 1),
                        initial: link,
                        placeholder: "https://…",
                        oninput: move |e: FormEvent| {
                            let mut next = draft.peek().owner_links.clone();
                            if let Some(slot) = next.get_mut(i) {
                                *slot = e.value();
                            }
                            draft.write().set_links(next);
                        },
                    }
                    button {
                        class: "st-icon-btn",
                        r#type: "button",
                        aria_label: format!("Quitar enlace {}", i + 1),
                        onclick: move |_| {
                            let mut next = draft.peek().owner_links.clone();
                            if i < next.len() {
                                next.remove(i);
                            }
                            draft.write().set_links(next);
                            epoch += 1;
                        },
                        "×"
                    }
                }
            }
            if count < 10 {
                button {
                    class: "link-button small st-link-add",
                    r#type: "button",
                    onclick: move |_| {
                        let mut next = draft.peek().owner_links.clone();
                        next.push(String::new());
                        draft.write().set_links(next);
                    },
                    "+ Agregar enlace"
                }
            }
        }
    }
}

/// Optional municipality preference, backed by the official INEGI catalog.
#[component]
fn MunicipiosPicker(mut draft: Signal<Settings>) -> Element {
    let mut open = use_signal(|| false);
    let is_open = *open.read();
    let selected = draft.read().offer_municipios.clone();
    rsx! {
        div { class: "st-offer-wide st-muni",
            div { class: "st-block-head",
                span { class: "st-field-label", "Municipios preferidos (opcional)" }
                button {
                    class: "button secondary compact st-muni-toggle",
                    r#type: "button",
                    aria_expanded: if is_open { "true" } else { "false" },
                    onclick: move |_| open.set(!is_open),
                    if is_open { "Ocultar lista" } else { "Elegir municipios" }
                }
            }
            if !selected.is_empty() {
                div { class: "st-chips",
                    for m in selected {
                        {
                            let remove = m.clone();
                            rsx! {
                                span { key: "{m}", class: "st-chip st-offer-chip",
                                    "{m}"
                                    button {
                                        class: "st-chip-remove",
                                        r#type: "button",
                                        aria_label: format!("Quitar {m}"),
                                        onclick: move |_| draft.write().offer_municipios.retain(|x| *x != remove),
                                        "×"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if is_open {
                MunicipiosList { draft }
            }
        }
    }
}

#[derive(Clone, Default)]
struct MunicipioOptions {
    names: Vec<String>,
    error: Option<String>,
}

/// Deduplicates ignoring case and accents; the first spelling wins, so pass the official one first.
fn merge_municipios(official: Vec<String>, local: Vec<String>) -> Vec<String> {
    let mut merged = BTreeMap::new();
    for name in official.into_iter().chain(local) {
        merged
            .entry(prospect_core::catalog::fold(&name))
            .or_insert(name);
    }
    merged.into_values().collect()
}

fn matching_municipios<'a>(names: &'a [String], filter: &str) -> Vec<&'a String> {
    let needle = prospect_core::catalog::fold(filter.trim());
    names
        .iter()
        .filter(|name| prospect_core::catalog::fold(name).contains(&needle))
        .collect()
}

async fn load_municipios(db: Db, entities: Vec<String>) -> MunicipioOptions {
    let control = prospect_core::jobs::JobControl::new("municipios");
    let client = prospect_core::sources::GovernmentClient::new();
    let mut official = Vec::new();
    let mut local = Vec::new();
    let mut error = None;
    for code in entities {
        let fetched = match &client {
            Ok(client) => client
                .municipalities(&code, &control)
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match fetched {
            Ok(names) => official.extend(names),
            Err(e) => {
                let name = prospect_core::config::entity_name(&code).to_owned();
                if let Ok((_, names)) = db.dimensions_for(name.clone()).await {
                    local.extend(names);
                }
                error = Some(format!("{name}: {e}"));
            }
        }
    }
    MunicipioOptions {
        names: merge_municipios(official, local),
        error,
    }
}

const MUNICIPIOS_SHOWN: usize = 120;

#[component]
fn MunicipiosList(mut draft: Signal<Settings>) -> Element {
    let db = consume_context::<Services>().db;
    let mut filter = use_signal(String::new);
    // Memoized so that ticking a municipality does not download the catalog again.
    let entities = use_memo(move || draft.read().entities.clone());
    let mut options = use_resource(move || load_municipios(db.clone(), entities.read().clone()));
    if *options.state().read() == UseResourceState::Pending {
        return rsx! {
            p { class: "muted small", role: "status", "Cargando municipios del INEGI…" }
        };
    }
    let loaded = options.read().clone().unwrap_or_default();
    let selected = draft.read().offer_municipios.clone();
    let matches = matching_municipios(&loaded.names, &filter.read());
    let hidden = matches.len().saturating_sub(MUNICIPIOS_SHOWN);
    rsx! {
        if let Some(error) = &loaded.error {
            div { class: "st-muni-error", role: "alert",
                span {
                    "No se pudo consultar el catálogo del INEGI. "
                    if !loaded.names.is_empty() {
                        "La lista puede estar incompleta. "
                    }
                    "({error})"
                }
                button {
                    class: "button secondary compact",
                    r#type: "button",
                    onclick: move |_| options.restart(),
                    "Reintentar"
                }
            }
        }
        if !loaded.names.is_empty() {
            TextEntry {
                kind: "search",
                class: "st-muni-search",
                label: "Buscar municipio",
                initial: filter.peek().clone(),
                placeholder: "Buscar municipio…",
                oninput: move |e: FormEvent| filter.set(e.value()),
            }
            if matches.is_empty() {
                span { class: "muted small", "Ningún municipio coincide con tu búsqueda." }
            } else {
                div { class: "st-checklist", role: "group", aria_label: "Municipios",
                    for m in matches.into_iter().take(MUNICIPIOS_SHOWN).cloned() {
                        {
                            let checked = selected.contains(&m);
                            let name = m.clone();
                            rsx! {
                                label { key: "{m}", class: "st-check",
                                    input {
                                        r#type: "checkbox",
                                        checked,
                                        onchange: move |e| {
                                            let mut d = draft.write();
                                            if e.checked() {
                                                if !d.offer_municipios.contains(&name) {
                                                    d.offer_municipios.push(name.clone());
                                                }
                                            } else {
                                                d.offer_municipios.retain(|x| *x != name);
                                            }
                                        },
                                    }
                                    span { "{m}" }
                                }
                            }
                        }
                    }
                }
            }
            if hidden > 0 {
                span { class: "muted small", "Hay {hidden} más. Escribe para encontrarlos." }
            }
        }
    }
}

/// "Mi oferta": what the user sells, which giros to download and how to score fit.
#[component]
fn OfferBlock(mut draft: Signal<Settings>) -> Element {
    let mut search = use_signal(String::new);
    let snapshot = draft.read().clone();
    let mut blocks = use_signal(|| {
        let mut initial = Vec::new();
        for c in &snapshot.offer_giros {
            if let Some(s) = prospect_core::catalog::sector_of(c)
                && !initial.iter().any(|id: &String| id == s.id)
            {
                initial.push(s.id.to_owned());
            }
        }
        if initial.is_empty() {
            initial.push(prospect_core::catalog::SECTORS[0].id.to_owned());
        }
        initial
    });
    let current_blocks = blocks.read().clone();
    let all_codes = prospect_core::catalog::all_sector_codes();
    let all_giros = all_codes
        .iter()
        .all(|c| snapshot.offer_giros.iter().any(|g| g == c));
    let can_add_block = current_blocks.len() < prospect_core::catalog::SECTORS.len();
    let query = search.read().clone();
    let matches: Vec<(&'static str, &'static str)> = if query.trim().is_empty() {
        Vec::new()
    } else {
        prospect_core::catalog::search(&query)
            .into_iter()
            .filter(|p| !snapshot.offer_giros.iter().any(|c| c == p.code))
            .take(6)
            .map(|p| (p.code, p.name))
            .collect()
    };
    let threshold = match snapshot.fit_threshold {
        ..=34 => "30",
        35..=49 => "40",
        _ => "60",
    };
    rsx! {
        div { class: "st-block st-offer",
            div { class: "st-block-head",
                strong { "Mi oferta" }
                span { class: "muted small", "Define a quién buscar y qué tan buen candidato es cada negocio" }
            }
            div { class: "st-offer-grid",
                label { class: "st-offer-wide",
                    "¿Qué vendes?"
                    TextEntry {
                        initial: snapshot.offer_text.clone(),
                        placeholder: "Ej. páginas web para negocios",
                        oninput: move |e: FormEvent| {
                            draft.write().offer_text = e.value().chars().take(300).collect();
                        },
                    }
                }
                div { class: "st-offer-wide st-offer-giros",
                    div { class: "st-block-head",
                        strong { "Giros de tu interés" }
                        button {
                            r#type: "button",
                            class: if all_giros { "button compact st-btn-all-giros active" } else { "button compact st-btn-all-giros" },
                            onclick: move |_| {
                                let all = prospect_core::catalog::all_sector_codes();
                                let mut d = draft.write();
                                let already = all.iter().all(|c| d.offer_giros.iter().any(|x| x == c));
                                if already {
                                    d.offer_giros.retain(|x| !all.contains(&x.as_str()));
                                } else {
                                    for c in all {
                                        if !d.offer_giros.iter().any(|x| x == c) {
                                            d.offer_giros.push(c.to_owned());
                                        }
                                    }
                                }
                            },
                            if all_giros { "Quitar todos los giros" } else { "Todos los giros" }
                        }
                        if !snapshot.offer_giros.is_empty() {
                            button {
                                r#type: "button",
                                class: "link-button small",
                                onclick: move |_| draft.write().offer_giros.clear(),
                                "Limpiar"
                            }
                        }
                    }
                    for (idx, block_id) in current_blocks.iter().cloned().enumerate() {
                        {
                            let s = prospect_core::catalog::SECTORS
                                .iter()
                                .find(|sec| sec.id == block_id)
                                .unwrap_or(&prospect_core::catalog::SECTORS[0]);
                            let presets = prospect_core::catalog::presets_in(s.id);
                            let preset_codes: Vec<&'static str> = presets.iter().map(|p| p.code).collect();
                            let whole = s
                                .codes
                                .iter()
                                .all(|c| snapshot.offer_giros.iter().any(|g| g == c));
                            let show_remove = current_blocks.len() > 1;
                            rsx! {
                                div { key: "st-block-{idx}-{block_id}", class: "st-giro-block",
                                    div { class: "st-giro-block-head",
                                        span { class: "st-field-label", "Giro {idx + 1}" }
                                        if show_remove {
                                            button {
                                                r#type: "button",
                                                class: "link-button small",
                                                onclick: move |_| {
                                                    blocks.with_mut(|b| {
                                                        if idx < b.len() && b.len() > 1 {
                                                            b.remove(idx);
                                                        }
                                                    });
                                                },
                                                "Quitar bloque"
                                            }
                                        }
                                    }
                                    select {
                                        value: s.id,
                                        onchange: move |e| {
                                            let next = e.value();
                                            blocks.with_mut(|b| {
                                                if let Some(slot) = b.get_mut(idx) {
                                                    *slot = next;
                                                }
                                            });
                                        },
                                        for sec in prospect_core::catalog::SECTORS.iter() {
                                            option { key: "{sec.id}", value: sec.id, selected: sec.id == s.id, "{sec.name}" }
                                        }
                                    }
                                    div { class: "st-checklist", role: "group", aria_label: "Subcategorías de {s.name}",
                                        label { class: "st-check st-check-all",
                                            input {
                                                r#type: "checkbox",
                                                checked: whole,
                                                onchange: {
                                                    let p_codes = preset_codes.clone();
                                                    move |e| {
                                                        let mut d = draft.write();
                                                        for p in &p_codes {
                                                            d.offer_giros.retain(|c| c != p);
                                                        }
                                                        for code in s.codes {
                                                            if e.checked() {
                                                                if !d.offer_giros.iter().any(|c| c == code) {
                                                                    d.offer_giros.push((*code).to_owned());
                                                                }
                                                            } else {
                                                                d.offer_giros.retain(|c| c != code);
                                                            }
                                                        }
                                                    }
                                                },
                                            }
                                            strong { "Todo este giro" }
                                        }
                                        for p in presets {
                                            {
                                                let code = p.code;
                                                let checked = whole || snapshot.offer_giros.iter().any(|c| c == code);
                                                let p_codes = preset_codes.clone();
                                                rsx! {
                                                    label { key: "{code}", class: "st-check",
                                                        input {
                                                            r#type: "checkbox",
                                                            checked,
                                                            onchange: move |e| {
                                                                let mut d = draft.write();
                                                                if whole {
                                                                    for sc in s.codes {
                                                                        d.offer_giros.retain(|c| c != sc);
                                                                    }
                                                                    for other in &p_codes {
                                                                        if *other != code && !d.offer_giros.iter().any(|c| c == other) {
                                                                            d.offer_giros.push((*other).to_owned());
                                                                        }
                                                                    }
                                                                } else if e.checked() {
                                                                    if !d.offer_giros.iter().any(|c| c == code) {
                                                                        d.offer_giros.push(code.to_owned());
                                                                    }
                                                                } else {
                                                                    d.offer_giros.retain(|c| c != code);
                                                                }
                                                            },
                                                        }
                                                        span { "{p.name}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if can_add_block {
                        button {
                            r#type: "button",
                            class: "button secondary compact",
                            onclick: move |_| {
                                blocks.with_mut(|b| {
                                    let next = prospect_core::catalog::SECTORS
                                        .iter()
                                        .find(|s| !b.iter().any(|id| id == s.id))
                                        .unwrap_or(&prospect_core::catalog::SECTORS[0]);
                                    b.push(next.id.to_owned());
                                });
                            },
                            "+ Agregar otro giro"
                        }
                    }
                    label {
                        "O busca un giro por nombre"
                        TextEntry {
                            initial: query.clone(),
                            placeholder: "Ej. dentista, taller, restaurante…",
                            oninput: move |e: FormEvent| search.set(e.value()),
                        }
                    }
                    if !matches.is_empty() {
                        ul { class: "st-offer-results", role: "listbox",
                            for (code, name) in matches {
                                li { key: "{code}",
                                    button {
                                        class: "st-offer-result",
                                        r#type: "button",
                                        onclick: move |_| {
                                            let mut d = draft.write();
                                            if !d.offer_giros.iter().any(|c| c == code) {
                                                d.offer_giros.push(code.to_owned());
                                            }
                                            drop(d);
                                            search.set(String::new());
                                        },
                                        span { "{name}" }
                                    }
                                }
                            }
                        }
                    }
                    if snapshot.offer_giros.is_empty() {
                        span { class: "muted small", "Elige al menos un giro para descargar negocios." }
                    } else {
                        div { class: "st-chips",
                            for code in snapshot.offer_giros.clone() {
                                {
                                    let remove = code.clone();
                                    let name = prospect_core::catalog::name(&code);
                                    rsx! {
                                        span { key: "{code}", class: "st-chip st-offer-chip",
                                            "{name}"
                                            button {
                                                class: "st-chip-remove",
                                                r#type: "button",
                                                aria_label: format!("Quitar {name}"),
                                                onclick: move |_| draft.write().offer_giros.retain(|c| *c != remove),
                                                "×"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                label {
                    "¿Qué antigüedad prefieres?"
                    select {
                        value: snapshot.offer_maturity.clone(),
                        onchange: move |e| draft.write().offer_maturity = e.value(),
                        for (id, label) in prospect_core::config::OFFER_MATURITY_OPTIONS.iter().copied() {
                            option { key: "{id}", value: id, selected: snapshot.offer_maturity == id, "{label}" }
                        }
                    }
                }
                label {
                    "¿Tiene página web?"
                    select {
                        value: snapshot.offer_web.clone(),
                        onchange: move |e| draft.write().offer_web = e.value(),
                        for (id, label) in prospect_core::config::OFFER_WEB_OPTIONS.iter().copied() {
                            option { key: "{id}", value: id, selected: snapshot.offer_web == id, "{label}" }
                        }
                    }
                }
                label {
                    "¿Cómo prefieres contactarlos?"
                    select {
                        value: snapshot.offer_channel.clone(),
                        onchange: move |e| draft.write().offer_channel = e.value(),
                        for (id, label) in prospect_core::config::OFFER_CHANNEL_OPTIONS.iter().copied() {
                            option { key: "{id}", value: id, selected: snapshot.offer_channel == id, "{label}" }
                        }
                    }
                }
                label {
                    "¿Qué tipo de empresa buscas?"
                    select {
                        value: snapshot.offer_structure.clone(),
                        onchange: move |e| draft.write().offer_structure = e.value(),
                        for (id, label) in prospect_core::config::OFFER_STRUCTURE_OPTIONS.iter().copied() {
                            option { key: "{id}", value: id, selected: snapshot.offer_structure == id, "{label}" }
                        }
                    }
                }
                label {
                    "¿Qué tan cerca de ti?"
                    select {
                        value: format!("{}", snapshot.offer_radius_km as i64),
                        onchange: move |e| {
                            if let Ok(v) = e.value().parse::<f64>() {
                                draft.write().offer_radius_km = v;
                            }
                        },
                        option { key: "0", value: "0", selected: (snapshot.offer_radius_km as i64) == 0, "Cualquier distancia" }
                        for km in [5, 10, 25, 50, 100] {
                            option { key: "{km}", value: "{km}", selected: (snapshot.offer_radius_km as i64) == km, "Hasta {km} km" }
                        }
                    }
                }
                label {
                    "¿Qué quieres priorizar?"
                    select {
                        value: snapshot.offer_signals.clone(),
                        onchange: move |e| draft.write().offer_signals = e.value(),
                        for (id, label) in prospect_core::config::OFFER_SIGNAL_PACKS.iter().copied() {
                            option { key: "{id}", value: id, selected: snapshot.offer_signals == id, "{label}" }
                        }
                    }
                }
                label {
                    "¿Cuántos negocios quieres ver?"
                    select {
                        value: threshold,
                        onchange: move |e| {
                            if let Ok(v) = e.value().parse::<i64>() {
                                draft.write().fit_threshold = v;
                            }
                        },
                        option { value: "30", selected: threshold == "30", "Más negocios (30)" }
                        option { value: "40", selected: threshold == "40", "Equilibrado (40)" }
                        option { value: "60", selected: threshold == "60", "Sólo los mejores (60)" }
                    }
                }
                MunicipiosPicker { draft }
                details { class: "st-block",
                    summary { class: "st-label",
                        if let Some((lat, lon)) = snapshot.user_location() {
                            "Tu ubicación en el mapa: {lat:.4}, {lon:.4}"
                        } else {
                            "Tu ubicación en el mapa (opcional)"
                        }
                    }
                    if let Some(services) = try_consume_context::<Services>() {
                        div { style: "height: 240px; margin-top: 8px;",
                            crate::mapview::LocationPicker {
                                home: services.db.paths.home,
                                lat: snapshot.user_location().map(|p| p.0),
                                lon: snapshot.user_location().map(|p| p.1),
                                center_hint: prospect_core::maps::MEXICO_CITY,
                                on_pick: move |(lat, lon)| draft.write().set_user_location(Some((lat, lon))),
                            }
                        }
                    }
                    if snapshot.user_location().is_some() {
                        button {
                            r#type: "button",
                            class: "link-button small",
                            onclick: move |_| draft.write().set_user_location(None),
                            "Quitar ubicación"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SettingsSaveBar(
    mut draft: Signal<Settings>,
    mut seen: Signal<Settings>,
    tpl: templates::DraftState,
    mut tpl_saved: Signal<String>,
) -> Element {
    let mut ui = use_context::<UiState>();
    let service = consume_context::<Services>();
    let db = service.db.clone();
    let paths = db.paths.clone();
    let saved = ui.settings.read().clone();
    let draft_snap = draft.read().clone();
    let dirty = normalized(draft_snap.clone(), &saved.profile)
        != normalized(saved.clone(), &saved.profile)
        || *tpl.source.read() != *tpl_saved.read();
    let added_states = draft_snap
        .entities
        .iter()
        .any(|code| !saved.entities.contains(code));

    rsx! {
        div { class: "st-savebar",
            if dirty {
                span { class: "st-dirty", role: "status",
                    if added_states {
                        "Nuevo estado seleccionado · guarda cambios"
                    } else {
                        "Cambios sin guardar"
                    }
                }
            }
            button {
                class: if dirty && added_states { "button primary st-save-attention" } else { "button primary" },
                disabled: !dirty,
                onclick: move |_| {
                    let before = ui.settings.peek().clone();
                    let next = normalized(draft.peek().clone(), &before.profile);
                    let source = tpl.source.peek().clone();
                    if source != *tpl_saved.peek() {
                        if let Err(e) = Templates::save(&paths.home, &source) {
                            ui.toast.set(format!("Plantillas sin guardar: {e}"));
                            return;
                        }
                        tpl_saved.set(source);
                    }
                    if let Err(e) = next.save(&paths) {
                        ui.toast.set(e.to_string());
                        return;
                    }
                    let added: Vec<String> = next
                        .entities
                        .iter()
                        .filter(|code| !before.entities.contains(code))
                        .cloned()
                        .collect();
                    draft.set(next.clone());
                    seen.set(next.clone());
                    ui.settings.set(next);
                    ui.revision += 1;
                    ui.toast.set("Cambios guardados.".into());
                    if added.is_empty() {
                        return;
                    }
                    let names = added
                        .iter()
                        .map(|code| prospect_core::config::entity_name(code))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let has_token = paths
                        .secrets()
                        .map(|s| !s.denue.trim().is_empty())
                        .unwrap_or(false);
                    if has_token {
                        job_start_sync(
                            ui,
                            db.clone(),
                            Some(added),
                            false,
                            true,
                            Some(format!("Actualizando · {names}")),
                        );
                    } else {
                        ui.toast.set(format!(
                            "{names} agregado. Configura tu token DENUE en Tokens y fuentes para descargarlo."
                        ));
                    }
                },
                "Guardar cambios"
            }
        }
    }
}

#[component]
pub(super) fn SettingsPanel() -> Element {
    let service = consume_context::<Services>();
    let ui = use_context::<UiState>();
    let pane = ui.settings_tab;
    let profile_open = use_signal(|| true);
    let help_topic = use_signal(|| None::<HelpTopic>);
    use_context_provider(|| HelpContext { topic: help_topic });
    let mut draft = use_signal(|| ui.settings.peek().clone());
    let mut seen = use_signal(|| ui.settings.peek().clone());
    let home = service.db.paths.home.clone();
    let (initial, initial_parsed) = use_hook(|| {
        let src = Templates::source(&home).unwrap_or_else(|_| Templates::bundled_source().into());
        let parsed = Templates::parse_toml(&src).ok();
        (src, parsed)
    });
    let tpl_source = use_signal(|| initial.clone());
    let tpl_parsed = use_signal(|| initial_parsed);
    let tpl = templates::DraftState {
        source: tpl_source,
        parsed: tpl_parsed,
    };
    let tpl_saved = use_signal(|| initial);
    let datos_rows = use_memo(move || {
        let guard = tpl.parsed.read();
        let Some(t) = guard.as_ref() else {
            return Vec::new();
        };
        t.datos
            .iter()
            .map(|(label, value)| {
                let in_use =
                    templates::templates_use_key(t, &prospect_core::messages::data_key(label));
                (label.clone(), value.clone(), in_use)
            })
            .collect::<Vec<_>>()
    });

    // Switching the offer profile elsewhere must not discard edits in progress here.
    use_effect(move || {
        let current = ui.settings.read().clone();
        let previous = seen.peek().clone();
        if previous == current {
            return;
        }
        // Offer and theme change outside the draft; keep the rest of the edits in progress.
        let mut aligned = previous;
        aligned.theme = current.theme.clone();
        let only_live =
            normalized(aligned, &current.profile) == normalized(current.clone(), &current.profile);
        if only_live {
            let mut d = draft.write();
            d.profile = current.profile.clone();
            d.theme = current.theme.clone();
        } else {
            draft.set(current.clone());
        }
        seen.set(current);
    });

    if service.layout == Layout::Ios {
        if mobile::destination() == Destination::Templates {
            return rsx! { mobile::TemplateEditor { onclose: move |_| mobile::back() } };
        }
        return rsx! { MobileSettings { draft } };
    }

    let current_tab = *pane.read();

    rsx! {
        div { class: "settings-work",
            div { class: "st-topline",
                PanelTabs {
                    labels: vec!["Perfil y preferencias", "Base de datos y alcance", "Tokens y fuentes"],
                    active: pane,
                    name: "Ajustes",
                }
                if current_tab < 2 {
                    SettingsSaveBar {
                        draft,
                        seen,
                        tpl,
                        tpl_saved,
                    }
                }
            }
            if current_tab == 0 {
                div { class: "st-grid st-grid-profile",
                    ProfilePanel { draft, tpl, datos_rows, open: profile_open }
                    templates::TemplateCanvas { tpl, settings: draft }
                }
            } else if current_tab == 1 {
                scope::ScopeTab { draft, pane }
            } else {
                tokens::TokensTab { pane }
            }
            HelpModal { topic: help_topic }
        }
    }
}

#[component]
fn MobileSettings(mut draft: Signal<Settings>) -> Element {
    let service = consume_context::<Services>();
    let paths = service.db.paths.clone();
    let mut ui = use_context::<UiState>();
    let onboarding = try_use_context::<OnboardingControl>();
    if let Some(o) = onboarding {
        let _ = *o.revision.read();
    }
    let configured = paths.secrets().unwrap_or_default();
    let mut entity_to_add = use_signal(|| "09".to_owned());
    let mut denue = use_signal(String::new);
    let mut inegi = use_signal(String::new);
    let mut banxico = use_signal(String::new);
    let mut token_epoch = use_signal(|| 0u64);
    let backup_db = service.db.clone();
    let save_paths = paths.clone();
    let secret_paths = paths.clone();
    let page = mobile::destination();

    rsx! {
        div { class: "settings-work",
            if page == Destination::Root {
                mobile::PageMenu {
                    pages: vec![
                        Destination::Identity,
                        Destination::Appearance,
                        Destination::Goals,
                        Destination::DataPreferences,
                        Destination::Credentials,
                        Destination::Backup,
                        Destination::Templates,
                    ],
                }
            }
            div { class: "settings-grid",
                section {
                    class: "panel preferences-panel",
                    hidden: !matches!(page, Destination::Identity | Destination::Appearance | Destination::Goals | Destination::DataPreferences),
                    div { class: "form-body",
                        div { hidden: !matches!(page, Destination::Identity | Destination::Appearance | Destination::Goals),
                            div { hidden: page != Destination::Identity,
                                div { class: "form-row",
                                    label { "Nombre completo" TextEntry { initial: draft.read().owner_name.clone(), oninput: move |e: FormEvent| draft.write().owner_name = e.value() } }
                                    label {
                                        "Número WhatsApp (10 dígitos)"
                                        input {
                                            r#type: "tel",
                                            inputmode: "numeric",
                                            maxlength: "12",
                                            placeholder: "551-234-5678",
                                            value: "{draft.read().owner_whatsapp}",
                                            oninput: move |e: FormEvent| {
                                                draft.write().owner_whatsapp = crate::wizard::format_mx_phone(&e.value());
                                            },
                                        }
                                    }
                                }
                                label { "¿Qué problema resuelves?" TextEntry { multiline: true, initial: draft.read().owner_credential.clone(), placeholder: "Ej. Te ayudo a recibir más clientes por WhatsApp", oninput: move |e: FormEvent| draft.write().owner_credential = e.value() } }
                                LinksEditor { draft }
                            }
                            label {
                                hidden: page != Destination::Appearance,
                                "Apariencia"
                                select {
                                    value: draft.read().theme.clone(),
                                    onchange: move |e| draft.write().theme = e.value(),
                                    option { value: "light", "Claro" }
                                    option { value: "dark", "Oscuro" }
                                }
                            }
                            div { hidden: page != Destination::Goals,
                                h3 { "Metas diarias" }
                                div { class: "goals-settings",
                                    label { "Revisar" TextEntry { kind: "number", initial: draft.read().daily_research.to_string(), oninput: move |e: FormEvent| if let Ok(goal) = e.value().trim().parse() { draft.write().daily_research = goal; } } }
                                    label { "Contactar" TextEntry { kind: "number", initial: draft.read().daily_contacts.to_string(), oninput: move |e: FormEvent| if let Ok(goal) = e.value().trim().parse() { draft.write().daily_contacts = goal; } } }
                                    label { "Seguimientos" TextEntry { kind: "number", initial: draft.read().daily_followups.to_string(), oninput: move |e: FormEvent| if let Ok(goal) = e.value().trim().parse() { draft.write().daily_followups = goal; } } }
                                }
                            }
                        }
                        div { hidden: page != Destination::DataPreferences,
                            h3 { "Estados de interés" }
                            div { class: "selected-entities",
                                for code in draft.read().entities.clone() {
                                    {
                                        let remove = code.clone();
                                        let name = prospect_core::config::entity_name(&code).to_owned();
                                        rsx! {
                                            button {
                                                class: "pill-button",
                                                aria_label: format!("Quitar estado {name}"),
                                                disabled: draft.read().entities.len() <= 1,
                                                onclick: move |_| draft.write().entities.retain(|c| c != &remove),
                                                "{name} ×"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "entity-add",
                                select {
                                    aria_label: "Estado para añadir",
                                    value: entity_to_add.read().clone(),
                                    onchange: move |e| entity_to_add.set(e.value()),
                                    for (code, name) in prospect_core::config::ENTITIES {
                                        option { value: *code, "{name}" }
                                    }
                                }
                                button {
                                    class: "button secondary",
                                    disabled: draft.read().entities.contains(&entity_to_add.read()),
                                    onclick: move |_| {
                                        let code = entity_to_add.read().clone();
                                        let mut d = draft.write();
                                        if !d.entities.contains(&code) {
                                            d.entities.push(code);
                                            d.entities.sort();
                                        }
                                    },
                                    "Añadir estado"
                                }
                            }
                        }
                        div { class: "settings-save",
                            button {
                                class: "button primary",
                                onclick: move |_| {
                                    let mut s = draft.read().clone();
                                    s.profile = ui.settings.peek().profile.clone();
                                    s.entities.sort();
                                    s.entities.dedup();
                                    s.estratos.sort();
                                    s.estratos.dedup();
                                    match s.save(&save_paths) {
                                        Ok(()) => {
                                            ui.settings.set(s);
                                            ui.revision += 1;
                                            ui.toast.set("Preferencias guardadas.".into());
                                        }
                                        Err(e) => ui.toast.set(e.to_string()),
                                    }
                                },
                                "Guardar"
                            }
                        }
                    }
                }
                section {
                    class: "panel",
                    hidden: !matches!(page, Destination::Credentials | Destination::Backup),
                    div { class: "form-body",
                        div { hidden: page != Destination::Credentials,
                            label { "DENUE (INEGI)" TextEntry { key: "m-denue:{token_epoch}", kind: "password", placeholder: if configured.denue.is_empty() { "Sin configurar" } else { "Configurado" }, initial: String::new(), oninput: move |e: FormEvent| denue.set(e.value()) } }
                            crate::onboarding::TokenSourceHint { guide: crate::onboarding::DENUE_GUIDE, hint_class: "token-hint", link_class: "link-button small", url_class: "token-url", on_error: move |msg| ui.toast.set(msg) }
                            label { "INEGI Indicadores (opcional)" TextEntry { key: "m-inegi:{token_epoch}", kind: "password", placeholder: if configured.inegi.is_empty() { "Usar token DENUE" } else { "Configurado" }, initial: String::new(), oninput: move |e: FormEvent| inegi.set(e.value()) } }
                            crate::onboarding::TokenSourceHint { guide: crate::onboarding::INEGI_INDICATORS_GUIDE, hint_class: "token-hint", link_class: "link-button small", url_class: "token-url", on_error: move |msg| ui.toast.set(msg) }
                            label { "Banxico SIE (opcional)" TextEntry { key: "m-banxico:{token_epoch}", kind: "password", placeholder: if configured.banxico.is_empty() { "Sin configurar" } else { "Configurado" }, initial: String::new(), oninput: move |e: FormEvent| banxico.set(e.value()) } }
                            crate::onboarding::TokenSourceHint { guide: crate::onboarding::BANXICO_GUIDE, hint_class: "token-hint", link_class: "link-button small", url_class: "token-url", on_error: move |msg| ui.toast.set(msg) }
                            button {
                                class: "button secondary",
                                disabled: denue.read().trim().is_empty() && inegi.read().trim().is_empty() && banxico.read().trim().is_empty(),
                                onclick: move |_| {
                                    let result = crate::onboarding::save_tokens(&secret_paths, &denue.read(), &inegi.read(), &banxico.read(), false);
                                    match result {
                                        Ok(()) => {
                                            denue.set(String::new());
                                            inegi.set(String::new());
                                            banxico.set(String::new());
                                            token_epoch += 1;
                                            if let Some(mut o) = onboarding {
                                                o.revision += 1;
                                            }
                                            ui.toast.set("Tokens guardados en tu directorio personal".into());
                                            ui.revision += 1;
                                        }
                                        Err(e) => ui.toast.set(e),
                                    }
                                },
                                "Guardar tokens"
                            }
                        }
                        div { hidden: page != Destination::Backup,
                            h3 { "Base personal" }
                            p { class: "muted small path", "{paths.db.display()}" }
                            button {
                                class: "button backup",
                                disabled: ui.heavy_task.read().is_some(),
                                onclick: move |_| run_backup(backup_db.clone(), ui),
                                {svg_backup_shield()}
                                span { "Crear respaldo" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn HelpModalProbe(initial: HelpTopic) -> Element {
        let topic = use_signal(|| Some(initial));
        rsx! { HelpModal { topic } }
    }

    #[test]
    fn help_modal_renders_dialog_for_each_section() {
        let cases = [
            (HelpTopic::Profile, "Perfil y diferenciador"),
            (HelpTopic::Templates, "Plantillas de mensajes"),
            (HelpTopic::Scope, "Alcance de prospección"),
            (HelpTopic::Base, "Tu base y actualizaciones"),
            (HelpTopic::Tokens, "Tokens de fuentes públicas"),
            (HelpTopic::Backup, "Respaldo portátil (.zip)"),
        ];
        for (initial, title) in cases {
            let mut dom =
                VirtualDom::new_with_props(HelpModalProbe, HelpModalProbeProps { initial });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains("role=\"dialog\""), "{title}");
            assert!(html.contains("aria-modal=\"true\""), "{title}");
            assert!(html.contains(title), "{title}");
            assert!(!html.contains("[Tu nombre]"), "{title}");
            assert!(!html.contains("[Valor agregado]"), "{title}");
            assert!(!html.contains("Valor agregado"), "{title}");
            if initial == HelpTopic::Profile {
                assert!(html.contains("Diferenciador"), "{title}");
                assert!(html.contains("Portafolio"), "{title}");
            }
            assert!(html.contains("Entendido"), "{title}");
        }
    }

    #[test]
    fn municipios_merge_and_filter_ignore_accents() {
        let merged = merge_municipios(
            vec!["Querétaro".into(), "Corregidora".into()],
            vec!["QUERETARO".into(), "El Marqués".into()],
        );
        assert_eq!(merged, ["Corregidora", "El Marqués", "Querétaro"]);
        assert_eq!(matching_municipios(&merged, " marques "), ["El Marqués"]);
        assert_eq!(matching_municipios(&merged, "").len(), 3);
    }

    #[derive(Clone, Copy, PartialEq, Props)]
    struct ProfileToggleProbeProps {
        initial_open: bool,
    }

    #[component]
    fn ProfileToggleProbe(props: ProfileToggleProbeProps) -> Element {
        let services = consume_context::<crate::Services>();
        use_context_provider(|| super::review_tests::make_test_ui_state(&services, 0));
        let draft = use_signal(|| services.settings.clone());
        let tpl_source = use_signal(|| Templates::bundled_source().to_owned());
        let tpl_parsed = use_signal(|| Templates::parse_toml(Templates::bundled_source()).ok());
        let tpl = super::templates::DraftState {
            source: tpl_source,
            parsed: tpl_parsed,
        };
        let datos_rows = use_memo(Vec::new);
        let open = use_signal(|| props.initial_open);
        rsx! { ProfilePanel { draft, tpl, datos_rows, open } }
    }

    #[test]
    fn profile_panel_collapses_and_expands_with_clear_chevron() {
        let temp = tempfile::tempdir().unwrap();
        let paths = prospect_core::AppPaths::at(temp.path()).unwrap();
        let settings = prospect_core::Settings::load_desktop(&paths).unwrap();
        let db = prospect_core::Db::open(paths).unwrap();
        let services = crate::Services {
            db,
            settings,
            layout: crate::Layout::Desktop,
        };

        let mut expanded = VirtualDom::new_with_props(
            ProfileToggleProbe,
            ProfileToggleProbeProps { initial_open: true },
        )
        .with_root_context(services.clone());
        expanded.rebuild_in_place();
        let open_html = dioxus_ssr::render(&expanded);
        assert!(open_html.contains("class=\"panel st-profile\""));
        assert!(open_html.contains("aria-expanded=\"true\""));
        assert!(open_html.contains("Ocultar perfil"));
        assert!(open_html.contains("Elegir municipios"));
        assert!(!open_html.contains("Cargando municipios"));
        assert!(open_html.contains("M3.5 10L8 5.5 12.5 10"));

        let mut collapsed = VirtualDom::new_with_props(
            ProfileToggleProbe,
            ProfileToggleProbeProps {
                initial_open: false,
            },
        )
        .with_root_context(services);
        collapsed.rebuild_in_place();
        let closed_html = dioxus_ssr::render(&collapsed);
        assert!(closed_html.contains("class=\"panel st-profile collapsed\""));
        assert!(closed_html.contains("aria-expanded=\"false\""));
        assert!(closed_html.contains("Desplegar perfil"));
        assert!(closed_html.contains("M3.5 6L8 10.5 12.5 6"));
        assert!(closed_html.contains("class=\"form-body st-profile-body\" hidden"));
    }
}
