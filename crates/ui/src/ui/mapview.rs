//! "Mapa": saved businesses around the user's location.
use super::{Screen, UiState, copied, number, open_link};
use crate::{Services, mapview::SlippyMap, view_cache::use_cached_read, wizard::format_mx_phone};
use dioxus::prelude::*;
use prospect_core::{
    Profile, Query, View, catalog, contacts,
    intelligence::TerritorialSummary,
    maps::{self, FitLevel, MapBusiness, MarkerLayer, NearbyFilter, Viewport},
};
use std::sync::Arc;

const ICON_PIN: &str = r#"<svg viewBox="0 0 16 16"><path d="M8 14.5s4.5-4.2 4.5-7.7a4.5 4.5 0 0 0-9 0c0 3.5 4.5 7.7 4.5 7.7Z"/><circle cx="8" cy="6.8" r="1.6"/></svg>"#;
const ICON_CENTER: &str = r#"<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="3"/><path d="M8 1.5v3M8 11.5v3M1.5 8h3M11.5 8h3"/></svg>"#;
const ICON_FRAME: &str = r#"<svg viewBox="0 0 16 16"><path d="M2 5.5V2h3.5M10.5 2H14v3.5M14 10.5V14h-3.5M5.5 14H2v-3.5"/></svg>"#;
const ICON_CHART: &str =
    r#"<svg viewBox="0 0 16 16"><path d="M2.5 13.5v-6M8 13.5v-10M13.5 13.5v-7"/></svg>"#;
const ICON_PIN_OFF: &str = r#"<svg viewBox="0 0 16 16"><path d="M8 14.5s4.5-4.2 4.5-7.7a4.5 4.5 0 0 0-9 0c0 3.5 4.5 7.7 4.5 7.7ZM2 2l12 12"/></svg>"#;
const MAX_MARKERS: usize = 300;
const MAX_LISTED: usize = 100;

/// The filters of the shared bar, applied to what the map can know about a business.
fn passes(q: &Query, b: &MapBusiness) -> bool {
    let same = |wanted: &str, actual: &str| {
        wanted.is_empty()
            || wanted
                .split('|')
                .any(|w| catalog::fold(w) == catalog::fold(actual))
    };
    let search = catalog::fold(q.search.trim());
    (search.is_empty()
        || catalog::fold(&b.name).contains(&search)
        || catalog::fold(&b.giro).contains(&search)
        || catalog::fold(&b.municipio).contains(&search))
        && same(&q.giro, &b.giro)
        && same(&q.municipio, &b.municipio)
        && same(&q.entidad, &b.entidad)
        && (q.state.is_empty() || q.state.split('|').any(|s| s == b.estado))
        && b.fit >= q.fit_min
        && (!q.contactable || b.reachable())
        && match q.web.as_str() {
            "sin_sitio" => !b.has_site,
            "con_sitio" => b.has_site,
            _ => true,
        }
}
fn directions_url(b: &MapBusiness) -> String {
    format!(
        "https://www.google.com/maps/dir/?api=1&destination={:.6},{:.6}",
        b.lat, b.lon
    )
}
fn google_maps_url(b: &MapBusiness) -> String {
    format!(
        "https://www.google.com/maps/search/?api=1&query={:.6},{:.6}",
        b.lat, b.lon
    )
}
fn distance(km: f64) -> String {
    if km < 1.0 {
        format!("{:.0} m", km * 1000.0)
    } else {
        format!("{km:.1} km")
    }
}
fn open(link: &str, mut ui: UiState) {
    if let Err(e) = open_link(link) {
        ui.toast.set(e);
    }
}

#[component]
pub(super) fn MapPanel(profile: Profile) -> Element {
    let db = consume_context::<Services>().db;
    let ui = use_context::<UiState>();
    let businesses = use_cached_read(
        move || format!("{}|map:{}", ui.revision.read(), profile.id()),
        move || {
            let _ = *ui.revision.read();
            let db = db.clone();
            async move { db.map_businesses(profile).await.map_err(|e| e.to_string()) }
        },
    );
    if let Some(status) = businesses.status("el mapa") {
        return status;
    }
    rsx! { MapWorkspace { profile, businesses:businesses.value().unwrap_or_default() } }
}

