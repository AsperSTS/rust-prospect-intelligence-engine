//! Interactive OpenStreetMap view. Needs only the data folder, so any screen can use it.
use dioxus::html::{geometry::WheelDelta, input_data::MouseButton};
use dioxus::prelude::*;
use prospect_core::maps::{self, MarkerLayer, TileKey, Viewport};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

const MEMORY_TILES: usize = 240;

#[derive(Default)]
struct TileCache {
    images: HashMap<TileKey, Rc<str>>,
    order: VecDeque<TileKey>,
}
impl TileCache {
    fn insert(&mut self, key: TileKey, image: String) {
        if self.images.insert(key, image.into()).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > MEMORY_TILES {
            if let Some(old) = self.order.pop_front() {
                self.images.remove(&old);
            }
        }
    }
}
#[derive(Clone, PartialEq)]
struct Placed {
    id: String,
    x: f64,
    y: f64,
    size: f64,
    url: Rc<str>,
}
/// Cached tiles for the view; missing ones borrow a neighbouring zoom level meanwhile.
fn placed(view: &Viewport, cache: &TileCache, anchor: (f64, f64)) -> Vec<Placed> {
    let (left, top) = view.origin();
    let (dx, dy) = (left - anchor.0, top - anchor.1);
    let mut under = Vec::new();
    let mut exact = Vec::new();
    let mut seen = HashSet::new();
    for tile in view.tiles().unwrap_or_default() {
        let mut add = |list: &mut Vec<Placed>, key: TileKey, x: f64, y: f64, size: f64| {
            if let Some(url) = cache.images.get(&key) {
                let id = format!("{}:{}:{}:{:.0}", key.0, key.1, key.2, x + dx);
                if seen.insert(id.clone()) {
                    list.push(Placed {
                        id,
                        x: (x + dx).round(),
                        y: (y + dy).round(),
                        size,
                        url: url.clone(),
                    });
                }
            }
        };
        let (z, x, y) = tile.key();
        if cache.images.contains_key(&tile.key()) {
            add(&mut exact, tile.key(), tile.left, tile.top, 256.0);
            continue;
        }
        if let Some(k) =
            (1..=3u8.min(z)).find(|k| cache.images.contains_key(&(z - k, x >> k, y >> k)))
        {
            let mask = (1u32 << k) - 1;
            add(
                &mut under,
                (z - k, x >> k, y >> k),
                tile.left - f64::from(x & mask) * 256.0,
                tile.top - f64::from(y & mask) * 256.0,
                f64::from(256u32 << k),
            );
        }
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            add(
                &mut under,
                (z + 1, x * 2 + i, y * 2 + j),
                tile.left + f64::from(i) * 128.0,
                tile.top + f64::from(j) * 128.0,
                128.0,
            );
        }
    }
    under.extend(exact);
    under
}

#[component]
fn TileImage(tile: Placed) -> Element {
    rsx! { image { x:"{tile.x}", y:"{tile.y}", width:"{tile.size}", height:"{tile.size}", href:tile.url.to_string() } }
}

#[derive(Clone, Copy)]
struct Drag {
    client: (f64, f64),
    view: Viewport,
    moved: bool,
}

