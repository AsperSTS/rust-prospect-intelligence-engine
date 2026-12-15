//! Small on-demand street map and local business geography. No geocoding,
//! credentials, JavaScript or prefetch.
use crate::{Db, Profile, Prospect, contacts};
use futures_util::{StreamExt, TryStreamExt, stream};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::sync::Semaphore;

pub const MIN_ZOOM: u8 = 5;
pub const MAX_ZOOM: u8 = 18;
pub const MAX_LATITUDE: f64 = 85.05112878;
/// Largest view accepted, in CSS pixels per side; bounds the tiles of one frame.
pub const MAX_VIEW: f64 = 4096.0;
pub const MEXICO_CITY: (f64, f64) = (19.4326, -99.1332);
const EARTH_RADIUS_KM: f64 = 6371.0088;
const EQUATOR_METERS: f64 = 40_075_016.686;

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
    /// Position of the tile inside the view, in pixels.
    pub left: f64,
    pub top: f64,
    /// Unwrapped column, unique within a frame even across the antimeridian.
    pub column: i64,
}
impl Tile {
    pub fn key(&self) -> TileKey {
        (self.z, self.x, self.y)
    }
}
/// Zoom, column, row.
pub type TileKey = (u8, u32, u32);

pub fn valid_location(lat: f64, lon: f64) -> bool {
    lat.is_finite() && lon.is_finite() && lat.abs() <= MAX_LATITUDE && lon.abs() <= 180.0
}

fn world_size(zoom: u8) -> f64 {
    256.0 * f64::from(2u32.pow(u32::from(zoom)))
}
/// Web Mercator world pixels at a zoom level.
pub fn project(lat: f64, lon: f64, zoom: u8) -> (f64, f64) {
    let world = world_size(zoom);
    let rad = lat.clamp(-MAX_LATITUDE, MAX_LATITUDE).to_radians();
    (
        (lon + 180.0) / 360.0 * world,
        (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / std::f64::consts::PI) / 2.0 * world,
    )
}
/// Inverse of [`project`]; longitude wraps and latitude stops at the Mercator edge.
pub fn unproject(x: f64, y: f64, zoom: u8) -> (f64, f64) {
    let world = world_size(zoom);
    let lon = (x / world).rem_euclid(1.0) * 360.0 - 180.0;
    let n = std::f64::consts::PI * (1.0 - 2.0 * y.clamp(0.0, world) / world);
    (
        n.sinh()
            .atan()
            .to_degrees()
            .clamp(-MAX_LATITUDE, MAX_LATITUDE),
        lon,
    )
}

