//! Filter row under the search box: custom dropdowns and toggles that write straight into the query.
use super::*;
use crate::view_cache::use_cached_read;
use prospect_core::config::{ENTITIES, STATES};

const ICON_PIN: &str = r#"<svg viewBox="0 0 16 16"><path d="M8 14.5s4.5-4.2 4.5-7.7a4.5 4.5 0 0 0-9 0c0 3.5 4.5 7.7 4.5 7.7Z"/><circle cx="8" cy="6.8" r="1.6"/></svg>"#;
const ICON_TAG: &str = r#"<svg viewBox="0 0 16 16"><path d="M2 2h6l6 6-6 6-6-6Z"/><circle cx="5.2" cy="5.2" r=".8"/></svg>"#;
const ICON_FLAG: &str =
    r#"<svg viewBox="0 0 16 16"><path d="M3.5 14V2.5M3.5 3h8l-1.6 2.5L11.5 8h-8"/></svg>"#;
const ICON_MAP: &str = r#"<svg viewBox="0 0 16 16"><path d="m2 4 4-1.5L10 4l4-1.5v9.5L10 13.5 6 12l-4 1.5Z"/><path d="M6 2.5V12M10 4v9.5"/></svg>"#;
const ICON_GAUGE: &str = r#"<svg viewBox="0 0 16 16"><path d="M2.5 11.5a5.5 5.5 0 1 1 11 0"/><path d="m8 11 2.5-3.5"/></svg>"#;
const ICON_PHONE: &str = r#"<svg viewBox="0 0 16 16"><path d="M4 2h2.2l1 3-1.4 1a7 7 0 0 0 3.2 3.2l1-1.4 3 1V12A1.5 1.5 0 0 1 12.5 13.5 9.5 9.5 0 0 1 2.5 3.5 1.5 1.5 0 0 1 4 2Z"/></svg>"#;
const ICON_GLOBE: &str = r#"<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2 2 2 10 0 12M8 2c-2 2-2 10 0 12"/></svg>"#;
const ICON_CLEAR: &str = r#"<svg viewBox="0 0 16 16"><path d="M2 3h10L8 8v4.500l-2-1V8Z"/><path d="m10.500 10.500 3.500 3.500M14 10.500 10.500 14"/></svg>"#;
const ICON_CHEVRON: &str = r#"<svg viewBox="0 0 16 16"><path d="m4 6 4 4 4-4"/></svg>"#;

const WEB_OPTIONS: [(&str, &str); 4] = [
    ("sin_sitio", "Sin sitio"),
    ("con_sitio", "Con sitio"),
    ("no_abre", "Sitio caído"),
    ("mejorable", "Con problemas"),
];

fn icon(svg: &'static str) -> Element {
    rsx! {span{class:"fi",aria_hidden:"true",dangerous_inner_html:svg}}
}

