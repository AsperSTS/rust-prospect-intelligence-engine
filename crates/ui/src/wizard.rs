//! Guided first-run setup: token, territory, size, giros, offer and update cadence.
use crate::{
    Layout, Services,
    onboarding::{
        DENUE_GUIDE, DirectoryFieldIcon, OnboardingControl, TokenInput, TokenSourceHint,
        pick_backup_file, use_token_form,
    },
    ui,
};
use dioxus::prelude::*;
use prospect_core::{
    AppPaths, Settings,
    catalog::{self, SECTORS, fold},
    config::{
        AutoUpdatePeriod, ENTITIES, OFFER_CHANNEL_OPTIONS, OFFER_MATURITY_OPTIONS,
        OFFER_SIGNAL_PACKS, OFFER_STRUCTURE_OPTIONS, OFFER_WEB_OPTIONS,
    },
    jobs::JobControl,
    messages::{offer_message_previews, set_offer_whatsapp},
    sources::GovernmentClient,
};
use std::{collections::HashMap, sync::Arc};

const STEP_NAMES: [&str; 8] = [
    "Token",
    "Estados",
    "Municipios",
    "Tamaño",
    "Giros",
    "Oferta",
    "Mensaje",
    "Listo",
];
const STEPS: usize = STEP_NAMES.len();
const MUNICIPIOS_STEP: usize = 3;
const MESSAGE_STEP: usize = 7;
/// Mirrors the `offer_municipios` limit enforced by `Settings::validate`.
const MAX_MUNICIPIOS: usize = 500;
/// Mirrors the limit enforced by `set_offer_whatsapp`.
const MAX_MESSAGE: usize = 600;
const MESSAGE_STARTER: &str = "Hola, buen día. Soy {owner}. Me dedico a {oferta}. {problema} Vi {nombre} y me gustaría saber con quién puedo platicar una propuesta breve.";
const PLACEHOLDERS: [(&str, &str); 4] = [
    ("{nombre}", "Nombre del negocio"),
    ("{owner}", "Tu nombre"),
    ("{oferta}", "Lo que vendes"),
    ("{problema}", "Problema que resuelves"),
];

/// DENUE employee strata: (code, people range, friendly size).
const SIZES: [(&str, &str, &str); 7] = [
    ("1", "0–5", "Micro"),
    ("2", "6–10", "Micro"),
    ("3", "11–30", "Pequeña"),
    ("4", "31–50", "Pequeña"),
    ("5", "51–100", "Mediana"),
    ("6", "101–250", "Mediana"),
    ("7", "251+", "Grande"),
];