/// Center, zoom and size of an interactive map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub lat: f64,
    pub lon: f64,
    pub zoom: u8,
    pub width: f64,
    pub height: f64,
}
impl Viewport {
    /// A view that has not been measured yet; it requests no tiles.
    pub fn at(lat: f64, lon: f64, zoom: u8) -> Self {
        let (lat, lon) = if valid_location(lat, lon) {
            (lat, lon)
        } else {
            MEXICO_CITY
        };
        Self {
            lat,
            lon,
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            width: 0.0,
            height: 0.0,
        }
    }
    pub fn sized(mut self, width: f64, height: f64) -> Self {
        let bounded = |v: f64| {
            if v.is_finite() {
                v.clamp(0.0, MAX_VIEW)
            } else {
                0.0
            }
        };
        self.width = bounded(width);
        self.height = bounded(height);
        self
    }
    pub fn centered(mut self, lat: f64, lon: f64) -> Self {
        if valid_location(lat, lon) {
            self.lat = lat;
            self.lon = lon;
        }
        self
    }
    /// World pixel at the top-left corner of the view.
    pub fn origin(&self) -> (f64, f64) {
        let (x, y) = project(self.lat, self.lon, self.zoom);
        (x - self.width / 2.0, y - self.height / 2.0)
    }
    pub fn to_screen(&self, lat: f64, lon: f64) -> (f64, f64) {
        let world = world_size(self.zoom);
        let (cx, cy) = project(self.lat, self.lon, self.zoom);
        let (x, y) = project(lat, lon, self.zoom);
        let dx = (x - cx + world / 2.0).rem_euclid(world) - world / 2.0;
        (dx + self.width / 2.0, y - cy + self.height / 2.0)
    }
    pub fn to_geo(&self, x: f64, y: f64) -> (f64, f64) {
        let (left, top) = self.origin();
        unproject(left + x, top + y, self.zoom)
    }
    /// The view after the map is dragged by `dx`, `dy` pixels.
    pub fn panned(&self, dx: f64, dy: f64) -> Self {
        let (x, y) = project(self.lat, self.lon, self.zoom);
        let (lat, lon) = unproject(x - dx, y - dy, self.zoom);
        self.centered(lat, lon)
    }
    /// Change zoom keeping the geography under `x`, `y` in place.
    pub fn zoomed(&self, zoom: u8, x: f64, y: f64) -> Self {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let (lat, lon) = self.to_geo(x, y);
        let (wx, wy) = project(lat, lon, zoom);
        let (lat, lon) = unproject(wx - x + self.width / 2.0, wy - y + self.height / 2.0, zoom);
        Self { zoom, ..*self }.centered(lat, lon)
    }
    pub fn meters_per_pixel(&self, lat: f64) -> f64 {
        lat.to_radians().cos() * EQUATOR_METERS / world_size(self.zoom)
    }
    /// Closest zoom at which a circle of `km` fits inside the view.
    pub fn zoom_for_radius(&self, lat: f64, km: f64) -> u8 {
        let side = self.width.min(self.height).max(240.0);
        (MIN_ZOOM..=MAX_ZOOM)
            .rev()
            .find(|zoom| {
                let view = Self {
                    zoom: *zoom,
                    ..*self
                };
                km * 2000.0 / view.meters_per_pixel(lat) <= side
            })
            .unwrap_or(MIN_ZOOM)
    }
    /// Only tiles intersecting the view. Web Mercator excludes the poles.
    pub fn tiles(&self) -> crate::Result<Vec<Tile>> {
        if !valid_location(self.lat, self.lon)
            || !(MIN_ZOOM..=MAX_ZOOM).contains(&self.zoom)
            || !(0.0..=MAX_VIEW).contains(&self.width)
            || !(0.0..=MAX_VIEW).contains(&self.height)
        {
            return Err(crate::invalid("Coordenadas o escala del mapa inválidas"));
        }
        if self.width < 1.0 || self.height < 1.0 {
            return Ok(Vec::new());
        }
        let n = i64::from(2u32.pow(u32::from(self.zoom)));
        let (left, top) = self.origin();
        let span = |start: f64, length: f64| {
            (start / 256.0).floor() as i64..((start + length) / 256.0).ceil() as i64
        };
        let mut tiles = Vec::new();
        for row in span(top, self.height) {
            if !(0..n).contains(&row) {
                continue;
            }
            for column in span(left, self.width) {
                tiles.push(Tile {
                    z: self.zoom,
                    x: column.rem_euclid(n) as u32,
                    y: row as u32,
                    left: column as f64 * 256.0 - left,
                    top: row as f64 * 256.0 - top,
                    column,
                });
            }
        }
        Ok(tiles)
    }
}

/// Tiles of the fixed 896 × 640 territory view.
pub fn visible_tiles(lat: f64, lon: f64, zoom: u8) -> crate::Result<Vec<Tile>> {
    Viewport {
        lat,
        lon,
        zoom,
        width: 896.0,
        height: 640.0,
    }
    .tiles()
}

pub fn haversine_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lat_a, lat_b) = (a.0.to_radians(), b.0.to_radians());
    let half_lat = (lat_b - lat_a) / 2.0;
    let half_lon = (b.1 - a.1).to_radians() / 2.0;
    let h = half_lat.sin().powi(2) + lat_a.cos() * lat_b.cos() * half_lon.sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().min(1.0).asin()
}

pub const HIGH_FIT: i64 = 70;
pub const MEDIUM_FIT: i64 = 40;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FitLevel {
    Low,
    Medium,
    High,
}
impl FitLevel {
    pub fn of(fit: i64) -> Self {
        if fit >= HIGH_FIT {
            Self::High
        } else if fit >= MEDIUM_FIT {
            Self::Medium
        } else {
            Self::Low
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Compatibilidad baja",
            Self::Medium => "Compatibilidad media",
            Self::High => "Compatibilidad alta",
        }
    }
}