/// Slippy map. `view` stays unsized, and requests nothing, until the element is measured.
#[component]
pub(crate) fn SlippyMap(
    home: PathBuf,
    view: Signal<Viewport>,
    on_click: EventHandler<(f64, f64)>,
    #[props(default)] layer: MarkerLayer,
    #[props(default)] selected: Option<usize>,
    #[props(default)] pin: Option<(f64, f64)>,
    #[props(default)] radius_km: Option<f64>,
    #[props(default)] placing: bool,
) -> Element {
    let mut view = view;
    let mut cache = use_signal(TileCache::default);
    let mut failed = use_signal(|| false);
    let mut retry = use_signal(|| 0u32);
    let mut drag = use_signal(|| None::<Drag>);
    let mut hot = use_signal(|| false);
    let hit_markers = layer.markers.clone();
    let mut wheel = use_signal(|| (0.0f64, None::<Instant>));
    let wanted = use_memo(move || {
        view.read()
            .tiles()
            .unwrap_or_default()
            .iter()
            .map(|t| t.key())
            .collect::<Vec<_>>()
    });
    let _loader = use_resource(move || {
        let keys = wanted.read().clone();
        let _ = retry();
        let home = home.clone();
        async move {
            if keys.is_empty() {
                return;
            }
            // Debounce: a change of tiles restarts this task and drops the wait.
            tokio::time::sleep(Duration::from_millis(150)).await;
            let missing = keys
                .into_iter()
                .filter(|k| !cache.peek().images.contains_key(k))
                .collect::<Vec<_>>();
            failed.set(false);
            maps::load_tiles(home, missing, |key, image| match image {
                Ok(image) => cache.write().insert(key, image),
                Err(_) => failed.set(true),
            })
            .await;
        }
    });
    let current = view();
    let (left, top) = current.origin();
    let anchor = (
        (left / 16384.0).floor() * 16384.0,
        (top / 16384.0).floor() * 16384.0,
    );
    let tiles = placed(&current, &cache.read(), anchor);
    let shift = ((anchor.0 - left).round(), (anchor.1 - top).round());
    let measured = current.width >= 1.0;
    let me = pin.filter(|_| measured).map(|(lat, lon)| {
        let (x, y) = current.to_screen(lat, lon);
        let radius = radius_km.map(|km| km * 1000.0 / current.meters_per_pixel(lat));
        (x, y, radius)
    });
    let mut zoom_by = move |step: i8, at: Option<(f64, f64)>| {
        let v = *view.peek();
        let (x, y) = at.unwrap_or((v.width / 2.0, v.height / 2.0));
        view.set(v.zoomed(v.zoom.saturating_add_signed(step), x, y));
    };
    rsx! {
        style { {include_str!("mapview.css")} }
        div {
            class: if placing { "slippy placing" } else { "slippy" },
            onresize: move |event| {
                if let Ok(size) = event.get_content_box_size() {
                    let next = view.peek().sized(size.width, size.height);
                    if next != *view.peek() {
                        view.set(next);
                    }
                }
            },
            svg { class:"slippy-svg", width:"100%", height:"100%", "aria-hidden":"true",
                g { transform:"translate({shift.0},{shift.1})",
                    for tile in tiles { TileImage { key:"{tile.id}", tile:tile.clone() } }
                }
                if let Some((x,y,Some(radius)))=me { circle { class:"map-radius", cx:"{x}", cy:"{y}", r:"{radius}" } }
                for marker in &layer.markers {
                    g { key:"{marker.index}", class:"map-marker {marker.level.id()}", transform:"translate({marker.x:.1},{marker.y:.1})",
                        circle { class:if selected==Some(marker.index){"chosen"}else{""}, r:"{marker.radius()}" }
                        if marker.count>1 { text { y:"4", text_anchor:"middle", "{marker.count}" } }
                    }
                }
                if let Some((x,y,_))=me {
                    g { class:"map-me", transform:"translate({x:.1},{y:.1})",
                        path { d:"M0 0C-5-8-13-15-13-24A13 13 0 0 1 13-24C13-15 5-8 0 0Z" }
                        circle { cy:"-24", r:"5" }
                    }
                }
            }
            div {
                class: if drag.read().is_some_and(|d| d.moved) { "slippy-surface dragging" } else if *hot.read() { "slippy-surface hot" } else { "slippy-surface" },
                tabindex: "0",
                role: "application",
                aria_label: "Mapa de calles. Arrastra para moverte; usa flechas, más y menos.",
                onmousedown: move |e| {
                    if e.trigger_button() == Some(MouseButton::Primary) {
                        e.prevent_default();
                        let c = e.client_coordinates();
                        drag.set(Some(Drag { client: (c.x, c.y), view: *view.peek(), moved: false }));
                    }
                },
                onmousemove: move |e| {
                    let Some(mut d) = *drag.peek() else {
                        let p = e.element_coordinates();
                        let over = maps::marker_at(&hit_markers, p.x, p.y).is_some();
                        if over != *hot.peek() { hot.set(over); }
                        return;
                    };
                    if !e.held_buttons().contains(MouseButton::Primary) {
                        drag.set(None);
                        return;
                    }
                    let c = e.client_coordinates();
                    let (dx, dy) = (c.x - d.client.0, c.y - d.client.1);
                    if d.moved || dx.hypot(dy) > 4.0 {
                        d.moved = true;
                        drag.set(Some(d));
                        let size = *view.peek();
                        view.set(d.view.sized(size.width, size.height).panned(dx, dy));
                    }
                },
                onmouseup: move |e| {
                    if drag.take().is_some_and(|d| !d.moved) {
                        let p = e.element_coordinates();
                        on_click.call((p.x, p.y));
                    }
                },
                onmouseleave: move |_| { drag.set(None); hot.set(false); },
                onwheel: move |e| {
                    e.prevent_default();
                    let delta = match e.delta() {
                        WheelDelta::Pixels(v) => v.y,
                        WheelDelta::Lines(v) => v.y * 40.0,
                        WheelDelta::Pages(v) => v.y * 400.0,
                    };
                    let (sum, last) = *wheel.peek();
                    let sum = sum + delta;
                    if sum.abs() >= 40.0 && last.is_none_or(|t| t.elapsed() > Duration::from_millis(180)) {
                        let p = e.element_coordinates();
                        zoom_by(if sum < 0.0 { 1 } else { -1 }, Some((p.x, p.y)));
                        wheel.set((0.0, Some(Instant::now())));
                    } else {
                        wheel.set((sum.clamp(-120.0, 120.0), last));
                    }
                },
                onkeydown: move |e| {
                    let pan = match e.key() {
                        Key::ArrowLeft => (120.0, 0.0),
                        Key::ArrowRight => (-120.0, 0.0),
                        Key::ArrowUp => (0.0, 120.0),
                        Key::ArrowDown => (0.0, -120.0),
                        Key::Character(c) if c == "+" => return zoom_by(1, None),
                        Key::Character(c) if c == "-" => return zoom_by(-1, None),
                        _ => return,
                    };
                    e.prevent_default();
                    let next = view.peek().panned(pan.0, pan.1);
                    view.set(next);
                },
            }
            div { class:"slippy-zoom",
                button { r#type:"button", class:"icon-button", aria_label:"Acercar mapa", disabled:current.zoom>=maps::MAX_ZOOM, onclick:move |_|zoom_by(1,None), "+" }
                button { r#type:"button", class:"icon-button", aria_label:"Alejar mapa", disabled:current.zoom<=maps::MIN_ZOOM, onclick:move |_|zoom_by(-1,None), "−" }
            }
            if failed() {
                div { class:"slippy-error", role:"alert", "No se pudo cargar parte del mapa. Revisa tu conexión. "
                    button { r#type:"button", class:"link-button", onclick:move |_|retry+=1, "Reintentar" }
                }
            }
            button { r#type:"button", class:"slippy-attribution",
                onclick:move |_|{let _=crate::ui::open_link("https://www.openstreetmap.org/copyright");},
                "© OpenStreetMap contributors"
            }
        }
    }
}

/// Click on the map to drop the "Estoy aquí" pin. The parent owns and persists the value.
#[component]
pub(crate) fn LocationPicker(
    home: PathBuf,
    lat: Option<f64>,
    lon: Option<f64>,
    center_hint: (f64, f64),
    on_pick: EventHandler<(f64, f64)>,
) -> Element {
    let pin = lat.zip(lon);
    let mut view = use_signal(move || match pin {
        Some((lat, lon)) => Viewport::at(lat, lon, 15),
        None => Viewport::at(center_hint.0, center_hint.1, 11),
    });
    let mut hint = use_signal(|| center_hint);
    if *hint.peek() != center_hint {
        hint.set(center_hint);
        let next = view.peek().centered(center_hint.0, center_hint.1);
        view.set(next);
    }
    rsx! {
        div { class:"location-picker",
            SlippyMap { home, view, pin, placing:true, on_click:move |(x,y)|on_pick.call(view.peek().to_geo(x,y)) }
        }
        p { class:"muted small", role:"status",
            if pin.is_some() { "Estoy aquí: marcado. Haz clic en otro punto para moverlo." }
            else { "Haz clic en el mapa donde estás." }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn PickerProbe() -> Element {
        let home = consume_context::<PathBuf>();
        rsx! { LocationPicker { home, lat:None, lon:None, center_hint:maps::MEXICO_CITY, on_pick:|_|{} } }
    }

    #[test]
    fn picker_renders_attribution_without_requesting_tiles() {
        let temp = tempfile::tempdir().unwrap();
        let mut dom = VirtualDom::new(PickerProbe).with_root_context(temp.path().to_owned());
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("© OpenStreetMap contributors"));
        assert!(html.contains("Haz clic en el mapa donde estás."));
        assert!(!html.contains("<image"));
        assert!(!temp.path().join("map-cache").exists());
    }

    #[test]
    fn missing_tiles_borrow_cached_neighbours() {
        let view = Viewport::at(19.4, -99.1, 12).sized(256.0, 256.0);
        let (z, x, y) = view.tiles().unwrap()[0].key();
        let mut cache = TileCache::default();
        cache.insert((z - 1, x / 2, y / 2), "parent".into());
        let drawn = placed(&view, &cache, (0.0, 0.0));
        assert!(drawn.iter().any(|t| t.size == 512.0));
    }
}