const PERIODS: [(AutoUpdatePeriod, &str); 3] = [
    (AutoUpdatePeriod::Disabled, "Sólo manual"),
    (AutoUpdatePeriod::Weekly, "Cada semana"),
    (AutoUpdatePeriod::Monthly, "Cada mes"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum MessageChoice {
    /// Keep the bundled styles rotating; also the result of skipping the step.
    #[default]
    Vary,
    Style(String),
    Custom,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WizardChoices {
    pub entities: Vec<String>,
    /// Selected (state code, municipality name) pairs; empty means every municipality.
    pub municipios: Vec<(String, String)>,
    pub estratos: Vec<String>,
    pub giros: Vec<String>,
    pub offer_text: String,
    pub problem: String,
    pub name: String,
    pub whatsapp: String,
    pub signals: String,
    pub maturity: String,
    pub web: String,
    pub channel: String,
    pub structure: String,
    pub radius_km: f64,
    pub message: MessageChoice,
    pub custom_message: String,
    pub period: AutoUpdatePeriod,
    pub user_location: Option<(f64, f64)>,
}

impl Default for WizardChoices {
    fn default() -> Self {
        Self {
            entities: Vec::new(),
            municipios: Vec::new(),
            estratos: Vec::new(),
            giros: Vec::new(),
            offer_text: String::new(),
            problem: String::new(),
            name: String::new(),
            whatsapp: String::new(),
            signals: OFFER_SIGNAL_PACKS[0].0.to_owned(),
            maturity: "any".into(),
            web: "any".into(),
            channel: "any".into(),
            structure: "any".into(),
            radius_km: 10.0,
            message: MessageChoice::Vary,
            custom_message: MESSAGE_STARTER.to_owned(),
            period: AutoUpdatePeriod::Disabled,
            user_location: None,
        }
    }
}

/// Extracts up to 10 ASCII digits from a phone string.
pub(crate) fn phone_digits(raw: &str) -> String {
    raw.chars().filter(char::is_ascii_digit).take(10).collect()
}

/// Formats up to 10 Mexican phone digits as `XXX-XXX-XXXX`.
pub(crate) fn format_mx_phone(raw: &str) -> String {
    let d = phone_digits(raw);
    match d.len() {
        0..=3 => d,
        4..=6 => format!("{}-{}", &d[..3], &d[3..]),
        _ => format!("{}-{}-{}", &d[..3], &d[3..6], &d[6..]),
    }
}

/// Whether the choices made so far allow leaving `step` (step 1 is gated by the token form).
pub(crate) fn step_valid(step: usize, c: &WizardChoices) -> bool {
    match step {
        2 => !c.entities.is_empty(),
        MUNICIPIOS_STEP => municipio_names(c).len() <= MAX_MUNICIPIOS,
        4 => !c.estratos.is_empty(),
        5 => !c.giros.is_empty(),
        6 => {
            let digits = phone_digits(&c.whatsapp);
            !c.name.trim().is_empty()
                && !c.offer_text.trim().is_empty()
                && (digits.is_empty() || digits.len() == 10)
        }
        MESSAGE_STEP if c.message == MessageChoice::Custom => {
            (1..=MAX_MESSAGE).contains(&c.custom_message.trim().chars().count())
        }
        _ => true,
    }
}

/// Municipality names of the selected states, without repeats.
fn municipio_names(c: &WizardChoices) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (code, name) in &c.municipios {
        if c.entities.contains(code) && !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

/// Copies the offer fields into `base`, as used both for message previews and on finish.
fn apply_offer(base: &mut Settings, c: &WizardChoices) {
    let mut giros: Vec<String> = Vec::new();
    for giro in &c.giros {
        if !giros.contains(giro) {
            giros.push(giro.clone());
        }
    }
    base.offer_giros = giros;
    base.offer_text = c.offer_text.trim().to_owned();
    base.owner_credential = c.problem.trim().to_owned();
    base.owner_name = c.name.trim().to_owned();
    base.owner_whatsapp = c.whatsapp.trim().to_owned();
}

/// Applies every choice to `base`, selecting "Mi oferta" in simple mode, and validates it.
pub(crate) fn apply_choices(mut base: Settings, c: &WizardChoices) -> Result<Settings, String> {
    if !(2..=MESSAGE_STEP).all(|step| step_valid(step, c)) {
        return Err("Faltan datos por elegir en los pasos anteriores.".into());
    }
    base.entities = ENTITIES
        .iter()
        .filter(|(code, _)| c.entities.iter().any(|e| e == code))
        .map(|(code, _)| (*code).to_owned())
        .collect();
    base.estratos = SIZES
        .iter()
        .filter(|(code, _, _)| c.estratos.iter().any(|e| e == code))
        .map(|(code, _, _)| (*code).to_owned())
        .collect();
    apply_offer(&mut base, c);
    base.offer_municipios = municipio_names(c);
    base.offer_signals = c.signals.clone();
    base.offer_maturity = c.maturity.clone();
    base.offer_web = c.web.clone();
    base.offer_channel = c.channel.clone();
    base.offer_structure = c.structure.clone();
    base.offer_radius_km = c.radius_km;
    base.auto_update_period = c.period;
    base.set_user_location(c.user_location);
    base.profile = "mi_oferta".into();
    base.advanced_mode = false;
    base.setup_done = true;
    base.validate().map_err(|e| e.to_string())?;
    Ok(base)
}

/// Persists the finished wizard. On failure returns the step to show and the message;
/// settings are written last so a rejected message leaves the setup unfinished.
pub(crate) fn finish_setup(paths: &AppPaths, c: &WizardChoices) -> Result<(), (usize, String)> {
    let base = Settings::load_desktop(paths).unwrap_or_default();
    let settings = apply_choices(base, c).map_err(|e| (STEPS, e))?;
    let message = match &c.message {
        MessageChoice::Vary => Ok(()),
        MessageChoice::Style(key) => set_offer_whatsapp(&paths.home, Some(key), None),
        MessageChoice::Custom => set_offer_whatsapp(&paths.home, None, Some(&c.custom_message)),
    };
    message.map_err(|e| (MESSAGE_STEP, e.to_string()))?;
    settings.save(paths).map_err(|e| (STEPS, e.to_string()))
}

/// "Saltar por ahora": keep defaults and never show the wizard again.
pub(crate) fn skip_settings(mut base: Settings) -> Settings {
    base.setup_done = true;
    base
}

/// Adds `code` to `list`, or removes it when already present.
pub(crate) fn toggle(list: &mut Vec<String>, code: &str) {
    if let Some(pos) = list.iter().position(|c| c == code) {
        list.remove(pos);
    } else {
        list.push(code.to_owned());
    }
}

fn set_all(list: &mut Vec<String>, codes: &[&str], on: bool) {
    for code in codes {
        list.retain(|c| c != code);
        if on {
            list.push((*code).to_owned());
        }
    }
}

/// Selects or removes a state, dropping the municipalities of a removed one.
fn toggle_entity(c: &mut WizardChoices, code: &str) {
    toggle(&mut c.entities, code);
    let entities = &c.entities;
    c.municipios.retain(|(state, _)| entities.contains(state));
}

fn toggle_municipio(c: &mut WizardChoices, code: &str, name: &str) {
    let pair = (code.to_owned(), name.to_owned());
    if let Some(pos) = c.municipios.iter().position(|p| *p == pair) {
        c.municipios.remove(pos);
    } else {
        c.municipios.push(pair);
    }
}

fn state_name(code: &str) -> &str {
    ENTITIES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or(code, |(_, name)| *name)
}

fn style_label(key: &str) -> String {
    format!("Estilo {}", key.strip_prefix("wa_").unwrap_or(key))
}

/// The wizard opens without a DENUE token, or on a first run (no settings.json yet).
/// A user with a token and a settings.json is already set up.
pub(crate) fn needs_wizard(paths: &AppPaths) -> bool {
    let missing_token = paths
        .secrets()
        .map(|s| s.denue.trim().is_empty())
        .unwrap_or(true);
    missing_token || !paths.home.join("settings.json").exists()
}

pub(crate) fn initial_step(paths: &AppPaths) -> usize {
    let has_token = paths.secrets().is_ok_and(|s| !s.denue.trim().is_empty());
    if has_token { 2 } else { 1 }
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn guide_gif_url() -> String {
    format!(
        "data:image/gif;base64,{}",
        base64(include_bytes!("../../../assets/denue-token.gif"))
    )
}

#[component]
fn StepTitle(title: &'static str, help: &'static str) -> Element {
    rsx! {
        header { class: "wz-title",
            h3 { id: "wizard-step-title", "{title}" }
            p { "{help}" }
        }
    }
}

/// Selectable card backed by a native checkbox, or a radio button when `group` is set.
#[component]
fn Card(
    title: String,
    #[props(default)] detail: String,
    checked: bool,
    #[props(default)] group: Option<&'static str>,
    on_select: EventHandler<()>,
) -> Element {
    rsx! {
        label { class: if checked { "wz-card on" } else { "wz-card" },
            input {
                r#type: if group.is_some() { "radio" } else { "checkbox" },
                name: group,
                checked,
                onchange: move |_| on_select.call(()),
            }
            span { class: if group.is_some() { "wz-mark round" } else { "wz-mark" }, aria_hidden: "true" }
            span { class: "wz-card-text",
                strong { "{title}" }
                if !detail.is_empty() {
                    span { "{detail}" }
                }
            }
        }
    }
}

#[component]
fn StatesStep(choices: Signal<WizardChoices>) -> Element {
    let mut choices = choices;
    let mut search = use_signal(String::new);
    let query = fold(search.read().trim());
    let chosen = choices.read().entities.clone();
    rsx! {
        StepTitle {
            title: "¿Dónde vendes?",
            help: "Elige uno o más estados. Descargaremos los negocios de ahí.",
        }
        div { class: "wz-toolbar",
            input {
                class: "wz-input",
                r#type: "search",
                aria_label: "Buscar estado",
                placeholder: "Buscar estado",
                value: "{search}",
                oninput: move |e| search.set(e.value()),
            }
            span { class: "wz-count", "Estados elegidos: {chosen.len()}" }
        }
        div { class: "wz-grid", role: "group", aria_label: "Estados",
            for (code , name) in ENTITIES.iter().filter(|(_, n)| fold(n).contains(&query)) {
                Card {
                    key: "{code}",
                    title: (*name).to_owned(),
                    checked: chosen.iter().any(|c| c == *code),
                    on_select: move |()| choices.with_mut(|c| toggle_entity(c, code)),
                }
            }
        }
    }
}

/// State code with its official municipality names, or why they could not be fetched.
type StateList = (String, Result<Vec<String>, String>);

async fn fetch_municipalities(entities: Vec<String>) -> Vec<StateList> {
    let mut found: HashMap<String, Result<Vec<String>, String>> = HashMap::new();
    match GovernmentClient::new() {
        Ok(client) => {
            let client = Arc::new(client);
            for chunk in entities.chunks(6) {
                let mut tasks = tokio::task::JoinSet::new();
                for code in chunk.iter().cloned() {
                    let client = client.clone();
                    tasks.spawn(async move {
                        let names = client
                            .municipalities(&code, &JobControl::new("municipios"))
                            .await
                            .map_err(|e| e.to_string());
                        (code, names)
                    });
                }
                while let Some(done) = tasks.join_next().await {
                    if let Ok((code, names)) = done {
                        found.insert(code, names);
                    }
                }
            }
        }
        Err(e) => {
            let message = e.to_string();
            found.extend(
                entities
                    .iter()
                    .map(|code| (code.clone(), Err(message.clone()))),
            );
        }
    }
    entities
        .into_iter()
        .map(|code| {
            let names = found
                .remove(&code)
                .unwrap_or_else(|| Err("La consulta se interrumpió".into()));
            (code, names)
        })
        .collect()
}

#[component]
fn MunicipiosStep(choices: Signal<WizardChoices>) -> Element {
    let entities = use_memo(move || choices.read().entities.clone());
    let mut lists = use_resource(move || fetch_municipalities(entities.read().clone()));
    let loading = lists.pending();
    let found = lists.read().clone().unwrap_or_default();
    rsx! {
        MunicipiosView {
            choices,
            lists: found,
            loading,
            on_retry: move |()| lists.restart(),
        }
    }
}

#[component]
fn MunicipiosView(
    choices: Signal<WizardChoices>,
    lists: Vec<StateList>,
    loading: bool,
    on_retry: EventHandler<()>,
) -> Element {
    let mut choices = choices;
    let mut search = use_signal(String::new);
    let query = fold(search.read().trim());
    let chosen = choices.read().municipios.clone();
    let total = municipio_names(&choices.read()).len();
    let failed: Vec<&str> = lists
        .iter()
        .filter(|(_, names)| names.is_err())
        .map(|(code, _)| state_name(code))
        .collect();
    let groups: Vec<(String, Vec<String>)> = lists
        .iter()
        .filter_map(|(code, names)| {
            let names: Vec<String> = names
                .as_ref()
                .ok()?
                .iter()
                .filter(|n| fold(n).contains(&query))
                .cloned()
                .collect();
            (!names.is_empty()).then(|| (code.clone(), names))
        })
        .collect();
    let any_list = lists.iter().any(|(_, names)| names.is_ok());
    rsx! {
        StepTitle {
            title: "¿En qué municipios? (opcional)",
            help: "Los negocios de estos municipios suben de prioridad. Si no eliges ninguno, todos cuentan igual.",
        }
        Card {
            title: "Todos los municipios",
            detail: "Recomendado si vendes en todo el estado.",
            checked: chosen.is_empty(),
            on_select: move |()| choices.with_mut(|c| c.municipios.clear()),
        }
        if loading {
            div { class: "wz-status", role: "status",
                span { class: "wz-spinner", aria_hidden: "true" }
                "Consultando municipios en INEGI… Puedes continuar sin esperar."
            }
        } else {
            if !failed.is_empty() {
                div { class: "wz-notice", role: "alert",
                    p {
                        "No pudimos traer los municipios de {failed.join(\", \")}. Revisa tu conexión y reintenta, o continúa sin elegirlos."
                    }
                    button {
                        class: "wz-button",
                        r#type: "button",
                        onclick: move |_| on_retry.call(()),
                        "Reintentar"
                    }
                }
            }
            if any_list {
                div { class: "wz-toolbar",
                    input {
                        class: "wz-input",
                        r#type: "search",
                        aria_label: "Buscar municipio",
                        placeholder: "Buscar municipio",
                        value: "{search}",
                        oninput: move |e| search.set(e.value()),
                    }
                    span { class: "wz-count", "Municipios elegidos: {total}" }
                }
                if total > MAX_MUNICIPIOS {
                    p { class: "wz-notice", role: "alert",
                        "Puedes elegir hasta {MAX_MUNICIPIOS} municipios. Quita algunos o usa «Todos los municipios»."
                    }
                }
                if groups.is_empty() {
                    p { class: "wz-count", "Ningún municipio coincide con tu búsqueda." }
                }
                for (code , names) in groups {
                    section { key: "{code}", class: "wz-group",
                        h4 { "{state_name(&code)}" }
                        div { class: "wz-grid", role: "group", aria_label: "Municipios de {state_name(&code)}",
                            for name in names {
                                Card {
                                    key: "{name}",
                                    title: name.clone(),
                                    checked: chosen.iter().any(|(s, n)| *s == code && *n == name),
                                    on_select: {
                                        let code = code.clone();
                                        move |()| choices.with_mut(|c| toggle_municipio(c, &code, &name))
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
        details { class: "wz-group",
            summary { class: "wz-label",
                if let Some((lat, lon)) = choices.read().user_location {
                    "Tu ubicación en el mapa (opcional): {lat:.4}, {lon:.4}"
                } else {
                    "Marcar tu ubicación en el mapa (opcional, para ver negocios cerca de ti)"
                }
            }
            if let Some(services) = try_consume_context::<Services>() {
                div { style: "height: 240px; margin-top: 8px;",
                    crate::mapview::LocationPicker {
                        home: services.db.paths.home,
                        lat: choices.read().user_location.map(|p| p.0),
                        lon: choices.read().user_location.map(|p| p.1),
                        center_hint: prospect_core::maps::MEXICO_CITY,
                        on_pick: move |(lat, lon)| choices.with_mut(|c| c.user_location = Some((lat, lon))),
                    }
                }
            }
            if choices.read().user_location.is_some() {
                button {
                    r#type: "button",
                    class: "link-button small",
                    onclick: move |_| choices.with_mut(|c| c.user_location = None),
                    "Quitar ubicación"
                }
            }
        }
    }
}

#[component]
fn SizeStep(choices: Signal<WizardChoices>) -> Element {
    let mut choices = choices;
    let chosen = choices.read().estratos.clone();
    let all_codes: [&str; 7] = ["1", "2", "3", "4", "5", "6", "7"];
    let small_codes: [&str; 3] = ["1", "2", "3"];
    let medium_codes: [&str; 3] = ["4", "5", "6"];
    let large_codes: [&str; 1] = ["7"];
    let all_selected = all_codes.iter().all(|c| chosen.iter().any(|x| x == c));
    let small_selected = small_codes.iter().all(|c| chosen.iter().any(|x| x == c));
    let medium_selected = medium_codes.iter().all(|c| chosen.iter().any(|x| x == c));
    let large_selected = large_codes.iter().all(|c| chosen.iter().any(|x| x == c));
    rsx! {
        StepTitle {
            title: "Tamaño de empresa",
            help: "Usa un atajo o elige los rangos de empleados que buscas.",
        }
        div { class: "wz-preset-bar", role: "group", aria_label: "Atajos de tamaño",
            button {
                r#type: "button",
                class: if all_selected { "wz-pill active" } else { "wz-pill" },
                onclick: move |_| choices.with_mut(|c| set_all(&mut c.estratos, &all_codes, !all_selected)),
                "Todos (0 a 251+)"
            }
            button {
                r#type: "button",
                class: if small_selected { "wz-pill active" } else { "wz-pill" },
                onclick: move |_| choices.with_mut(|c| set_all(&mut c.estratos, &small_codes, !small_selected)),
                "Chicos (0–30)"
            }
            button {
                r#type: "button",
                class: if medium_selected { "wz-pill active" } else { "wz-pill" },
                onclick: move |_| choices.with_mut(|c| set_all(&mut c.estratos, &medium_codes, !medium_selected)),
                "Medianos (31–250)"
            }
            button {
                r#type: "button",
                class: if large_selected { "wz-pill active" } else { "wz-pill" },
                onclick: move |_| choices.with_mut(|c| set_all(&mut c.estratos, &large_codes, !large_selected)),
                "Grandes (251+)"
            }
        }
        p { class: "wz-count",
            if chosen.is_empty() {
                "Obligatorio: elige al menos un rango para continuar."
            } else {
                "Seleccionados: {chosen.len()} de 7 rangos"
            }
        }
        div { class: "wz-grid wz-size-grid", role: "group", aria_label: "Tamaños de negocio",
            for (code , range , kind) in SIZES {
                Card {
                    key: "{code}",
                    title: format!("{range} empleados"),
                    detail: kind,
                    checked: chosen.iter().any(|c| c == code),
                    on_select: move |()| choices.with_mut(|c| toggle(&mut c.estratos, code)),
                }
            }
        }
    }
}

#[component]
fn GirosStep(choices: Signal<WizardChoices>) -> Element {
    let mut choices = choices;
    let mut blocks = use_signal(|| vec![SECTORS[0].id.to_owned()]);
    let chosen = choices.read().giros.clone();
    let all_codes = catalog::all_sector_codes();
    let all_giros = all_codes
        .iter()
        .all(|code| chosen.iter().any(|c| c == code));
    let current_blocks = blocks.read().clone();
    let can_add = current_blocks.len() < SECTORS.len();
    rsx! {
        StepTitle {
            title: "Giros de tu interés",
            help: "Elige uno o varios giros. Puedes agregar más bloques o marcar todos los giros en un clic.",
        }
        div { class: "wz-preset-bar", role: "group", aria_label: "Atajos de giros",
            button {
                r#type: "button",
                class: if all_giros { "wz-pill wz-pill-all active" } else { "wz-pill wz-pill-all" },
                onclick: move |_| {
                    let codes = catalog::all_sector_codes();
                    choices.with_mut(|c| set_all(&mut c.giros, &codes, !all_giros));
                },
                if all_giros { "Quitar todos los giros" } else { "Todos los giros" }
            }
            if !chosen.is_empty() {
                button {
                    r#type: "button",
                    class: "wz-pill",
                    onclick: move |_| choices.with_mut(|c| c.giros.clear()),
                    "Limpiar ({chosen.len()})"
                }
            }
        }
        if chosen.is_empty() {
            p { class: "wz-count", "Obligatorio: elige al menos un giro para continuar." }
        } else {
            div { class: "wz-chips", role: "group", aria_label: "Giros elegidos",
                for code in chosen.iter().cloned() {
                    button {
                        key: "{code}",
                        class: "wz-chip",
                        r#type: "button",
                        aria_label: "Quitar {catalog::name(&code)}",
                        onclick: {
                            let code = code.clone();
                            move |_| choices.with_mut(|c| c.giros.retain(|g| *g != code))
                        },
                        "{catalog::name(&code)} ×"
                    }
                }
            }
        }
        for (idx, block_id) in current_blocks.iter().cloned().enumerate() {
            {
                let current = SECTORS
                    .iter()
                    .find(|s| s.id == block_id)
                    .unwrap_or(&SECTORS[0]);
                let presets = catalog::presets_in(current.id);
                let preset_codes: Vec<&'static str> = presets.iter().map(|p| p.code).collect();
                let whole = current
                    .codes
                    .iter()
                    .all(|code| chosen.iter().any(|c| c == code));
                let show_remove = current_blocks.len() > 1;
                rsx! {
                    div { key: "block-{idx}-{block_id}", class: "wz-giro-block",
                        div { class: "wz-giro-block-head",
                            label { class: "wz-label", r#for: "wizard-giro-{idx}", "Giro {idx + 1}" }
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
                            id: "wizard-giro-{idx}",
                            value: "{current.id}",
                            onchange: move |e| {
                                let next = e.value();
                                blocks.with_mut(|b| {
                                    if let Some(slot) = b.get_mut(idx) {
                                        *slot = next;
                                    }
                                });
                            },
                            for s in SECTORS {
                                option { key: "{s.id}", value: s.id, selected: s.id == current.id, "{s.name}" }
                            }
                        }
                        div { class: "wz-grid wide", role: "group", aria_label: "Subcategorías de {current.name}",
                            Card {
                                title: "Todo este giro",
                                checked: whole,
                                on_select: {
                                    let p_codes = preset_codes.clone();
                                    move |()| {
                                        choices.with_mut(|c| {
                                            for p in &p_codes {
                                                c.giros.retain(|g| g != p);
                                            }
                                            set_all(&mut c.giros, current.codes, !whole);
                                        });
                                    }
                                },
                            }
                            for p in presets {
                                {
                                    let p_code = p.code;
                                    let is_checked = whole || chosen.iter().any(|c| c == p_code);
                                    let p_codes = preset_codes.clone();
                                    rsx! {
                                        Card {
                                            key: "{p_code}",
                                            title: p.name,
                                            checked: is_checked,
                                            on_select: move |()| {
                                                choices.with_mut(|c| {
                                                    if whole {
                                                        set_all(&mut c.giros, current.codes, false);
                                                        for other in &p_codes {
                                                            if *other != p_code && !c.giros.iter().any(|g| g == other) {
                                                                c.giros.push((*other).to_owned());
                                                            }
                                                        }
                                                    } else {
                                                        toggle(&mut c.giros, p_code);
                                                    }
                                                });
                                            },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if can_add {
            button {
                r#type: "button",
                class: "button secondary",
                onclick: move |_| {
                    blocks.with_mut(|b| {
                        let next = SECTORS
                            .iter()
                            .find(|s| !b.iter().any(|id| id == s.id))
                            .unwrap_or(&SECTORS[0]);
                        b.push(next.id.to_owned());
                    });
                },
                "+ Agregar otro giro"
            }
        }
    }
}

#[component]
fn OfferStep(choices: Signal<WizardChoices>) -> Element {
    let mut choices = choices;
    let c = choices.read().clone();
    let offer_empty = c.offer_text.trim().is_empty();
    let name_empty = c.name.trim().is_empty();
    let wa_digits = phone_digits(&c.whatsapp);
    let wa_invalid = !wa_digits.is_empty() && wa_digits.len() != 10;
    rsx! {
        StepTitle {
            title: "Tu propuesta y cliente ideal",
            help: "Con esto redactamos tus mensajes y ordenamos primero los negocios que más te convienen.",
        }
        label { class: "wz-label", r#for: "wizard-offer", "¿Qué ofreces? *" }
        input {
            id: "wizard-offer",
            class: "wz-input",
            aria_required: true,
            maxlength: "300",
            placeholder: "Ej. software de gestión, mantenimiento eléctrico, suministros médicos…",
            value: "{c.offer_text}",
            oninput: move |e| choices.with_mut(|c| c.offer_text = e.value()),
        }
        if offer_empty {
            p { class: "wz-field-hint", "Campo obligatorio: describe brevemente tu producto o servicio." }
        }
        label { class: "wz-label", r#for: "wizard-problem", "Problema que ayudas a resolver (opcional)" }
        input {
            id: "wizard-problem",
            class: "wz-input",
            maxlength: "300",
            placeholder: "Ej. ahorrar tiempo operativo, reducir fallas o conseguir más clientes",
            value: "{c.problem}",
            oninput: move |e| choices.with_mut(|c| c.problem = e.value()),
        }
        div { class: "wz-row",
            div {
                label { class: "wz-label", r#for: "wizard-name", "Tu nombre *" }
                input {
                    id: "wizard-name",
                    class: "wz-input",
                    aria_required: true,
                    maxlength: "200",
                    placeholder: "Ej. Carlos Pérez",
                    value: "{c.name}",
                    oninput: move |e| choices.with_mut(|c| c.name = e.value()),
                }
                if name_empty {
                    p { class: "wz-field-hint", "Obligatorio para firmar tus mensajes." }
                }
            }
            div {
                label { class: "wz-label", r#for: "wizard-whatsapp", "Tu WhatsApp (10 dígitos, opcional)" }
                input {
                    id: "wizard-whatsapp",
                    class: "wz-input",
                    r#type: "tel",
                    inputmode: "numeric",
                    maxlength: "12",
                    placeholder: "551-234-5678",
                    value: "{c.whatsapp}",
                    oninput: move |e| {
                        let formatted = format_mx_phone(&e.value());
                        choices.with_mut(|c| c.whatsapp = formatted);
                    },
                }
                if wa_invalid {
                    p { class: "wz-field-error", role: "alert", "Completa los 10 dígitos (formato XXX-XXX-XXXX)." }
                }
            }
        }
        p { class: "wz-label", "¿Cómo es tu cliente ideal?" }
        div { class: "wz-row",
            div {
                label { class: "wz-label", r#for: "wizard-maturity", "¿Qué antigüedad prefieres?" }
                select {
                    id: "wizard-maturity",
                    value: "{c.maturity}",
                    onchange: move |e| choices.with_mut(|c| c.maturity = e.value()),
                    for (id, label) in OFFER_MATURITY_OPTIONS {
                        option { key: "{id}", value: *id, selected: c.maturity == *id, "{label}" }
                    }
                }
            }
            div {
                label { class: "wz-label", r#for: "wizard-web", "¿Tiene página web?" }
                select {
                    id: "wizard-web",
                    value: "{c.web}",
                    onchange: move |e| choices.with_mut(|c| c.web = e.value()),
                    for (id, label) in OFFER_WEB_OPTIONS {
                        option { key: "{id}", value: *id, selected: c.web == *id, "{label}" }
                    }
                }
            }
        }
        div { class: "wz-row",
            div {
                label { class: "wz-label", r#for: "wizard-channel", "¿Cómo prefieres contactarlos?" }
                select {
                    id: "wizard-channel",
                    value: "{c.channel}",
                    onchange: move |e| choices.with_mut(|c| c.channel = e.value()),
                    for (id, label) in OFFER_CHANNEL_OPTIONS {
                        option { key: "{id}", value: *id, selected: c.channel == *id, "{label}" }
                    }
                }
            }
            div {
                label { class: "wz-label", r#for: "wizard-structure", "¿Qué tipo de empresa buscas?" }
                select {
                    id: "wizard-structure",
                    value: "{c.structure}",
                    onchange: move |e| choices.with_mut(|c| c.structure = e.value()),
                    for (id, label) in OFFER_STRUCTURE_OPTIONS {
                        option { key: "{id}", value: *id, selected: c.structure == *id, "{label}" }
                    }
                }
            }
        }
        label { class: "wz-label", r#for: "wizard-radius", "¿Qué tan cerca de ti?" }
        select {
            id: "wizard-radius",
            value: "{c.radius_km as i64}",
            onchange: move |e| {
                if let Ok(v) = e.value().parse::<f64>() {
                    choices.with_mut(|c| c.radius_km = v);
                }
            },
            option { key: "0", value: "0", selected: (c.radius_km as i64) == 0, "Cualquier distancia" }
            for km in [5, 10, 25, 50, 100] {
                option { key: "{km}", value: "{km}", selected: (c.radius_km as i64) == km, "Hasta {km} km" }
            }
        }
        p { class: "wz-label", id: "wizard-signals-label", "¿Qué quieres priorizar?" }
        p { class: "wz-field-hint", "Si no estás seguro, deja «General — cualquier giro»." }
        div { class: "wz-grid wide", role: "radiogroup", aria_labelledby: "wizard-signals-label",
            for (id , text) in OFFER_SIGNAL_PACKS {
                Card {
                    key: "{id}",
                    title: text.split_once(" (").map_or(*text, |(title, _)| title),
                    detail: text.split_once(" (").map_or("", |(_, rest)| rest.trim_end_matches(')')),
                    checked: c.signals == *id,
                    group: "wizard-signals",
                    on_select: move |()| choices.with_mut(|c| c.signals = (*id).to_owned()),
                }
            }
        }
    }
}

#[component]
fn MessageStep(choices: Signal<WizardChoices>) -> Element {
    let mut choices = choices;
    let paths = consume_context::<Services>().db.paths.clone();
    let previews = use_hook(move || {
        let mut settings = Settings::load_desktop(&paths).unwrap_or_default();
        apply_offer(&mut settings, &choices.peek());
        offer_message_previews(&settings, &paths.home).map_err(|e| e.to_string())
    });
    let c = choices.read().clone();
    let length = c.custom_message.chars().count();
    rsx! {
        StepTitle {
            title: "Tu mensaje de WhatsApp",
            help: "Opcional. Así se verá con un negocio de ejemplo. Nada se envía solo: tú contactas.",
        }
        div { class: "wz-stack", role: "radiogroup", aria_label: "Estilo de mensaje",
            Card {
                title: "Variar entre todos (recomendado)",
                detail: "Alternamos los estilos para que tus mensajes no se repitan.",
                checked: c.message == MessageChoice::Vary,
                group: "wizard-message",
                on_select: move |()| choices.with_mut(|c| c.message = MessageChoice::Vary),
            }
            match previews {
                Ok(list) => rsx! {
                    for (key , text) in list {
                        Card {
                            key: "{key}",
                            title: style_label(&key),
                            detail: text,
                            checked: c.message == MessageChoice::Style(key.clone()),
                            group: "wizard-message",
                            on_select: move |()| choices.with_mut(|c| c.message = MessageChoice::Style(key.clone())),
                        }
                    }
                },
                Err(e) => rsx! {
                    p { class: "wz-notice", role: "alert",
                        "No pudimos mostrar los ejemplos ({e}). Puedes escribir el tuyo u omitir este paso."
                    }
                },
            }
            Card {
                title: "Escribir el mío",
                detail: "Un solo texto para todos los negocios.",
                checked: c.message == MessageChoice::Custom,
                group: "wizard-message",
                on_select: move |()| choices.with_mut(|c| c.message = MessageChoice::Custom),
            }
        }
        if c.message == MessageChoice::Custom {
            label { class: "wz-label", r#for: "wizard-message-text", "Tu mensaje" }
            textarea {
                id: "wizard-message-text",
                class: "wz-input",
                rows: "5",
                maxlength: "{MAX_MESSAGE}",
                value: "{c.custom_message}",
                oninput: move |e| choices.with_mut(|c| c.custom_message = e.value()),
            }
            div { class: "wz-chips", role: "group", aria_label: "Insertar dato",
                for (token , label) in PLACEHOLDERS {
                    button {
                        key: "{token}",
                        class: "wz-chip",
                        r#type: "button",
                        title: label,
                        aria_label: "Insertar {label}",
                        onclick: move |_| choices.with_mut(|c| insert_placeholder(&mut c.custom_message, token)),
                        "{token}"
                    }
                }
                span { class: "wz-count", "{length} / {MAX_MESSAGE}" }
            }
        }
    }
}

/// Appends `token` to the message, unless it would exceed the length limit.
fn insert_placeholder(text: &mut String, token: &str) {
    let space = if text.is_empty() || text.ends_with(char::is_whitespace) {
        ""
    } else {
        " "
    };
    if text.chars().count() + space.len() + token.chars().count() <= MAX_MESSAGE {
        text.push_str(space);
        text.push_str(token);
    }
}

fn municipios_summary(c: &WizardChoices) -> String {
    const SHOWN: usize = 8;
    let names = municipio_names(c);
    match names.len() {
        0 => "Todos".into(),
        n if n > SHOWN => format!("{} y {} más", names[..SHOWN].join(", "), n - SHOWN),
        _ => names.join(", "),
    }
}

fn message_summary(c: &WizardChoices) -> String {
    match &c.message {
        MessageChoice::Vary => "Variar entre todos los estilos".into(),
        MessageChoice::Style(key) => style_label(key),
        MessageChoice::Custom => format!("Propio: «{}»", c.custom_message.trim()),
    }
}

#[component]
fn DoneStep(choices: Signal<WizardChoices>) -> Element {
    let mut choices = choices;
    let c = choices.read().clone();
    let services = try_consume_context::<Services>();
    let mut retry = use_signal(|| 0u32);
    let entities_q = c.entities.clone();
    let giros_q = c.giros.clone();
    let estratos_q = c.estratos.clone();
    let quantify = use_resource(move || {
        let _ = retry();
        let services = services.clone();
        let entities = entities_q.clone();
        let giros = giros_q.clone();
        let estratos = estratos_q.clone();
        async move {
            let services = services?;
            let token = services
                .db
                .paths
                .secrets()
                .ok()
                .map(|s| s.denue)
                .unwrap_or_default();
            if token.trim().is_empty() {
                return Some(Err(
                    "Falta tu token DENUE para consultar el total.".to_owned()
                ));
            }
            let client = match GovernmentClient::new() {
                Ok(c) => c,
                Err(e) => return Some(Err(e.to_string())),
            };
            let control = JobControl::new("Cuantificar");
            Some(
                client
                    .quantify_selection(&token, &entities, &giros, &estratos, &control)
                    .await
                    .map_err(|e| e.to_string()),
            )
        }
    });
    let states: Vec<&str> = ENTITIES
        .iter()
        .filter(|(code, _)| c.entities.iter().any(|e| e == code))
        .map(|(_, name)| *name)
        .collect();
    let sizes: Vec<&str> = SIZES
        .iter()
        .filter(|(code, _, _)| c.estratos.iter().any(|e| e == code))
        .map(|(_, range, _)| *range)
        .collect();
    let giros: Vec<String> = c.giros.iter().map(|code| catalog::name(code)).collect();
    let offer = match c.offer_text.trim() {
        "" => "Sin especificar",
        text => text,
    };
    let rows = [
        ("Estados", states.join(", ")),
        ("Municipios", municipios_summary(&c)),
        ("Tamaños", format!("{} personas", sizes.join(", "))),
        ("Giros", giros.join(", ")),
        ("Vendes", offer.to_owned()),
        ("Tu nombre", c.name.trim().to_owned()),
        ("Mensaje", message_summary(&c)),
    ];
    rsx! {
        StepTitle {
            title: "Listo",
            help: "Revisa tu configuración. Podrás cambiarla cuando quieras en Ajustes.",
        }
        dl { class: "wz-summary",
            for (term , value) in rows {
                div { key: "{term}",
                    dt { "{term}" }
                    dd { "{value}" }
                }
            }
        }
        match quantify.read().as_ref() {
            None => rsx! {
                p { class: "wz-hint", role: "status", "Consultando cuántos establecimientos hay en INEGI…" }
            },
            Some(None) => rsx! {},
            Some(Some(Ok(total))) => rsx! {
                p { class: "wz-hint", role: "status",
                    "Hay {ui::number(*total as usize)} establecimientos en INEGI para tu selección (luego se descargan según tu límite por lote)."
                }
            },
            Some(Some(Err(err))) => rsx! {
                p { class: "wz-error", role: "alert",
                    "No se pudo consultar el total en INEGI: {err} "
                    button {
                        r#type: "button",
                        class: "link-button small",
                        onclick: move |_| retry += 1,
                        "Reintentar"
                    }
                }
            },
        }
        p { class: "wz-label", id: "wizard-period-label", "¿Actualizar tu lista automáticamente?" }
        div { class: "wz-grid", role: "radiogroup", aria_labelledby: "wizard-period-label",
            for (period , text) in PERIODS {
                Card {
                    key: "{text}",
                    title: text,
                    checked: c.period == period,
                    group: "wizard-period",
                    on_select: move |()| choices.with_mut(|c| c.period = period),
                }
            }
        }
    }
}

#[component]
pub(crate) fn SetupWizard() -> Element {
    let services = consume_context::<Services>();
    let mut onboarding = consume_context::<OnboardingControl>();
    let paths = services.db.paths.clone();
    let desktop = services.layout != Layout::Ios;
    let mut step = use_signal({
        let paths = paths.clone();
        move || initial_step(&paths)
    });
    let mut choices = use_signal(WizardChoices::default);
    let form = use_token_form();
    let mut from_backup = use_signal(|| false);
    let mut restoring = use_signal(|| false);
    let mut error = use_signal(String::new);
    let gif = use_hook(guide_gif_url);
    let restore_db = services.db.clone();
    let configured = paths.secrets().unwrap_or_default();
    let has_token = !configured.denue.trim().is_empty() || !form.denue.read().trim().is_empty();
    let on_saved = use_callback(move |()| {
        onboarding.revision += 1;
        step.set(2);
    });

    let current = *step.read();
    let restore_mode = *from_backup.read() && current == 1;
    let checking = *form.checking.read();
    let valid = if current == 1 {
        has_token && !checking
    } else {
        step_valid(current, &choices.read())
    };

    let finish_paths = paths.clone();
    let next_paths = paths.clone();
    let skip_paths = paths.clone();
    let on_next = move |_| {
        error.set(String::new());
        if current == 1 {
            if form.denue.peek().trim().is_empty() {
                step.set(2);
            } else {
                form.submit(next_paths.clone(), true, false, on_saved);
            }
        } else if current < STEPS {
            step.set(current + 1);
        } else {
            let result = finish_setup(&finish_paths, &choices.peek());
            match result {
                Ok(()) => {
                    onboarding.revision += 1;
                    onboarding.first_run_pending_sync.set(true);
                    onboarding.open.set(false);
                }
                Err((back_to, message)) => {
                    step.set(back_to);
                    error.set(message);
                }
            }
        }
    };
    let name = STEP_NAMES[current - 1];

    rsx! {
        style { {include_str!("onboarding.css")} }
        style { {include_str!("wizard.css")} }
        div { class: "onboarding-backdrop wz-backdrop", "data-theme": services.settings.theme,
            div {
                class: if desktop { "onboarding-dialog wizard" } else { "onboarding-dialog wizard ios" },
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "wizard-step-title",
                div { class: "wz-head",
                    div { class: "wz-brand",
                        img {
                            class: "onboarding-icon",
                            src: ui::brand_icon_url(),
                            width: "32",
                            height: "32",
                            alt: "",
                            aria_hidden: "true",
                        }
                        strong { "Configura tu espacio de trabajo" }
                        span { class: "wz-step", "Paso {current} de {STEPS}" }
                    }
                    div {
                        class: "wz-progress",
                        role: "progressbar",
                        aria_valuemin: "1",
                        aria_valuemax: "{STEPS}",
                        aria_valuenow: "{current}",
                        aria_valuetext: "{name}",
                        aria_label: "Progreso de la configuración",
                        for (index , label) in STEP_NAMES.iter().enumerate() {
                            span {
                                key: "{label}",
                                class: if index + 1 == current { "current" } else if index + 1 < current { "done" } else { "" },
                                "{label}"
                            }
                        }
                    }
                }
                for shown in [current] {
                    div { key: "{shown}", class: "wz-body",
                        match shown {
                            1 => rsx! {
                                StepTitle {
                                    title: "Conecta tu token DENUE",
                                    help: "Es tu llave gratuita del INEGI para descargar negocios. Todo es 100% local, sin servidores ni telemetría.",
                                }
                                if desktop {
                                    div { class: "onboarding-modes", role: "group", aria_label: "Cómo quieres empezar",
                                        button {
                                            class: if restore_mode { "onboarding-mode" } else { "onboarding-mode active" },
                                            r#type: "button",
                                            aria_pressed: !restore_mode,
                                            onclick: move |_| { from_backup.set(false); error.set(String::new()); },
                                            strong { "Empezar de cero" }
                                            span { "Pega tu token y descarga tu base." }
                                        }
                                        button {
                                            class: if restore_mode { "onboarding-mode active" } else { "onboarding-mode" },
                                            r#type: "button",
                                            aria_pressed: restore_mode,
                                            onclick: move |_| { from_backup.set(true); error.set(String::new()); },
                                            strong { "Cargar respaldo" }
                                            span { "Recupera base, plantillas y tokens desde un .zip." }
                                        }
                                    }
                                }
                                if restore_mode {
                                    p { class: "onboarding-copy",
                                        "Elige el archivo .zip que creaste con «Crear respaldo». Se cargan tus empresas, notas, plantillas, ajustes y tokens."
                                    }
                                    button {
                                        class: "wz-button primary",
                                        r#type: "button",
                                        disabled: *restoring.read(),
                                        onclick: {
                                            let db = restore_db.clone();
                                            move |_| {
                                                let db = db.clone();
                                                restoring.set(true);
                                                error.set(String::new());
                                                spawn(async move {
                                                    if let Some(file) = pick_backup_file().await {
                                                        match db.restore_archive(file).await {
                                                            Ok(restored) => {
                                                                onboarding.restored.set(Some(restored));
                                                                onboarding.revision += 1;
                                                                onboarding.open.set(false);
                                                            }
                                                            Err(e) => error.set(e.to_string()),
                                                        }
                                                    }
                                                    restoring.set(false);
                                                });
                                            }
                                        },
                                        if *restoring.read() { "Cargando respaldo…" } else { "Elegir archivo de respaldo" }
                                    }
                                } else {
                                    div { class: "onboarding-field required wz-token",
                                        div { class: "onboarding-field-title",
                                            DirectoryFieldIcon {}
                                            label { r#for: "onboarding-denue", "Token DENUE (INEGI)" }
                                        }
                                        TokenSourceHint {
                                            guide: DENUE_GUIDE,
                                            hint_class: "onboarding-hint",
                                            link_class: "onboarding-link",
                                            url_class: "onboarding-url",
                                            on_error: move |msg| error.set(msg),
                                        }
                                        img {
                                            class: "wz-guide",
                                            src: "{gif}",
                                            width: "640",
                                            height: "272",
                                            alt: "Animación que muestra cómo pedir el token en el portal de INEGI",
                                        }
                                        TokenInput {
                                            id: "onboarding-denue",
                                            value: form.denue,
                                            error: form.denue_error,
                                            required: true,
                                            placeholder: if configured.denue.is_empty() { "Pega tu token DENUE" } else { "Ya configurado · pega otro para reemplazarlo" },
                                        }
                                    }
                                }
                            },
                            2 => rsx! { StatesStep { choices } },
                            MUNICIPIOS_STEP => rsx! { MunicipiosStep { choices } },
                            4 => rsx! { SizeStep { choices } },
                            5 => rsx! { GirosStep { choices } },
                            6 => rsx! { OfferStep { choices } },
                            MESSAGE_STEP => rsx! { MessageStep { choices } },
                            _ => rsx! { DoneStep { choices } },
                        }
                    }
                }
                div { class: "wz-footer",
                    if !error.read().is_empty() {
                        p { class: "onboarding-error", role: "alert", "{error}" }
                    }
                    div { class: "wz-actions",
                        if current == 1 {
                            button {
                                class: "wz-link",
                                r#type: "button",
                                onclick: move |_| onboarding.open.set(false),
                                "Configurar después"
                            }
                        } else {
                            button {
                                class: "wz-link",
                                r#type: "button",
                                onclick: move |_| {
                                    let base = Settings::load_desktop(&skip_paths).unwrap_or_default();
                                    match skip_settings(base).save(&skip_paths) {
                                        Ok(()) => {
                                            onboarding.revision += 1;
                                            onboarding.open.set(false);
                                        }
                                        Err(e) => error.set(e.to_string()),
                                    }
                                },
                                "Saltar por ahora"
                            }
                        }
                        if current > 1 {
                            button {
                                class: "wz-button",
                                r#type: "button",
                                onclick: move |_| { error.set(String::new()); step.set(current - 1); },
                                "Atrás"
                            }
                        }
                        if current == 1 && *form.unverified.read() {
                            button {
                                class: "wz-button",
                                r#type: "button",
                                onclick: {
                                    let paths = paths.clone();
                                    move |_| form.submit(paths.clone(), true, true, on_saved)
                                },
                                "Guardar sin verificar"
                            }
                        }
                        if current == MESSAGE_STEP {
                            button {
                                class: "wz-button",
                                r#type: "button",
                                onclick: move |_| {
                                    choices.with_mut(|c| c.message = MessageChoice::Vary);
                                    error.set(String::new());
                                    step.set(current + 1);
                                },
                                "Omitir este paso"
                            }
                        }
                        if !restore_mode {
                            button {
                                class: "wz-button primary",
                                r#type: "button",
                                disabled: !valid,
                                onclick: on_next,
                                if current == STEPS {
                                    "Descargar mis negocios"
                                } else if checking {
                                    "Verificando…"
                                } else {
                                    "Siguiente"
                                }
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

    fn full() -> WizardChoices {
        WizardChoices {
            entities: vec!["14".into(), "09".into()],
            municipios: vec![
                ("14".into(), "Zapopan".into()),
                ("09".into(), "Benito Juárez".into()),
                ("23".into(), "Tulum".into()),
            ],
            estratos: vec!["3".into(), "1".into()],
            giros: vec!["46".into(), "46".into(), "5416".into()],
            offer_text: "  páginas web  ".into(),
            problem: " sin presencia ".into(),
            name: " Ana ".into(),
            whatsapp: "5512345678".into(),
            signals: "ventas".into(),
            maturity: "any".into(),
            web: "any".into(),
            channel: "any".into(),
            structure: "any".into(),
            radius_km: 10.0,
            message: MessageChoice::Vary,
            custom_message: MESSAGE_STARTER.into(),
            period: AutoUpdatePeriod::Weekly,
            user_location: None,
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Screen {
        Municipios,
        Message,
        Done,
    }

    #[component]
    fn Harness(screen: Screen, initial: WizardChoices, lists: Vec<StateList>) -> Element {
        let choices = use_signal(move || initial.clone());
        match screen {
            Screen::Municipios => rsx! {
                MunicipiosView { choices, lists, loading: false, on_retry: move |()| {} }
            },
            Screen::Message => rsx! { MessageStep { choices } },
            Screen::Done => rsx! { DoneStep { choices } },
        }
    }

    fn render(screen: Screen, initial: WizardChoices, lists: Vec<StateList>) -> String {
        let temp = tempfile::tempdir().unwrap();
        let db = prospect_core::Db::open(AppPaths::at(temp.path()).unwrap()).unwrap();
        let mut dom = VirtualDom::new_with_props(
            Harness,
            HarnessProps {
                screen,
                initial,
                lists,
            },
        )
        .with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn municipality_step_groups_by_state_and_offers_retry() {
        let lists = vec![
            ("14".into(), Ok(vec!["Zapopan".into(), "Tonalá".into()])),
            ("09".into(), Err("sin red".into())),
        ];
        let html = render(Screen::Municipios, full(), lists);
        for text in [
            "¿En qué municipios? (opcional)",
            "Todos los municipios",
            "Jalisco",
            "Tonalá",
            "Municipios elegidos: 2",
            "No pudimos traer los municipios de Ciudad de México",
            "Reintentar",
        ] {
            assert!(html.contains(text), "missing {text}");
        }
        assert!(!html.contains("sin red"));
    }

    #[test]
    fn message_step_shows_previews_and_custom_editor() {
        let html = render(Screen::Message, full(), Vec::new());
        assert!(html.contains("Variar entre todos (recomendado)"));
        assert!(html.contains("Estilo A"));
        assert!(html.contains("Negocio Ejemplo"));
        assert!(html.contains("Escribir el mío"));
        assert!(!html.contains("wizard-message-text"));
        let custom = WizardChoices {
            message: MessageChoice::Custom,
            ..full()
        };
        let html = render(Screen::Message, custom, Vec::new());
        assert!(html.contains("wizard-message-text"));
        for (token, _) in PLACEHOLDERS {
            assert!(html.contains(token), "missing {token}");
        }
    }

    #[test]
    fn summary_includes_municipalities_and_message() {
        let c = WizardChoices {
            message: MessageChoice::Style("wa_B".into()),
            ..full()
        };
        let html = render(Screen::Done, c, Vec::new());
        assert!(html.contains("Zapopan, Benito Juárez"));
        assert!(!html.contains("Tulum"));
        assert!(html.contains("Estilo B"));
    }

    #[test]
    fn deselecting_a_state_drops_its_municipalities() {
        let mut c = full();
        toggle_entity(&mut c, "14");
        assert!(c.municipios.iter().all(|(state, _)| state != "14"));
        toggle_municipio(&mut c, "09", "Benito Juárez");
        assert!(municipio_names(&c).is_empty());
    }

    #[test]
    fn placeholders_are_inserted_within_the_limit() {
        let mut text = "Hola".to_owned();
        insert_placeholder(&mut text, "{nombre}");
        assert_eq!(text, "Hola {nombre}");
        let mut long = "a".repeat(MAX_MESSAGE - 3);
        insert_placeholder(&mut long, "{owner}");
        assert_eq!(long.len(), MAX_MESSAGE - 3);
    }

    #[test]
    fn finishing_persists_settings_and_the_chosen_message() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        let c = WizardChoices {
            message: MessageChoice::Custom,
            custom_message: "Hola {nombre}, soy {owner}.".into(),
            ..full()
        };
        finish_setup(&paths, &c).unwrap();
        let saved = Settings::load(&paths).unwrap();
        assert!(saved.setup_done);
        assert_eq!(saved.offer_municipios, ["Zapopan", "Benito Juárez"]);
        let previews = offer_message_previews(&saved, &paths.home).unwrap();
        assert!(previews.iter().all(|(_, text)| text.contains("soy Ana")));
    }

    #[test]
    fn recommended_message_leaves_templates_untouched_and_bad_style_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        let bad = WizardChoices {
            message: MessageChoice::Style("wa_zz".into()),
            ..full()
        };
        let (step, message) = finish_setup(&paths, &bad).unwrap_err();
        assert_eq!(step, MESSAGE_STEP);
        assert!(!message.is_empty());
        assert!(!paths.home.join("settings.json").exists());
        let before = std::fs::read(paths.home.join("templates.toml")).ok();
        finish_setup(&paths, &full()).unwrap();
        assert_eq!(
            std::fs::read(paths.home.join("templates.toml")).ok(),
            before
        );
    }

    #[test]
    fn apply_choices_fills_settings_in_simple_mode() {
        let base = Settings {
            advanced_mode: true,
            profile: "automatizacion".into(),
            ..Settings::default()
        };
        let s = apply_choices(base, &full()).unwrap();
        assert_eq!(s.entities, ["09", "14"]);
        assert_eq!(s.estratos, ["1", "3"]);
        assert_eq!(s.offer_giros, ["46", "5416"]);
        assert_eq!(s.offer_municipios, ["Zapopan", "Benito Juárez"]);
        assert_eq!(s.offer_text, "páginas web");
        assert_eq!(s.owner_credential, "sin presencia");
        assert_eq!(s.owner_name, "Ana");
        assert_eq!(s.owner_whatsapp, "5512345678");
        assert_eq!(s.offer_signals, "ventas");
        assert_eq!(s.auto_update_period, AutoUpdatePeriod::Weekly);
        assert_eq!(s.profile, "mi_oferta");
        assert!(!s.advanced_mode);
        assert!(s.setup_done);
    }

    #[test]
    fn apply_choices_rejects_incomplete_or_invalid_input() {
        for edit in [
            (|c: &mut WizardChoices| c.entities.clear()) as fn(&mut WizardChoices),
            |c| c.estratos.clear(),
            |c| c.giros.clear(),
            |c| c.name = "   ".into(),
            |c| c.signals = "otro".into(),
            |c| {
                c.message = MessageChoice::Custom;
                c.custom_message = "  ".into();
            },
            |c| {
                c.message = MessageChoice::Custom;
                c.custom_message = "a".repeat(MAX_MESSAGE + 1);
            },
        ] {
            let mut c = full();
            edit(&mut c);
            assert!(apply_choices(Settings::default(), &c).is_err());
        }
    }

    #[test]
    fn step_validity_follows_required_fields() {
        let empty = WizardChoices::default();
        for step in [2, 4, 5, 6] {
            assert!(!step_valid(step, &empty), "step {step}");
        }
        for step in 2..=STEPS {
            assert!(step_valid(step, &full()), "step {step}");
        }
        for step in [MUNICIPIOS_STEP, MESSAGE_STEP, STEPS] {
            assert!(step_valid(step, &empty), "optional step {step}");
        }
        let crowded = WizardChoices {
            municipios: (0..=MAX_MUNICIPIOS)
                .map(|n| ("09".into(), n.to_string()))
                .collect(),
            ..full()
        };
        assert!(!step_valid(MUNICIPIOS_STEP, &crowded));
    }

    #[test]
    fn toggle_and_set_all_edit_lists() {
        let mut list = vec!["46".to_owned()];
        toggle(&mut list, "72");
        toggle(&mut list, "46");
        assert_eq!(list, ["72"]);
        set_all(&mut list, &["31", "32"], true);
        assert_eq!(list, ["72", "31", "32"]);
        set_all(&mut list, &["31", "32"], false);
        assert_eq!(list, ["72"]);
    }

    #[test]
    fn skip_only_marks_setup_done() {
        let s = skip_settings(Settings::default());
        assert!(s.setup_done);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn base64_matches_known_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
    }

    #[test]
    fn formats_mexican_phone_to_ten_digits_and_validates_offer_step() {
        assert_eq!(format_mx_phone("5512345678"), "551-234-5678");
        assert_eq!(format_mx_phone("(55) 1234-567899"), "551-234-5678");
        assert_eq!(format_mx_phone("5512"), "551-2");
        let mut c = full();
        c.offer_text = "   ".into();
        assert!(!step_valid(6, &c));
        c.offer_text = "software".into();
        c.whatsapp = "551-23".into();
        assert!(!step_valid(6, &c));
        c.whatsapp = "551-234-5678".into();
        assert!(step_valid(6, &c));
    }
}