#[component]
fn MapWorkspace(profile: Profile, businesses: Arc<Vec<MapBusiness>>) -> Element {
    let paths = consume_context::<Services>().db.paths;
    let mut ui = use_context::<UiState>();
    let user = ui.settings.read().user_location();
    let mut view = use_signal(|| match user {
        Some(_) => maps::initial_view(user, &businesses),
        None => maps::fit_view(&businesses, 0.0, 0.0),
    });
    let all_for_fit = businesses.clone();
    use_effect(move || {
        let q = ui.query.read().clone();
        if user.is_some() {
            return;
        }
        let list: Vec<MapBusiness> = all_for_fit
            .iter()
            .filter(|b| passes(&q, b))
            .cloned()
            .collect();
        let size = *view.peek();
        view.set(maps::fit_view(&list, size.width, size.height));
    });
    let mut filter = use_signal(|| NearbyFilter {
        radius_km: Some(5.0),
        ..Default::default()
    });
    let mut show_intel = use_signal(|| false);
    let mut selected = use_signal(String::new);
    let mut placing = use_signal(|| false);
    let current = view();
    let rules = filter();
    let shared = ui.query.read().clone();
    let visible: Vec<MapBusiness> = businesses
        .iter()
        .filter(|b| passes(&shared, b))
        .cloned()
        .collect();
    let summary = TerritorialSummary::compute(&visible);
    let layer: MarkerLayer = maps::markers(&visible, &current, &rules, MAX_MARKERS);
    let near = maps::nearby(
        &visible,
        user,
        &NearbyFilter {
            radius_km: user.and(rules.radius_km),
            ..rules
        },
    );
    let chosen = visible.iter().position(|b| b.id == *selected.read());
    let save_paths = paths.clone();
    let mut save_location = move |location: Option<(f64, f64)>| {
        let mut settings = ui.settings.peek().clone();
        settings.set_user_location(location);
        match settings.save(&save_paths) {
            Ok(()) => {
                ui.settings.set(settings);
                ui.toast.set(if location.is_some() {
                    "Ubicación guardada".into()
                } else {
                    "Ubicación eliminada".into()
                });
            }
            Err(e) => ui.toast.set(e.to_string()),
        }
    };
    let mut remove_location = save_location.clone();
    let list = visible.clone();
    let frame_list = visible.clone();
    let on_click = move |(x, y): (f64, f64)| {
        let v = *view.peek();
        if *placing.peek() {
            placing.set(false);
            save_location(Some(v.to_geo(x, y)));
            return;
        }
        let layer = maps::markers(&list, &v, &filter.peek(), MAX_MARKERS);
        match maps::marker_at(&layer.markers, x, y) {
            Some(m) if m.count > 1 => {
                let (lat, lon) = v.to_geo(m.x, m.y);
                view.set(Viewport {
                    zoom: (v.zoom + 2).min(maps::MAX_ZOOM),
                    ..v.centered(lat, lon)
                });
            }
            Some(m) => selected.set(list[m.index].id.clone()),
            None => selected.set(String::new()),
        }
    };
    rsx! {
        if businesses.is_empty() {
            div { class:"notice", role:"status", strong { "Todavía no hay negocios en el mapa" }
                p { class:"small", "Primero descarga negocios en Negocios → Actualizar mi lista. Aparecerán los que tengan coordenadas." }
            }
        }
        div { class:"map-screen",
            section { class:"panel map-stage", aria_label:"Mapa de negocios",
                div { class:"map-bar",
                    button { class:if placing() {"chip active"} else {"chip"}, aria_pressed:placing(), onclick:move |_|{let next=!*placing.peek();placing.set(next);},
                        span { class:"fi", aria_hidden:"true", dangerous_inner_html:ICON_PIN }
                        if placing() { "Cancelar marcado" } else { "Marcar mi ubicación" }
                    }
                    button { class:"chip", disabled:user.is_none(), onclick:move |_|{
                        if let Some((lat,lon))=user {
                            let v=view.peek().centered(lat,lon);
                            let zoom=filter.peek().radius_km.map_or(15,|km|v.zoom_for_radius(lat,km));
                            view.set(Viewport{zoom,..v});
                        }
                    }, span { class:"fi", aria_hidden:"true", dangerous_inner_html:ICON_CENTER } "Centrar en mí" }
                    button { class:"chip", disabled:frame_list.is_empty(), onclick:move |_|{
                        let size = *view.peek();
                        let next = maps::fit_view(&frame_list, size.width, size.height);
                        view.set(next);
                    }, span { class:"fi", aria_hidden:"true", dangerous_inner_html:ICON_FRAME } "Encuadrar negocios" }
                    span { class:"bar-sep", aria_hidden:"true" }
                    button {
                        class: if show_intel() { "chip active" } else { "chip" },
                        disabled: businesses.is_empty(),
                        aria_pressed: show_intel(),
                        onclick: move |_| { let next = !*show_intel.peek(); show_intel.set(next); },
                        span { class:"fi", aria_hidden:"true", dangerous_inner_html:ICON_CHART }
                        if show_intel() { "Ocultar resumen" } else { "Resumen de zona" }
                    }
                    if user.is_some() { button { class:"chip clear", title:"Quitar mi ubicación", aria_label:"Quitar mi ubicación", onclick:move |_|remove_location(None), span { class:"fi", aria_hidden:"true", dangerous_inner_html:ICON_PIN_OFF } } }
                    span { class:"muted small", role:"status",
                        "Mostrando {number(layer.shown)} de {number(layer.in_view)} en vista"
                    }
                    div { class:"map-legend",
                        for level in [FitLevel::High,FitLevel::Medium,FitLevel::Low] { span { i { class:"map-dot {level.id()}" } "{level.label()}" } }
                    }
                }
                if show_intel() && summary.total > 0 {
                    div { class:"map-intel", role:"region", aria_label:"Resumen de zona",
                        div { class:"map-intel-kpis",
                            div { class:"map-intel-kpi",
                                span { class:"muted small", "Calidad de oportunidades" }
                                div { class:"map-semaphore-bar",
                                    div { class:"seg high", style:"width: {summary.pct(summary.high_fit)}%" }
                                    div { class:"seg medium", style:"width: {summary.pct(summary.medium_fit)}%" }
                                    div { class:"seg low", style:"width: {summary.pct(summary.low_fit)}%" }
                                }
                                span { class:"small",
                                    strong { "{summary.pct(summary.high_fit)}% alta" }
                                    " · {summary.pct(summary.medium_fit)}% media · {summary.pct(summary.low_fit)}% baja"
                                }
                            }
                            div { class:"map-intel-kpi",
                                span { class:"muted small", "Sin página web" }
                                strong { class:"map-kpi-num", "{summary.pct(summary.without_site)}%" }
                                span { class:"muted small", "{number(summary.without_site)} de {number(summary.total)}" }
                            }
                            div { class:"map-intel-kpi",
                                span { class:"muted small", "Listos para contactar" }
                                strong { class:"map-kpi-num", "{summary.pct(summary.reachable)}%" }
                                span { class:"muted small", "{number(summary.reachable)} con tel. o correo" }
                            }
                        }
                        if !summary.top_municipalities.is_empty() {
                            div { class:"map-intel-clusters",
                                span { class:"muted small", "Zonas con más oportunidades — haz clic para verlas en Hoy:" }
                                div { class:"map-cluster-list",
                                    for c in summary.top_municipalities.iter().cloned() {
                                        {
                                            let (band_id, band_label) = c.lq_band();
                                            let muni = c.municipio.clone();
                                            rsx! {
                                                button {
                                                    key: "{c.municipio}",
                                                    r#type: "button",
                                                    class: "map-cluster-btn",
                                                    onclick: move |_| {
                                                        let mut u = ui;
                                                        u.query.set(Query {
                                                            profile,
                                                            view: View::Today,
                                                            municipio: muni.clone(),
                                                            size: 60,
                                                            ..Default::default()
                                                        });
                                                        u.screen.set(Screen::Today);
                                                    },
                                                    strong { "{c.municipio}" }
                                                    span { class:"muted small", "{number(c.high_fit)} de {number(c.total)} recomendados" }
                                                    span { class:"map-lq-badge {band_id}", "{band_label}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if placing() {
                    div { class:"map-placing-banner", role:"status",
                        "Haz clic en cualquier punto del mapa para fijar tu ubicación."
                    }
                }
                div { class:"map-canvas",
                    SlippyMap { home:paths.home.clone(), view, layer, selected:chosen, pin:user, radius_km:rules.radius_km, placing:placing(), on_click }
                    if let Some(b)=chosen.map(|i|visible[i].clone()) {
                        {
                            let (x,y)=current.to_screen(b.lat,b.lon);
                            let right_side = x > current.width.max(900.0) - 360.0;
                            let below = y < 260.0;
                            let left = if right_side { (x - 338.0).max(8.0) } else { x + 16.0 };
                            let top = if below { y + 14.0 } else { (y - 250.0).max(8.0) };
                            rsx! {
                                div { class:"map-popup", style:"left:{left}px;top:{top}px",
                                    BusinessCard { key:"{b.id}", profile, km:user.map(|o|maps::haversine_km(o,(b.lat,b.lon))), business:b.clone(), on_close:move |_|selected.set(String::new()) }
                                }
                            }
                        }
                    }
                }
            }
            aside { class:"panel map-side", aria_label:"Cerca de mí",
                div { class:"panel-heading", h2 { "Cerca de ti" } span { class:"badge", "{number(near.len())}" } }
                div { class:"map-filters",
                    div { class:"map-radius-row",
                        span { class:"muted small", "Radio:" }
                        div { class:"map-radius-pills", role:"group", aria_label:"Radio de búsqueda",
                            for km in [1.0f64, 3.0, 5.0, 10.0, 25.0] {
                                button {
                                    r#type:"button",
                                    class:if rules.radius_km == Some(km) { "map-pill active" } else { "map-pill" },
                                    disabled:user.is_none(),
                                    onclick:move |_|{
                                        filter.write().radius_km = Some(km);
                                        if let Some((lat, lon)) = user {
                                            let v = view.peek().centered(lat, lon);
                                            view.set(Viewport { zoom: v.zoom_for_radius(lat, km), ..v });
                                        }
                                    },
                                    "{km:.0} km"
                                }
                            }
                            button {
                                r#type:"button",
                                class:if rules.radius_km.is_none() { "map-pill active" } else { "map-pill" },
                                disabled:user.is_none(),
                                onclick:move |_| filter.write().radius_km = None,
                                "Todos"
                            }
                        }
                    }
                    if user.is_none() { p { class:"muted small", "Marca tu ubicación para activar el radio y ordenar por distancia." } }
                }
                div { class:"map-list",
                    for (index,km) in near.iter().take(MAX_LISTED).copied() { {
                        let b=&visible[index];
                        let (id,lat,lon)=(b.id.clone(),b.lat,b.lon);
                        rsx! { button { key:"{b.id}", class:if chosen==Some(index){"queue-item has-icon selected"}else{"queue-item has-icon"},
                            onclick:move |_|{selected.set(id.clone());let v=view.peek().centered(lat,lon);view.set(Viewport{zoom:v.zoom.max(16),..v});},
                            super::giro_icon::GiroTile { clase_id:b.clase_id.clone(), giro:b.giro.clone() }
                            div { class:"queue-title", strong { "{b.name}" } span { class:"score-chip", "{b.fit}" } }
                            p { if let Some(km)=km { span { class:"dist", "{distance(km)}" } } "{b.actividad_or_giro()}" }
                        } }
                    } }
                    if near.is_empty() { p { class:"empty", "Sin negocios con estos filtros." } }
                    if near.len()>MAX_LISTED { p { class:"muted small panel-note", "Se listan los primeros {MAX_LISTED}." } }
                }
            }
        }
    }
}

const ICON_CLOSE: &str = r#"<svg viewBox="0 0 16 16"><path d="m4 4 8 8M12 4l-8 8"/></svg>"#;
const ICON_WA: &str = r#"<svg viewBox="0 0 16 16"><path d="M2.5 13.5 3.4 10A5.7 5.7 0 1 1 6 12.6Z"/><path d="M6 6.3c0 2 1.7 3.7 3.7 3.7l.8-1-1.4-.8-.6.5A2.7 2.7 0 0 1 6.9 7l.5-.6-.8-1.4Z"/></svg>"#;
const ICON_COPY: &str = r#"<svg viewBox="0 0 16 16"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5v-2a1.5 1.5 0 0 0-1.5-1.5H4A1.5 1.5 0 0 0 2.5 3.5V9A1.5 1.5 0 0 0 4 10.5h1.5"/></svg>"#;
const ICON_CALL: &str = r#"<svg viewBox="0 0 16 16"><path d="M3 2.5h2.5l1 3-1.5 1a8 8 0 0 0 4 4l1-1.5 3 1V13a1.5 1.5 0 0 1-1.5 1.5A10.5 10.5 0 0 1 1.5 4 1.5 1.5 0 0 1 3 2.5Z"/></svg>"#;
const ICON_MAPS: &str = r#"<svg viewBox="0 0 16 16"><path d="M6 3 2 4.5v9L6 12l4 1.5 4-1.5v-9L10 4.5ZM6 3v9M10 4.5v9"/></svg>"#;
const ICON_ROUTE: &str =
    r#"<svg viewBox="0 0 16 16"><path d="m2 7.5 12-5.5-5.5 12-1.5-5Z"/></svg>"#;
const ICON_CARD: &str = r#"<svg viewBox="0 0 16 16"><rect x="2" y="3" width="12" height="10" rx="1.5"/><circle cx="6" cy="7.5" r="1.4"/><path d="M3.8 11c.4-1.2 1.2-1.7 2.2-1.7s1.8.5 2.2 1.7M9.5 6.5h3M9.5 9h2"/></svg>"#;
const ICON_FUNNEL: &str =
    r#"<svg viewBox="0 0 16 16"><path d="M2 3h12l-4.500 5.500V13l-3-1.500V8.500Z"/></svg>"#;
const ICON_SMALL_PIN: &str = r#"<svg viewBox="0 0 16 16"><path d="M8 14.500s4.500-4.200 4.500-7.700a4.500 4.500 0 0 0-9 0c0 3.500 4.500 7.700 4.500 7.700Z"/><circle cx="8" cy="6.800" r="1.600"/></svg>"#;

fn tool(svg: &'static str) -> Element {
    rsx! { span { class:"fi", aria_hidden:"true", dangerous_inner_html:svg } }
}

/// Quick facts and actions for the business chosen on the map.
#[component]
fn BusinessCard(
    profile: Profile,
    business: MapBusiness,
    km: Option<f64>,
    on_close: EventHandler<()>,
) -> Element {
    let ui = use_context::<UiState>();
    let b = business;
    let whatsapp = contacts::whatsapp_url(&b.whatsapp, "");
    let phone_display = format_mx_phone(&b.phone);
    let phone_copy = phone_display.clone();
    let call = (!b.phone.is_empty()).then(|| format!("tel:+52{}", b.phone));
    let directions = directions_url(&b);
    let gmaps = google_maps_url(&b);
    let record = b.clone();
    let giro_filter = b.giro.clone();
    let level = FitLevel::of(b.fit);
    rsx! { div { class:"map-card",
        div { class:"mc-head",
            super::giro_icon::GiroTile { clase_id:b.clase_id.clone(), giro:b.giro.clone() }
            div { class:"mc-title",
                h3 { "{b.name}" }
                p { class:"mc-giro", "{b.actividad_or_giro()}" }
            }
            button { class:"icon-tool ghost", title:"Cerrar", aria_label:"Cerrar", onclick:move |_|on_close.call(()), {tool(ICON_CLOSE)} }
        }
        div { class:"mc-facts",
            p { {tool(ICON_SMALL_PIN)} span { "{b.address}, {b.municipio}" } }
            if !phone_display.is_empty() { p { {tool(ICON_CALL)} strong { "{phone_display}" } } }
            p { i { class:"map-dot {level.id()}" } span { "{level.label()} {b.fit}" } if let Some(km)=km { span { class:"muted", "a {distance(km)}" } } }
        }
        div { class:"mc-actions",
            if !whatsapp.is_empty() { button { class:"icon-tool primary", title:"Escribir por WhatsApp", aria_label:"Escribir por WhatsApp", onclick:move |_|open(&whatsapp,ui), {tool(ICON_WA)} } }
            if !phone_copy.is_empty() { button { class:"icon-tool", title:"Copiar teléfono", aria_label:"Copiar teléfono", onclick:move |_|copied(&phone_copy,ui), {tool(ICON_COPY)} } }
            if let Some(link)=call { button { class:"icon-tool", title:"Llamar", aria_label:"Llamar", onclick:move |_|open(&link,ui), {tool(ICON_CALL)} } }
            button { class:"icon-tool", title:"Abrir en Google Maps", aria_label:"Abrir en Google Maps", onclick:move |_|open(&gmaps,ui), {tool(ICON_MAPS)} }
            button { class:"icon-tool", title:"Cómo llegar", aria_label:"Cómo llegar", onclick:move |_|open(&directions,ui), {tool(ICON_ROUTE)} }
            button { class:"icon-tool", title:"Filtrar solo este giro", aria_label:"Filtrar solo este giro", onclick:move |_|{let mut q=ui.query;let mut w=q.write();w.giro=giro_filter.clone();w.page=0;}, {tool(ICON_FUNNEL)} }
            button { class:"icon-tool wide", title:"Abrir la ficha", aria_label:"Abrir la ficha", onclick:move |_|{
                let mut ui=ui;
                ui.query.set(Query{profile,view:View::All,search:record.name.clone(),municipio:record.municipio.clone(),entidad:record.entidad.clone(),size:60,..Default::default()});
                ui.selected.set(record.id.clone());
                ui.screen.set(Screen::Base);
            }, {tool(ICON_CARD)} span { "Ficha" } }
        }
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prospect_core::{AppPaths, Db, Prospect, Settings};

    #[component]
    fn MapProbe() -> Element {
        let services = consume_context::<Services>();
        use_context_provider(|| Signal::new(crate::view_cache::ViewCache::default()));
        use_context_provider(|| super::super::review_tests::make_test_ui_state(&services, 0));
        rsx! { MapPanel { profile:Profile::MiOferta } }
    }

    #[tokio::test]
    async fn map_lists_nearby_businesses_without_network() {
        let temp = tempfile::tempdir().unwrap();
        let db = Db::open(AppPaths::at(temp.path()).unwrap()).unwrap();
        db.import_records(vec![Prospect {
            id: "1".into(),
            nombre: "Taller Cercano".into(),
            latitud: Some(19.433),
            longitud: Some(-99.133),
            ..Default::default()
        }])
        .await
        .unwrap();
        let mut settings = Settings::default();
        settings.set_user_location(Some(maps::MEXICO_CITY));
        let mut dom = VirtualDom::new(MapProbe).with_root_context(Services {
            db,
            settings,
            layout: crate::Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                dom.render_immediate_to_vec();
                let html = dioxus_ssr::render(&dom);
                if html.contains("Taller Cercano") {
                    return html;
                }
                dom.wait_for_work().await;
            }
        })
        .await
        .expect("map should list saved businesses");
        for shown in [
            "Cerca de ti",
            "Marcar mi ubicación",
            "Centrar en mí",
            "class=\"dist\"",
        ] {
            assert!(html.contains(shown), "{shown}");
        }
        assert!(!temp.path().join("map-cache").exists());
    }

    #[test]
    fn directions_use_only_public_coordinates() {
        let b = MapBusiness {
            lat: 19.4,
            lon: -99.1,
            name: "Privado".into(),
            ..Default::default()
        };
        assert_eq!(
            directions_url(&b),
            "https://www.google.com/maps/dir/?api=1&destination=19.400000,-99.100000"
        );
    }
}
