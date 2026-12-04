//! "Mapa": saved businesses around the user's location.
use super::{Screen, UiState, number, open_link};
use crate::{Services, mapview::SlippyMap, view_cache::use_cached_read};
use dioxus::prelude::*;
use prospect_core::{
    Profile, Query, View, contacts,
    maps::{self, FitLevel, MapBusiness, MarkerLayer, NearbyFilter, Viewport},
};
use std::sync::Arc;

const MAX_MARKERS: usize = 300;
const MAX_LISTED: usize = 100;

fn directions_url(b: &MapBusiness) -> String {
    format!(
        "https://www.google.com/maps/dir/?api=1&destination={:.6},{:.6}",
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
    let mut view = use_signal(|| maps::initial_view(user, &businesses));
    let mut filter = use_signal(|| NearbyFilter {
        radius_km: Some(5.0),
        ..Default::default()
    });
    let mut selected = use_signal(String::new);
    let mut placing = use_signal(|| false);
    let current = view();
    let rules = filter();
    let layer: MarkerLayer = maps::markers(&businesses, &current, &rules, MAX_MARKERS);
    let near = maps::nearby(
        &businesses,
        user,
        &NearbyFilter {
            radius_km: user.and(rules.radius_km),
            ..rules
        },
    );
    let chosen = businesses.iter().position(|b| b.id == *selected.read());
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
    let list = businesses.clone();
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
                    button { class:"button primary compact", aria_pressed:placing(), onclick:move |_|{let next=!*placing.peek();placing.set(next);},
                        if placing() { "Cancelar marcado" } else { "Marcar mi ubicación" }
                    }
                    button { class:"button secondary compact", disabled:user.is_none(), onclick:move |_|{
                        if let Some((lat,lon))=user {
                            let v=view.peek().centered(lat,lon);
                            let zoom=filter.peek().radius_km.map_or(15,|km|v.zoom_for_radius(lat,km));
                            view.set(Viewport{zoom,..v});
                        }
                    }, "Centrar en mí" }
                    if user.is_some() { button { class:"link-button small", onclick:move |_|remove_location(None), "Quitar ubicación" } }
                    span { class:"muted small", role:"status",
                        if placing() { "Haz clic en el mapa donde estás." }
                        else { "Mostrando {number(layer.shown)} de {number(layer.in_view)} negocios en vista" }
                    }
                    div { class:"map-legend",
                        for level in [FitLevel::High,FitLevel::Medium,FitLevel::Low] { span { i { class:"map-dot {level.id()}" } "{level.label()}" } }
                    }
                }
                SlippyMap { home:paths.home.clone(), view, layer, selected:chosen, pin:user, radius_km:rules.radius_km, placing:placing(), on_click }
            }
            aside { class:"panel map-side", aria_label:"Cerca de mí",
                if let Some(b)=chosen.map(|i|businesses[i].clone()) { BusinessCard { key:"{b.id}", profile, km:user.map(|o|maps::haversine_km(o,(b.lat,b.lon))), business:b, on_close:move |_|selected.set(String::new()) } }
                div { class:"panel-heading", h2 { "Cerca de mí" } span { class:"badge", "{number(near.len())}" } }
                div { class:"map-filters",
                    label { "Radio " select { disabled:user.is_none(), value:rules.radius_km.map_or("0".into(),|km|format!("{km}")),
                        onchange:move |e|filter.write().radius_km=e.value().parse::<f64>().ok().filter(|km|*km>0.0),
                        for km in ["1","3","5","10","25"] { option { value:km, selected:rules.radius_km.map(|v|format!("{v}")).as_deref()==Some(km), "{km} km" } }
                        option { value:"0", selected:rules.radius_km.is_none(), "Todos" }
                    } }
                    label { class:"check-label", input { r#type:"checkbox", checked:rules.reachable, onchange:move |e|filter.write().reachable=e.checked() } "Con WhatsApp o teléfono" }
                    label { class:"check-label", input { r#type:"checkbox", checked:rules.without_site, onchange:move |e|filter.write().without_site=e.checked() } "Sin sitio web declarado" }
                    label { "Encaje mínimo " select { onchange:move |e|filter.write().min_fit=e.value().parse().unwrap_or(0),
                        option { value:"0", "Cualquiera" } option { value:"{maps::MEDIUM_FIT}", "Medio o alto" } option { value:"{maps::HIGH_FIT}", "Sólo alto" }
                    } }
                    if user.is_none() { p { class:"muted small", "Marca tu ubicación para ordenar por distancia." } }
                }
                div { class:"map-list",
                    for (index,km) in near.iter().take(MAX_LISTED).copied() { {
                        let b=&businesses[index];
                        let (id,lat,lon)=(b.id.clone(),b.lat,b.lon);
                        rsx! { button { key:"{b.id}", class:if chosen==Some(index){"queue-item selected"}else{"queue-item"},
                            onclick:move |_|{selected.set(id.clone());let v=view.peek().centered(lat,lon);view.set(Viewport{zoom:v.zoom.max(16),..v});},
                            div { class:"queue-title", strong { "{b.name}" } span { class:"score-chip", "{b.fit}" } }
                            p { i { class:"map-dot {FitLevel::of(b.fit).id()}" } if let Some(km)=km { "{distance(km)} · " } "{b.giro}" }
                        } }
                    } }
                    if near.is_empty() { p { class:"empty", "Sin negocios con estos filtros." } }
                    if near.len()>MAX_LISTED { p { class:"muted small panel-note", "Se listan los primeros {MAX_LISTED}." } }
                }
            }
        }
    }
}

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
    let call = (!b.phone.is_empty()).then(|| format!("tel:+52{}", b.phone));
    let directions = directions_url(&b);
    let record = b.clone();
    rsx! { div { class:"map-card",
        h3 { "{b.name}" }
        p { "{b.giro}" }
        p { class:"muted", "{b.address}" }
        p { class:"muted", "{b.municipio}, {b.entidad}" }
        p { i { class:"map-dot {FitLevel::of(b.fit).id()}" } "{FitLevel::of(b.fit).label()} · {b.fit}" if let Some(km)=km { " · a {distance(km)} en línea recta" } }
        div { class:"action-row",
            if !whatsapp.is_empty() { button { class:"button secondary compact", onclick:move |_|open(&whatsapp,ui), "Abrir WhatsApp" } }
            if let Some(link)=call { button { class:"button secondary compact", onclick:move |_|open(&link,ui), "Llamar" } }
            button { class:"button primary compact", onclick:move |_|{
                let mut ui=ui;
                ui.query.set(Query{profile,view:View::All,search:record.name.clone(),municipio:record.municipio.clone(),entidad:record.entidad.clone(),size:60,..Default::default()});
                ui.selected.set(record.id.clone());
                ui.screen.set(Screen::Base);
            }, "Ver ficha" }
            button { class:"button secondary compact", onclick:move |_|open(&directions,ui), "Cómo llegar" }
            button { class:"link-button small", onclick:move |_|on_close.call(()), "Cerrar" }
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
            "Cerca de mí",
            "Marcar mi ubicación",
            "Centrar en mí",
            " m · ",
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