#[component]
fn Dropdown(
    svg: &'static str,
    label: &'static str,
    value: String,
    options: Vec<(String, String)>,
    onpick: EventHandler<String>,
    #[props(default)] searchable: bool,
) -> Element {
    let picked = value
        .split('|')
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut open = use_signal(|| false);
    let mut filter = use_signal(String::new);
    let active = !value.is_empty();
    let shown = match picked.as_slice() {
        [one] => options
            .iter()
            .find(|(v, _)| v == one)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| one.clone()),
        many => format!("{} seleccionados", many.len()),
    };
    let needle = filter.read().to_lowercase();
    let visible = options
        .iter()
        .filter(|(_, l)| needle.is_empty() || l.to_lowercase().contains(&needle))
        .cloned()
        .collect::<Vec<_>>();
    rsx! {
        div { class: "dd",
            button {
                class: if active { "chip active" } else { "chip" },
                aria_haspopup: "listbox",
                aria_expanded: *open.read(),
                onclick: move |_| { filter.set(String::new()); let now = !*open.read(); open.set(now); },
                {icon(svg)}
                span { class: "chip-label", "{label}" }
                if active { span { class: "chip-value", "{shown}" } }
                span { class: "fi chev", aria_hidden: "true", dangerous_inner_html: ICON_CHEVRON }
            }
            if *open.read() {
                div { class: "dd-backdrop", onclick: move |_| open.set(false) }
                div { class: "dd-menu", role: "listbox",
                    if searchable {
                        input { class: "dd-search", r#type: "search", placeholder: "Buscar", value: "{filter}", oninput: move |e| filter.set(e.value()), autofocus: true }
                    }
                    div { class: "dd-list",
                        button { class: if !active { "dd-opt selected" } else { "dd-opt" }, onclick: move |_| { onpick.call(String::new()); open.set(false); }, "Todos" }
                        for (v, l) in visible {
                            { let pick = v.clone(); let selected = picked.contains(&v); let current = picked.clone(); rsx! {
                                button { class: if selected { "dd-opt selected" } else { "dd-opt" }, role: "option", aria_selected: selected,
                                    onclick: move |_| {
                                        let mut next = current.clone();
                                        if let Some(at) = next.iter().position(|x| *x == pick) { next.remove(at); } else { next.push(pick.clone()); }
                                        onpick.call(next.join("|"));
                                    },
                                    span { class: "dd-check", aria_hidden: "true", if selected { "✓" } }
                                    "{l}"
                                }
                            } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn FilterBar(
    mut query: Signal<Query>,
    giros: Vec<String>,
    municipios: Vec<String>,
) -> Element {
    let q = query.read().clone();
    let plain = |items: Vec<String>| {
        items
            .into_iter()
            .map(|g| (g.clone(), g))
            .collect::<Vec<_>>()
    };
    let ui = use_context::<UiState>();
    let db = consume_context::<Services>().db;
    let present = use_cached_read(
        move || format!("{}|present_filters", ui.revision.read()),
        move || {
            let _ = *ui.revision.read();
            let db = db.clone();
            async move { db.present_filters().await.map_err(|e| e.to_string()) }
        },
    );
    let (present_entities, present_states) = present.value().unwrap_or_default();
    let states = STATES
        .iter()
        .filter(|s| present_states.iter().any(|p| p == **s) || q.state == **s)
        .map(|s| ((*s).to_owned(), (*s).to_owned()))
        .collect::<Vec<_>>();
    let entities = ENTITIES
        .iter()
        .filter(|(_, n)| present_entities.iter().any(|p| p == n) || q.entidad == *n)
        .map(|(_, n)| ((*n).to_owned(), (*n).to_owned()))
        .collect::<Vec<_>>();
    let fits = [0, 50, 70, 85].map(|n| {
        (
            n.to_string(),
            if n == 0 {
                "Cualquiera".to_owned()
            } else {
                format!("{n} o más")
            },
        )
    });
    let fit_value = if q.fit_min == 0 {
        String::new()
    } else {
        q.fit_min.to_string()
    };
    let active = usize::from(!q.giro.is_empty())
        + usize::from(!q.municipio.is_empty())
        + usize::from(!q.state.is_empty())
        + usize::from(!q.entidad.is_empty())
        + usize::from(!q.web.is_empty())
        + usize::from(q.fit_min > 0);
    rsx! {
        div { class: "filter-row", role: "group", aria_label: "Filtros",
            Dropdown { svg: ICON_TAG, label: "Giro", value: q.giro.clone(), options: plain(giros), searchable: true,
                onpick: move |v: String| { let mut w = query.write(); w.giro = v; w.page = 0; } }
            Dropdown { svg: ICON_PIN, label: "Municipio", value: q.municipio.clone(), options: plain(municipios), searchable: true,
                onpick: move |v: String| { let mut w = query.write(); w.municipio = v; w.page = 0; } }
            Dropdown { svg: ICON_FLAG, label: "Etapa", value: q.state.clone(), options: states,
                onpick: move |v: String| { let mut w = query.write(); w.state = v; w.page = 0; } }
            Dropdown { svg: ICON_MAP, label: "Estado", value: q.entidad.clone(), options: entities, searchable: true,
                onpick: move |v: String| { let mut w = query.write(); w.entidad = v; w.municipio.clear(); w.giro.clear(); w.page = 0; } }
            Dropdown { svg: ICON_GLOBE, label: "Sitio web", value: q.web.clone(), options: WEB_OPTIONS.iter().map(|(v, l)| ((*v).to_owned(), (*l).to_owned())).collect(),
                onpick: move |v: String| { let mut w = query.write(); w.web = v; w.page = 0; } }
            Dropdown { svg: ICON_GAUGE, label: "Compatibilidad", value: fit_value, options: fits.to_vec(),
                onpick: move |v: String| { let mut w = query.write(); w.fit_min = v.parse().unwrap_or(0); w.page = 0; } }
            span { class: "bar-sep", aria_hidden: "true" }
            button {
                class: if q.contactable { "chip toggle active" } else { "chip toggle" },
                aria_pressed: q.contactable,
                onclick: move |_| { let mut w = query.write(); w.contactable = !w.contactable; w.page = 0; },
                {icon(ICON_PHONE)}
                span { class: "chip-label", "Con contacto" }
            }
            if active > 0 {
                button {
                    class: "chip clear",
                    title: "Limpiar filtros",
                    aria_label: "Limpiar {active} filtros",
                    onclick: move |_| { let mut w = query.write(); w.giro.clear(); w.municipio.clear(); w.state.clear(); w.entidad.clear(); w.web.clear(); w.fit_min = 0; w.page = 0; },
                    {icon(ICON_CLEAR)}
                }
            }
        }
    }
}

/// Read-only counts for the current search. They are text, not buttons: only chips are interactive.
#[component]
pub(super) fn Insights(query: Signal<Query>) -> Element {
    let db = consume_context::<Services>().db;
    let ui = use_context::<UiState>();
    let counts = use_cached_read(
        move || {
            let q = query.read();
            let view = format!("{:?}", q.view);
            format!(
                "{}|insights:{}:{}:{}:{}:{}:{}:{}:{}:{}",
                ui.revision.read(),
                q.profile.id(),
                view,
                q.contactable,
                q.entidad,
                q.giro,
                q.municipio,
                q.state,
                q.fit_min,
                q.search
            )
        },
        move || {
            let _ = *ui.revision.read();
            let base = query.read().clone();
            let db = db.clone();
            async move {
                let mut out = [0usize; 4];
                for (slot, web) in ["", "sin_sitio", "no_abre", "mejorable"]
                    .into_iter()
                    .enumerate()
                {
                    let q = Query {
                        web: web.into(),
                        size: 1,
                        page: 0,
                        ..base.clone()
                    };
                    out[slot] = db.page(q).await.map_err(|e| e.to_string())?.total;
                }
                Ok(out)
            }
        },
    );
    let Some(c) = counts.value() else {
        return rsx! {div { class: "kpis" }};
    };
    let items = [
        ("En la lista", c[0]),
        ("Sin sitio", c[1]),
        ("Sitio caído", c[2]),
        ("Con problemas", c[3]),
    ];
    rsx! {
        div { class: "kpis", role: "group", aria_label: "Resumen de la lista",
            for (label, n) in items {
                div { class: if n == 0 { "kpi zero" } else { "kpi" },
                    strong { "{number(n)}" }
                    span { "{label}" }
                }
            }
        }
    }
}

/// The two rows shared by every screen: search, read-only summary and screen controls above; filters below.
#[component]
pub(super) fn QueryBar(
    query: Signal<Query>,
    giros: Vec<String>,
    municipios: Vec<String>,
    #[props(default)] lead: Option<Element>,
    #[props(default)] trail: Option<Element>,
    #[props(default = true)] insights: bool,
) -> Element {
    rsx! {
        div { class: "filter-bar",
            div { class: "bar-row",
                if let Some(lead) = lead { {lead} }
                SearchBox { query, compact: true }
                if insights { Insights { query } }
                if let Some(trail) = trail { div { class: "bar-trail", {trail} } }
            }
            FilterBar { query, giros, municipios }
        }
    }
}