/// Public establishment data needed to place and contact it from the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapBusiness {
    pub id: String,
    pub name: String,
    pub giro: String,
    pub address: String,
    pub municipio: String,
    pub entidad: String,
    pub lat: f64,
    pub lon: f64,
    pub fit: i64,
    pub priority: i64,
    /// Ten digit numbers, empty when unknown.
    pub phone: String,
    pub whatsapp: String,
    pub has_site: bool,
    pub estado: String,
    /// SCIAN class code and its activity name, e.g. "722514" and "Restaurantes de autoservicio".
    pub clase_id: String,
    pub actividad: String,
}
impl MapBusiness {
    /// `None` when the record has no usable coordinates.
    pub fn from_prospect(p: &Prospect) -> Option<Self> {
        let (lat, lon) = (p.latitud?, p.longitud?);
        if !valid_location(lat, lon) || (lat == 0.0 && lon == 0.0) {
            return None;
        }
        let phone = p.phone();
        let whatsapp = Some(contacts::phone(&p.whatsapp))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| phone.clone());
        Some(Self {
            id: p.id.clone(),
            name: p.nombre.clone(),
            giro: p.giro.clone(),
            address: p.direccion.trim().to_owned(),
            municipio: p.municipio.clone(),
            entidad: p.entidad.clone(),
            lat,
            lon,
            fit: p.fit_score,
            priority: p.priority_score,
            phone,
            whatsapp,
            has_site: !p.sitio.trim().is_empty(),
            estado: p.estado.clone(),
            clase_id: p.clase_id.clone(),
            actividad: p.clase_actividad.clone(),
        })
    }
    /// The specific activity when known, otherwise the broader giro.
    pub fn actividad_or_giro(&self) -> &str {
        if self.actividad.trim().is_empty() {
            &self.giro
        } else {
            &self.actividad
        }
    }
    pub fn reachable(&self) -> bool {
        !self.phone.is_empty() || !self.whatsapp.is_empty()
    }
}
impl Db {
    /// Located establishments for one offer, most relevant first. Discarded ones stay out.
    pub async fn map_businesses(&self, profile: Profile) -> crate::Result<Arc<Vec<MapBusiness>>> {
        self.memoized(format!("map:{}", profile.id()), move |c| {
            let mut statement = c.prepare("SELECT p.id,p.nombre,p.estado,p.clase_id,p.clase_actividad,p.entidad,p.municipio,p.direccion,p.telefono,p.whatsapp,p.sitio,p.latitud,p.longitud,COALESCE(json_extract(s.analysis_json,'$.giro'),p.giro) AS giro,COALESCE(s.fit_score,p.fit_score) AS fit_score,COALESCE(s.priority_score,p.priority_score) AS priority_score FROM prospectos p LEFT JOIN profile_scores s ON s.prospect_id=p.id AND s.profile_id=? WHERE p.latitud IS NOT NULL AND p.longitud IS NOT NULL AND COALESCE(p.estado,'') NOT IN ('descartado','no_interesado') ORDER BY COALESCE(s.priority_score,p.priority_score) DESC,COALESCE(s.fit_score,p.fit_score) DESC,p.id")?;
            let rows = statement
                .query_map([profile.id()], crate::db::decode)?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Ok(Arc::new(
                rows.iter().filter_map(MapBusiness::from_prospect).collect(),
            ))
        })
        .await
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NearbyFilter {
    /// `None` keeps every distance.
    pub radius_km: Option<f64>,
    pub reachable: bool,
    pub without_site: bool,
    pub min_fit: i64,
}
impl NearbyFilter {
    /// Attribute filters, shared by the markers and the list.
    pub fn accepts(&self, b: &MapBusiness) -> bool {
        (!self.reachable || b.reachable())
            && (!self.without_site || !b.has_site)
            && b.fit >= self.min_fit
    }
}
/// Matching businesses as (index, distance). With an origin they are limited to the
/// radius and sorted by distance; without one they keep their relevance order.
pub fn nearby(
    businesses: &[MapBusiness],
    origin: Option<(f64, f64)>,
    filter: &NearbyFilter,
) -> Vec<(usize, Option<f64>)> {
    let mut found = businesses
        .iter()
        .enumerate()
        .filter(|(_, b)| filter.accepts(b))
        .filter_map(|(i, b)| {
            let km = origin.map(|o| haversine_km(o, (b.lat, b.lon)));
            match (km, filter.radius_km) {
                (Some(km), Some(radius)) if km > radius => None,
                _ => Some((i, km)),
            }
        })
        .collect::<Vec<_>>();
    if origin.is_some() {
        found.sort_by(|a, b| a.1.unwrap_or_default().total_cmp(&b.1.unwrap_or_default()));
    }
    found
}

pub fn centroid(businesses: &[MapBusiness]) -> Option<(f64, f64)> {
    if businesses.is_empty() {
        return None;
    }
    let count = businesses.len() as f64;
    Some((
        businesses.iter().map(|b| b.lat).sum::<f64>() / count,
        businesses.iter().map(|b| b.lon).sum::<f64>() / count,
    ))
}
/// The user's location, else the middle of the saved businesses, else Mexico City.
/// The closest zoom that shows every business, centred on their bounding box.
/// `width` and `height` are the map size in pixels; unmeasured (0) assumes a typical window.
pub fn fit_view(businesses: &[MapBusiness], width: f64, height: f64) -> Viewport {
    let (w, h) = if width > 0.0 && height > 0.0 {
        (width, height)
    } else {
        (900.0, 560.0)
    };
    let Some(first) = businesses.first() else {
        return Viewport::at(MEXICO_CITY.0, MEXICO_CITY.1, 11).sized(w, h);
    };
    let (mut lat_lo, mut lat_hi, mut lon_lo, mut lon_hi) =
        (first.lat, first.lat, first.lon, first.lon);
    for b in businesses {
        lat_lo = lat_lo.min(b.lat);
        lat_hi = lat_hi.max(b.lat);
        lon_lo = lon_lo.min(b.lon);
        lon_hi = lon_hi.max(b.lon);
    }
    let (lat, lon) = ((lat_lo + lat_hi) / 2.0, (lon_lo + lon_hi) / 2.0);
    let zoom = (MIN_ZOOM..=15)
        .rev()
        .find(|z| {
            let (x1, y1) = project(lat_hi, lon_lo, *z);
            let (x2, y2) = project(lat_lo, lon_hi, *z);
            (x2 - x1).abs() <= w * 0.85 && (y2 - y1).abs() <= h * 0.85
        })
        .unwrap_or(MIN_ZOOM);
    Viewport::at(lat, lon, zoom).sized(w, h)
}

pub fn initial_view(user: Option<(f64, f64)>, businesses: &[MapBusiness]) -> Viewport {
    match user {
        Some((lat, lon)) => Viewport::at(lat, lon, 14),
        None => {
            let (lat, lon) = centroid(businesses).unwrap_or(MEXICO_CITY);
            Viewport::at(lat, lon, 11)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub x: f64,
    pub y: f64,
    /// Most relevant business of the marker.
    pub index: usize,
    pub count: usize,
    pub level: FitLevel,
}
impl Marker {
    pub fn radius(&self) -> f64 {
        match self.count {
            1 => 8.0,
            2..=9 => 13.0,
            _ => 16.0,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerLayer {
    pub markers: Vec<Marker>,
    /// Businesses represented by the markers.
    pub shown: usize,
    /// Businesses matching inside the view, before the cap.
    pub in_view: usize,
}
const CLUSTER_CELL: f64 = 34.0;
const CLUSTER_UNTIL_ZOOM: u8 = 17;
/// Markers for the first `cap` matches inside the view, so `businesses` must already
/// be ordered by relevance. Nearby ones share a marker until street level.
pub fn markers(
    businesses: &[MapBusiness],
    view: &Viewport,
    filter: &NearbyFilter,
    cap: usize,
) -> MarkerLayer {
    let (left, top) = view.origin();
    let mut layer = MarkerLayer::default();
    let mut cells: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    for (index, b) in businesses.iter().enumerate() {
        if !filter.accepts(b) {
            continue;
        }
        let (x, y) = view.to_screen(b.lat, b.lon);
        if !(0.0..=view.width).contains(&x) || !(0.0..=view.height).contains(&y) {
            continue;
        }
        layer.in_view += 1;
        if layer.shown >= cap {
            continue;
        }
        layer.shown += 1;
        let level = FitLevel::of(b.fit);
        let single = Marker {
            x,
            y,
            index,
            count: 1,
            level,
        };
        if view.zoom >= CLUSTER_UNTIL_ZOOM {
            layer.markers.push(single);
            continue;
        }
        // Cells are anchored to the world so clusters stay stable while panning.
        let cell = (
            ((left + x) / CLUSTER_CELL).floor() as i64,
            ((top + y) / CLUSTER_CELL).floor() as i64,
        );
        match cells.get(&cell) {
            Some(&at) => {
                let marker: &mut Marker = &mut layer.markers[at];
                let n = marker.count as f64;
                marker.x = (marker.x * n + x) / (n + 1.0);
                marker.y = (marker.y * n + y) / (n + 1.0);
                marker.count += 1;
                marker.level = marker.level.max(level);
            }
            None => {
                cells.insert(cell, layer.markers.len());
                layer.markers.push(single);
            }
        }
    }
    // Draw the most relevant last, on top.
    layer.markers.reverse();
    layer
}
/// Topmost marker under a click.
pub fn marker_at(markers: &[Marker], x: f64, y: f64) -> Option<&Marker> {
    markers
        .iter()
        .rev()
        .find(|m| (m.x - x).hypot(m.y - y) <= m.radius() + 4.0)
}

const MAX_TILE: usize = 512 * 1024;
const CACHE_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
fn valid_png(bytes: &[u8]) -> bool {
    bytes.len() >= 24
        && bytes.len() <= MAX_TILE
        && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && &bytes[12..16] == b"IHDR"
        && bytes[16..24] == [0, 0, 1, 0, 0, 0, 1, 0]
}
fn image_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut url = String::from("data:image/png;base64,");
    url.reserve(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut block = [0u8; 3];
        block[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes([0, block[0], block[1], block[2]]);
        for i in 0..4 {
            url.push(if i <= chunk.len() {
                char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize])
            } else {
                '='
            });
        }
    }
    url
}
/// OpenStreetMap tile usage policy: few parallel connections across every map.
const PARALLEL: usize = 4;
static DOWNLOADS: Semaphore = Semaphore::const_new(PARALLEL);

const DEFAULT_TILE_URL: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";

/// Validates and formats a tile URL template, rejecting non-HTTPS or malformed patterns.
pub(crate) fn format_tile_url(template: &str, (z, x, y): TileKey) -> crate::Result<String> {
    let trimmed = template.trim();
    if !trimmed.starts_with("https://")
        || trimmed.contains(char::is_whitespace)
        || trimmed.contains('@')
        || !trimmed.contains("{z}")
        || !trimmed.contains("{x}")
        || !trimmed.contains("{y}")
    {
        return Err(crate::invalid("Plantilla de mapa inválida"));
    }
    Ok(trimmed
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string()))
}

fn tile_url(key: TileKey) -> crate::Result<String> {
    match std::env::var("PROSPECT_TILE_URL") {
        Ok(custom) if !custom.trim().is_empty() => format_tile_url(&custom, key),
        _ => format_tile_url(DEFAULT_TILE_URL, key),
    }
}

fn client() -> crate::Result<reqwest::Client> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "ProspectIntelligence/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/AsperSTS/rust-prospect-intelligence-engine)"
        ))
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| crate::invalid("No se pudo iniciar el mapa"))?;
    Ok(CLIENT.get_or_init(|| client).clone())
}
fn cached(path: &Path, max_age: Option<Duration>) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_TILE as u64
        || max_age.is_some_and(|age| {
            meta.modified()
                .is_ok_and(|at| at.elapsed().unwrap_or_default() >= age)
        })
    {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    valid_png(&bytes).then(|| image_url(&bytes))
}
async fn download(client: &reqwest::Client, (z, x, y): TileKey) -> crate::Result<Vec<u8>> {
    let _slot = DOWNLOADS
        .acquire()
        .await
        .map_err(|_| crate::invalid("No se pudo iniciar el mapa"))?;
    let url = tile_url((z, x, y))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|_| crate::invalid("Mapa no disponible. Revisa tu conexión y vuelve a intentar."))?
        .error_for_status()
        .map_err(|_| crate::invalid("OpenStreetMap no está disponible en este momento."))?;
    let mut body = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|_| crate::invalid("No se pudo leer el mapa"))?;
        if bytes.len() + chunk.len() > MAX_TILE {
            return Err(crate::invalid("Imagen del mapa demasiado grande"));
        }
        bytes.extend_from_slice(&chunk);
    }
    if !valid_png(&bytes) {
        return Err(crate::invalid(
            "El servidor no devolvió una imagen válida del mapa",
        ));
    }
    Ok(bytes)
}
/// Fresh disk copy, else download; an older copy still serves when offline.
async fn tile_image(cache: &Path, key: TileKey) -> crate::Result<String> {
    let path = cache.join(format!("{}-{}-{}.png", key.0, key.1, key.2));
    if let Some(url) = cached(&path, Some(CACHE_AGE)) {
        return Ok(url);
    }
    let bytes = match download(&client()?, key).await {
        Ok(bytes) => bytes,
        Err(error) => return cached(&path, None).ok_or(error),
    };
    std::fs::create_dir_all(cache)?;
    // A completed valid tile only; temporary names avoid concurrent partial cache reads.
    let temporary = path.with_extension(format!("{}.tmp", crate::operation_id()));
    std::fs::write(&temporary, &bytes)?;
    if let Err(error) = std::fs::rename(&temporary, &path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(image_url(&bytes))
}
/// Delivers each tile as soon as it is ready.
pub async fn load_tiles(
    home: PathBuf,
    keys: Vec<TileKey>,
    mut deliver: impl FnMut(TileKey, crate::Result<String>),
) {
    let cache = home.join("map-cache");
    let mut images = stream::iter(keys)
        .map(|key| {
            let cache = cache.clone();
            async move { (key, tile_image(&cache, key).await) }
        })
        .buffer_unordered(PARALLEL);
    while let Some((key, image)) = images.next().await {
        deliver(key, image);
    }
}
pub async fn load_map(
    home: PathBuf,
    lat: f64,
    lon: f64,
    zoom: u8,
) -> crate::Result<Vec<(Tile, String)>> {
    let tiles = visible_tiles(lat, lon, zoom)?;
    let cache = home.join("map-cache");
    stream::iter(tiles)
        .map(|tile| {
            let cache = cache.clone();
            async move {
                let image = tile_image(&cache, tile.key()).await?;
                Ok((tile, image))
            }
        })
        .buffer_unordered(PARALLEL)
        .try_collect::<Vec<(Tile, String)>>()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tile_view_covers_selected_location_and_stays_bounded() {
        for zoom in 12..=18 {
            let tiles = visible_tiles(19.0433, -98.2019, zoom).unwrap();
            assert!((12..=20).contains(&tiles.len()));
            assert!(tiles.iter().any(|t| t.left <= 448.0
                && t.left + 256.0 > 448.0
                && t.top <= 320.0
                && t.top + 256.0 > 320.0));
            assert!(
                tiles
                    .iter()
                    .all(|t| t.x < 2u32.pow(u32::from(zoom)) && t.y < 2u32.pow(u32::from(zoom)))
            );
        }
    }
    #[test]
    fn invalid_coordinates_and_zoom_never_generate_network_requests() {
        for (lat, lon, z) in [
            (f64::NAN, 0.0, 15),
            (0.0, f64::INFINITY, 15),
            (90.0, 0.0, 15),
            (0.0, 181.0, 15),
            (19.0, -98.0, 20),
        ] {
            assert!(visible_tiles(lat, lon, z).is_err());
        }
        assert!(visible_tiles(0.0, 180.0, 15).is_ok());
        assert!(visible_tiles(85.05, -180.0, 12).is_ok());
        assert!(!valid_png(b"<html>error</html>"));
    }

    fn business(
        id: &str,
        lat: f64,
        lon: f64,
        fit: i64,
        phone: &str,
        has_site: bool,
    ) -> MapBusiness {
        MapBusiness {
            id: id.into(),
            lat,
            lon,
            fit,
            phone: phone.into(),
            has_site,
            ..Default::default()
        }
    }
    #[test]
    fn projection_screen_and_geography_are_inverse() {
        let view = Viewport::at(19.4326, -99.1332, 13).sized(1000.0, 700.0);
        let (x, y) = view.to_screen(view.lat, view.lon);
        assert!((x - 500.0).abs() < 1e-6 && (y - 350.0).abs() < 1e-6);
        let (lat, lon) = view.to_geo(123.0, 456.0);
        let (x, y) = view.to_screen(lat, lon);
        assert!((x - 123.0).abs() < 1e-6 && (y - 456.0).abs() < 1e-6);
        let (wx, wy) = project(-33.4, 151.2, 9);
        let (lat, lon) = unproject(wx, wy, 9);
        assert!((lat + 33.4).abs() < 1e-9 && (lon - 151.2).abs() < 1e-9);
    }
    #[test]
    fn panning_and_zooming_keep_the_anchor_under_the_pointer() {
        let view = Viewport::at(20.6736, -103.344, 12).sized(800.0, 600.0);
        let moved = view.panned(50.0, -20.0);
        let (x, y) = moved.to_screen(view.lat, view.lon);
        assert!((x - 450.0).abs() < 1e-6 && (y - 280.0).abs() < 1e-6);
        let anchor = view.to_geo(100.0, 500.0);
        for zoom in [5, 13, 18] {
            let (x, y) = view
                .zoomed(zoom, 100.0, 500.0)
                .to_screen(anchor.0, anchor.1);
            assert!((x - 100.0).abs() < 1e-5 && (y - 500.0).abs() < 1e-5);
        }
        assert_eq!(view.zoomed(2, 0.0, 0.0).zoom, MIN_ZOOM);
        assert_eq!(view.zoomed(30, 0.0, 0.0).zoom, MAX_ZOOM);
    }
    #[test]
    fn responsive_views_request_only_covering_tiles_at_every_zoom() {
        for zoom in MIN_ZOOM..=MAX_ZOOM {
            let view = Viewport::at(19.4, -99.1, zoom).sized(1280.0, 720.0);
            let tiles = view.tiles().unwrap();
            assert!((15..=28).contains(&tiles.len()), "{zoom}: {}", tiles.len());
            assert!(tiles.iter().all(|t| t.left < 1280.0
                && t.left + 256.0 > 0.0
                && t.top < 720.0
                && t.top + 256.0 > 0.0));
        }
        assert!(Viewport::at(19.4, -99.1, 12).tiles().unwrap().is_empty());
        let huge = Viewport::at(19.4, -99.1, 12).sized(f64::INFINITY, 1e9);
        assert_eq!((huge.width, huge.height), (0.0, MAX_VIEW));
        assert!(visible_tiles(19.0, -98.0, 4).is_err());
    }
    #[test]
    fn haversine_matches_known_distances() {
        let cdmx = MEXICO_CITY;
        let guadalajara = (20.6597, -103.3496);
        assert!((haversine_km(cdmx, guadalajara) - 461.0).abs() < 5.0);
        assert!(haversine_km(cdmx, cdmx) < 1e-9);
        assert!((haversine_km((0.0, 0.0), (0.0, 1.0)) - 111.195).abs() < 0.01);
    }
    #[test]
    fn nearby_filters_by_radius_and_attributes_and_sorts_by_distance() {
        let list = [
            business("far", 19.52, -99.13, 90, "5512345678", false),
            business("near", 19.434, -99.133, 50, "", true),
            business("mid", 19.45, -99.133, 80, "5512345678", false),
        ];
        let origin = Some(MEXICO_CITY);
        let all = NearbyFilter::default();
        let ids = |origin, filter: NearbyFilter| {
            nearby(&list, origin, &filter)
                .into_iter()
                .map(|(i, _)| list[i].id.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(origin, all), ["near", "mid", "far"]);
        assert_eq!(ids(None, all), ["far", "near", "mid"]);
        let close = NearbyFilter {
            radius_km: Some(3.0),
            ..all
        };
        assert_eq!(ids(origin, close), ["near", "mid"]);
        let strict = NearbyFilter {
            reachable: true,
            without_site: true,
            min_fit: 85,
            ..all
        };
        assert_eq!(ids(origin, strict), ["far"]);
    }
    #[test]
    fn markers_are_capped_clustered_and_clickable() {
        let list = (0..400)
            .map(|i| {
                business(
                    &i.to_string(),
                    19.4326 + f64::from(i % 20) * 0.001,
                    -99.1332 + f64::from(i / 20) * 0.001,
                    if i == 0 { 90 } else { 10 },
                    "",
                    false,
                )
            })
            .collect::<Vec<_>>();
        let filter = NearbyFilter::default();
        let street = Viewport::at(19.442, -99.124, 17).sized(2000.0, 2000.0);
        let layer = markers(&list, &street, &filter, 300);
        assert_eq!(
            (layer.in_view, layer.shown, layer.markers.len()),
            (400, 300, 300)
        );
        let top = layer.markers.last().unwrap();
        assert_eq!(top.index, 0);
        assert_eq!(marker_at(&layer.markers, top.x, top.y).unwrap().index, 0);
        assert!(marker_at(&layer.markers, -500.0, -500.0).is_none());
        let city = Viewport::at(19.442, -99.124, 11).sized(800.0, 600.0);
        let layer = markers(&list, &city, &filter, 300);
        assert!(layer.markers.len() < 20);
        assert_eq!(layer.markers.iter().map(|m| m.count).sum::<usize>(), 300);
        assert!(layer.markers.iter().any(|m| m.level == FitLevel::High));
    }
    #[test]
    fn initial_view_prefers_user_then_businesses_then_mexico_city() {
        let list = [
            business("a", 20.0, -100.0, 0, "", false),
            business("b", 22.0, -102.0, 0, "", false),
        ];
        let view = initial_view(Some((25.0, -100.3)), &list);
        assert_eq!((view.lat, view.lon, view.zoom), (25.0, -100.3, 14));
        let view = initial_view(None, &list);
        assert_eq!((view.lat, view.lon), (21.0, -101.0));
        let view = initial_view(None, &[]);
        assert_eq!((view.lat, view.lon), MEXICO_CITY);
        let view = view.sized(800.0, 600.0);
        assert!(view.zoom_for_radius(view.lat, 1.0) > view.zoom_for_radius(view.lat, 25.0));
    }
    #[test]
    fn only_located_records_reach_the_map() {
        let mut p = Prospect {
            id: "1".into(),
            telefono: "55 1234 5678".into(),
            ..Default::default()
        };
        assert!(MapBusiness::from_prospect(&p).is_none());
        p.latitud = Some(0.0);
        p.longitud = Some(0.0);
        assert!(MapBusiness::from_prospect(&p).is_none());
        p.latitud = Some(19.4);
        p.longitud = Some(-99.1);
        let b = MapBusiness::from_prospect(&p).unwrap();
        assert_eq!(
            (b.phone.as_str(), b.whatsapp.as_str()),
            ("5512345678", "5512345678")
        );
        assert!(b.reachable() && !b.has_site);
    }
    #[tokio::test]
    async fn located_businesses_come_from_the_local_base_without_network() {
        let temp = tempfile::tempdir().unwrap();
        let db = Db::open(crate::AppPaths::at(temp.path()).unwrap()).unwrap();
        let record = |id: &str, lat: Option<f64>| Prospect {
            id: id.into(),
            nombre: format!("Negocio {id}"),
            latitud: lat,
            longitud: lat.map(|_| -99.1),
            ..Default::default()
        };
        db.import_records(vec![record("1", Some(19.4)), record("2", None)])
            .await
            .unwrap();
        let found = db.map_businesses(Profile::MiOferta).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Negocio 1");
    }
    #[tokio::test]
    async fn cached_tiles_are_served_from_disk() {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("map-cache");
        std::fs::create_dir_all(&cache).unwrap();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&[0, 0, 1, 0, 0, 0, 1, 0]);
        std::fs::write(cache.join("12-1-2.png"), &png).unwrap();
        let mut got = Vec::new();
        load_tiles(temp.path().to_owned(), vec![(12, 1, 2)], |key, image| {
            got.push((key, image.unwrap()));
        })
        .await;
        assert_eq!(got.len(), 1);
        assert!(got[0].1.starts_with("data:image/png;base64,iVBORw0KGgo"));
        assert_eq!(image_url(b"Ma"), "data:image/png;base64,TWE=");
        assert_eq!(image_url(b"M"), "data:image/png;base64,TQ==");
    }
    #[test]
    fn validates_and_formats_tile_url_templates() {
        assert_eq!(
            format_tile_url(DEFAULT_TILE_URL, (12, 1, 2)).unwrap(),
            "https://tile.openstreetmap.org/12/1/2.png"
        );
        assert!(format_tile_url("http://insecure/{z}/{x}/{y}.png", (1, 0, 0)).is_err());
        assert!(format_tile_url("https://user@host/{z}/{x}/{y}.png", (1, 0, 0)).is_err());
        assert!(format_tile_url("https://missing-placeholders/{z}/{x}.png", (1, 0, 0)).is_err());
    }
}
