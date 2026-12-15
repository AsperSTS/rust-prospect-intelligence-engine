//! One icon and one colour per kind of business, so a list can be scanned by eye.
use super::*;
use prospect_core::catalog;

pub(super) struct GiroIcon {
    pub label: &'static str,
    pub color: &'static str,
    svg: &'static str,
}

macro_rules! svg {
    ($body:literal) => {
        concat!(
            r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}

const fn icon(label: &'static str, color: &'static str, svg: &'static str) -> GiroIcon {
    GiroIcon { label, color, svg }
}

const FOOD: GiroIcon = icon(
    "Restaurantes y comida",
    "#c2562b",
    svg!(r#"<path d="M4 2v5a1.5 1.5 0 0 0 3 0V2M5.5 2v12M11.5 14V2c-1.5 1-2 3-2 5.5h2"/>"#),
);
const LODGING: GiroIcon = icon(
    "Hospedaje",
    "#8b5e83",
    svg!(
        r#"<path d="M2 12V4M2 9h12v3M14 9V7a2 2 0 0 0-2-2H7v4"/><circle cx="4.5" cy="7" r="1.2"/>"#
    ),
);
const GROCERY: GiroIcon = icon(
    "Abarrotes y alimentos",
    "#b9781a",
    svg!(r#"<path d="M2 6h12l-1.2 7H3.2ZM5 6l2-3.5M11 6 9 2.5"/>"#),
);
const SUPERMARKET: GiroIcon = icon(
    "Autoservicio",
    "#b9781a",
    svg!(
        r#"<path d="M1.5 2.5h2l1.5 7h7l1.5-5H4.5"/><circle cx="6" cy="13" r="1"/><circle cx="11.5" cy="13" r="1"/>"#
    ),
);
const CLOTHES: GiroIcon = icon(
    "Ropa y calzado",
    "#b0407a",
    svg!(
        r#"<path d="m5.5 2-3.5 2.5 1.5 2.5L5 6.2V14h6V6.2L12.5 7 14 4.5 10.5 2a2.5 2.5 0 0 1-5 0Z"/>"#
    ),
);
const PHARMACY: GiroIcon = icon(
    "Farmacia y salud",
    "#1f8a5b",
    svg!(r#"<path d="M6 2h4v4h4v4h-4v4H6v-4H2V6h4Z"/>"#),
);
const STATIONERY: GiroIcon = icon(
    "Papelería y libros",
    "#a05a2c",
    svg!(r#"<path d="M3 2.5h8a2 2 0 0 1 2 2V14H5a2 2 0 0 1-2-2ZM3 12a2 2 0 0 1 2-2h8"/>"#),
);
const HOME: GiroIcon = icon(
    "Hogar y muebles",
    "#6b7a2a",
    svg!(
        r#"<path d="M3 7V5a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v2M2 8a1.2 1.2 0 0 1 2 .8V10h8V8.8A1.2 1.2 0 0 1 14 8v4H2ZM4 12v1.5M12 12v1.5"/>"#
    ),
);
const HARDWARE: GiroIcon = icon(
    "Ferretería y herramientas",
    "#5b6670",
    svg!(
        r#"<path d="M10.5 2a3.5 3.5 0 0 0-3.3 4.7L2.5 11.4a1.4 1.4 0 0 0 2 2l4.7-4.7A3.5 3.5 0 0 0 14 5.5l-2 2-2-.5-.5-2 2-2a3.5 3.5 0 0 0-1-.5Z"/>"#
    ),
);
const CAR: GiroIcon = icon(
    "Autos y combustible",
    "#5b6670",
    svg!(r#"<path d="M2 10V8l1.5-3.5h9L14 8v2M2 10h12v2.5H2ZM4 12.5V14M12 12.5V14"/>"#),
);
const STORE: GiroIcon = icon(
    "Tienda",
    "#b9781a",
    svg!(
        r#"<path d="M2 6 3 2.5h10L14 6M2 6a2 2 0 0 0 4 0 2 2 0 0 0 4 0 2 2 0 0 0 4 0M3 8.5V14h10V8.5M6.5 14v-3.5h3V14"/>"#
    ),
);
const HEALTH: GiroIcon = icon(
    "Salud",
    "#1f8a5b",
    svg!(
        r#"<path d="M8 13.5S2 10 2 6a3 3 0 0 1 6-1 3 3 0 0 1 6 1c0 4-6 7.5-6 7.5ZM4.5 8h2l1-2 1.5 3.5 1-1.5h1.5"/>"#
    ),
);
const DENTAL: GiroIcon = icon(
    "Dentistas",
    "#1f8a5b",
    svg!(
        r#"<path d="M4.5 2.5C3 2.5 2 4 2.5 6c.4 1.7 1 2.3 1.2 4 .2 1.6.5 3.5 1.6 3.5 1 0 1-2.5 2.7-2.5s1.7 2.5 2.7 2.5c1.1 0 1.4-1.9 1.6-3.5.2-1.7.8-2.3 1.2-4 .5-2-.5-3.5-2-3.5-1.3 0-2 .7-3.5.7s-2.2-.7-3.5-.7Z"/>"#
    ),
);
const VET: GiroIcon = icon(
    "Veterinarias",
    "#4d8a2a",
    svg!(
        r#"<circle cx="4" cy="7" r="1.3"/><circle cx="6.5" cy="4" r="1.3"/><circle cx="9.5" cy="4" r="1.3"/><circle cx="12" cy="7" r="1.3"/><path d="M8 8.5c-2.2 0-4 2-4 3.7 0 1.3 1.2 1.6 2.3 1.2.6-.2 1-.4 1.7-.4s1.1.2 1.7.4c1.1.4 2.3.1 2.3-1.2 0-1.7-1.8-3.7-4-3.7Z"/>"#
    ),
);
const REPAIR: GiroIcon = icon(
    "Talleres y reparación",
    "#5b6670",
    svg!(
        r#"<path d="M10.5 2a3.5 3.5 0 0 0-3.3 4.7L2.5 11.4a1.4 1.4 0 0 0 2 2l4.7-4.7A3.5 3.5 0 0 0 14 5.5l-2 2-2-.5-.5-2 2-2a3.5 3.5 0 0 0-1-.5Z"/>"#
    ),
);
const BEAUTY: GiroIcon = icon(
    "Estéticas y cuidado personal",
    "#b0407a",
    svg!(
        r#"<circle cx="4" cy="12" r="1.8"/><circle cx="4" cy="4" r="1.8"/><path d="M5.4 5.2 14 12M5.4 10.8 14 4"/>"#
    ),
);
const GROUPS: GiroIcon = icon(
    "Asociaciones",
    "#3a4a5c",
    svg!(
        r#"<circle cx="6" cy="5.5" r="2.2"/><path d="M2 13.5c0-2.3 1.8-4 4-4s4 1.7 4 4M10.5 3.6a2.2 2.2 0 0 1 0 4M12 9.8c1.2.6 2 1.8 2 3.7"/>"#
    ),
);
const OFFICE: GiroIcon = icon(
    "Servicios profesionales",
    "#3a4a5c",
    svg!(
        r#"<rect x="2" y="5" width="12" height="8.5" rx="1.5"/><path d="M6 5V3.5A1.5 1.5 0 0 1 7.5 2h1A1.5 1.5 0 0 1 10 3.5V5M2 9h12"/>"#
    ),
);
const LAW: GiroIcon = icon(
    "Despachos jurídicos",
    "#3a4a5c",
    svg!(
        r#"<path d="M8 2v12M4.5 14h7M3 4.5h10M3 4.5l-1.5 4a2 2 0 0 0 3 0ZM13 4.5l-1.5 4a2 2 0 0 0 3 0Z"/>"#
    ),
);
const ACCOUNTING: GiroIcon = icon(
    "Contabilidad",
    "#3a4a5c",
    svg!(
        r#"<rect x="3" y="2" width="10" height="12" rx="1.5"/><path d="M5.5 5h5M5.5 8h1M8 8h1M5.5 11h1M8 11h1"/>"#
    ),
);
const ENGINEERING: GiroIcon = icon(
    "Arquitectura e ingeniería",
    "#3a4a5c",
    svg!(r#"<path d="m2 11 9-9 3 3-9 9ZM5 8l1.5 1.5M7 6l1.5 1.5M9 4l1.5 1.5"/>"#),
);
const SOFTWARE: GiroIcon = icon(
    "Sistemas y cómputo",
    "#3a4a5c",
    svg!(r#"<path d="m5.5 4.5-3.5 3.5 3.5 3.5M10.5 4.5 14 8l-3.5 3.5"/>"#),
);
const ADS: GiroIcon = icon(
    "Publicidad",
    "#b0407a",
    svg!(r#"<path d="M2.5 6.5v3h2.5l5 3.5V3L5 6.5ZM12.5 6a2.5 2.5 0 0 1 0 4"/>"#),
);
const SCHOOL: GiroIcon = icon(
    "Educación",
    "#2a7f86",
    svg!(r#"<path d="M1.5 6 8 3l6.5 3L8 9ZM4 7.5v3.2c0 1 1.8 2 4 2s4-1 4-2V7.5M14.5 6v4"/>"#),
);
const GYM: GiroIcon = icon(
    "Deporte y gimnasios",
    "#a05a2c",
    svg!(r#"<path d="M2.5 6v4M5 4.5v7M11 4.5v7M13.5 6v4M5 8h6"/>"#),
);
const LEISURE: GiroIcon = icon(
    "Esparcimiento y cultura",
    "#a05a2c",
    svg!(r#"<path d="M2 5.5a1.5 1.5 0 0 0 0 3v2.5h12V8.5a1.5 1.5 0 0 0 0-3V3H2ZM6 3v8M10 3v8"/>"#),
);
const REAL_ESTATE: GiroIcon = icon(
    "Inmobiliarias",
    "#6b7a2a",
    svg!(r#"<path d="M2 8 8 2.5 14 8M3.5 7v6.5h9V7M6.5 13.5V9.5h3v4"/>"#),
);
const SUPPORT: GiroIcon = icon(
    "Apoyo a negocios",
    "#5b6670",
    svg!(
        r#"<rect x="3.5" y="3" width="9" height="11" rx="1.5"/><path d="M6 3V2h4v1M5.5 7h5M5.5 10h3"/>"#
    ),
);
const WHOLESALE: GiroIcon = icon(
    "Mayoreo",
    "#7a5c3a",
    svg!(r#"<path d="M2.5 5 8 2.5 13.5 5v6L8 13.5 2.5 11ZM2.5 5 8 7.5 13.5 5M8 7.5v6"/>"#),
);
const FACTORY: GiroIcon = icon(
    "Industria",
    "#5b6670",
    svg!(r#"<path d="M2 13.5V7l4 2V7l4 2V4h2.5v9.5ZM2 13.5h12"/>"#),
);
const BUILD: GiroIcon = icon(
    "Construcción",
    "#9a6a1d",
    svg!(r#"<path d="M2 4h12v3H2ZM2 7h5v3H2ZM7 7h7v3H7ZM2 10h12v3H2Z"/>"#),
);
const TRANSPORT: GiroIcon = icon(
    "Transporte",
    "#7a5c3a",
    svg!(
        r#"<path d="M1.5 4h8v7h-8ZM9.5 6.5H12l2 2.2V11H9.5"/><circle cx="4.5" cy="12" r="1.3"/><circle cx="11.5" cy="12" r="1.3"/>"#
    ),
);
const MEDIA: GiroIcon = icon(
    "Medios",
    "#b0407a",
    svg!(
        r#"<circle cx="8" cy="8" r="1.4"/><path d="M5 5a4.2 4.2 0 0 0 0 6M11 5a4.2 4.2 0 0 1 0 6M3 3a7 7 0 0 0 0 10M13 3a7 7 0 0 1 0 10"/>"#
    ),
);
const FINANCE: GiroIcon = icon(
    "Finanzas y seguros",
    "#1f6f4a",
    svg!(r#"<path d="M2 6.5 8 3l6 3.5ZM3.5 7v5M6.5 7v5M9.5 7v5M12.5 7v5M2 13.5h12"/>"#),
);
const FARM: GiroIcon = icon(
    "Campo y ganadería",
    "#4d8a2a",
    svg!(
        r#"<path d="M8 14V8M8 8C8 5.5 6 4 3 4c0 3 1.5 4.5 5 4ZM8 10c0-2.2 1.7-3.5 5-3.5 0 2.7-1.6 3.8-5 3.5Z"/>"#
    ),
);
const MINING: GiroIcon = icon(
    "Minería",
    "#7a5c3a",
    svg!(r#"<path d="m1.5 13 4.5-8 3 4.5 1.5-2 4 5.5Z"/>"#),
);
const UTILITIES: GiroIcon = icon(
    "Energía y agua",
    "#b9781a",
    svg!(r#"<path d="M9 1.5 3.5 9H8l-1 5.5L12.5 7H8Z"/>"#),
);
const OTHER: GiroIcon = icon(
    "Negocio",
    "#6b747c",
    svg!(
        r#"<path d="M8 14.5s4.5-4.2 4.5-7.7a4.5 4.5 0 0 0-9 0c0 3.5 4.5 7.7 4.5 7.7Z"/><circle cx="8" cy="6.8" r="1.6"/>"#
    ),
);

/// Longest matching code prefix wins: the SCIAN class, then subsector, then sector.
const BY_CODE: &[(&str, &GiroIcon)] = &[
    ("541941", &VET),
    ("6212", &DENTAL),
    ("5411", &LAW),
    ("5412", &ACCOUNTING),
    ("5413", &ENGINEERING),
    ("5415", &SOFTWARE),
    ("5418", &ADS),
    ("7139", &GYM),
    ("8121", &BEAUTY),
    ("721", &LODGING),
    ("722", &FOOD),
    ("461", &GROCERY),
    ("462", &SUPERMARKET),
    ("463", &CLOTHES),
    ("464", &PHARMACY),
    ("465", &STATIONERY),
    ("466", &HOME),
    ("467", &HARDWARE),
    ("468", &CAR),
    ("811", &REPAIR),
    ("812", &BEAUTY),
    ("813", &GROUPS),
    ("46", &STORE),
    ("72", &FOOD),
    ("62", &HEALTH),
    ("81", &REPAIR),
    ("54", &OFFICE),
    ("61", &SCHOOL),
    ("71", &LEISURE),
    ("53", &REAL_ESTATE),
    ("56", &SUPPORT),
    ("43", &WHOLESALE),
    ("31", &FACTORY),
    ("32", &FACTORY),
    ("33", &FACTORY),
    ("23", &BUILD),
    ("48", &TRANSPORT),
    ("49", &TRANSPORT),
    ("51", &MEDIA),
    ("52", &FINANCE),
    ("11", &FARM),
    ("21", &MINING),
    ("22", &UTILITIES),
];

/// `clase_id` is the SCIAN class when known; otherwise the sector name shown as the giro.
pub(super) fn of(clase_id: &str, giro: &str) -> &'static GiroIcon {
    let code = if clase_id.len() >= 2 {
        clase_id.to_owned()
    } else {
        let wanted = catalog::fold(giro);
        catalog::SECTORS
            .iter()
            .find(|s| catalog::fold(s.name) == wanted)
            .and_then(|s| s.codes.first())
            .map(|c| (*c).to_owned())
            .unwrap_or_default()
    };
    BY_CODE
        .iter()
        .find(|(prefix, _)| code.starts_with(prefix))
        .map_or(&OTHER, |(_, icon)| icon)
}

/// A coloured tile with the icon of this business's giro.
#[component]
pub(super) fn GiroTile(clase_id: String, giro: String) -> Element {
    let g = of(&clase_id, &giro);
    rsx! {
        span {
            class: "gi",
            title: "{g.label}",
            style: "color:{g.color};background:{g.color}1f",
            dangerous_inner_html: g.svg,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_code_picks_the_most_specific_icon() {
        assert_eq!(of("722514", "").label, "Restaurantes y comida");
        assert_eq!(of("621111", "").label, "Salud");
        assert_eq!(of("621111", "").color, "#1f8a5b");
        assert_eq!(of("621211", "").label, "Dentistas");
        assert_eq!(of("541941", "").label, "Veterinarias");
        assert_eq!(of("812110", "").label, "Estéticas y cuidado personal");
    }

    #[test]
    fn sector_name_is_used_when_the_class_is_missing() {
        assert_eq!(
            of("", "Restaurantes, hoteles y alimentos").label,
            "Restaurantes y comida"
        );
        assert_eq!(of("", "Giro desconocido").label, "Negocio");
    }

    #[test]
    fn every_sector_has_its_own_icon() {
        for sector in catalog::SECTORS {
            assert_ne!(of(sector.codes[0], "").label, "Negocio", "{}", sector.name);
        }
    }
}
