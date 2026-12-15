//! Popular SCIAN (México) codes for the "Mi oferta" giro picker.
//! Codes are rama (4 digits) or clase (6 digits); any 2–6 digit code can also be typed directly.

pub struct GiroPreset {
    pub code: &'static str,
    pub name: &'static str,
    /// Extra search words (lowercase, no accents).
    pub keywords: &'static str,
}

const fn g(code: &'static str, name: &'static str, keywords: &'static str) -> GiroPreset {
    GiroPreset {
        code,
        name,
        keywords,
    }
}

pub const PRESETS: &[GiroPreset] = &[
    g(
        "6212",
        "Consultorios dentales",
        "dentista dental odontologo",
    ),
    g("6211", "Consultorios médicos", "doctor medico clinica"),
    g(
        "6213",
        "Otros consultorios de salud",
        "psicologo nutriologo fisioterapia optometrista",
    ),
    g(
        "6215",
        "Laboratorios médicos y de diagnóstico",
        "laboratorio analisis rayos x",
    ),
    g(
        "541941",
        "Veterinarias para mascotas",
        "veterinario mascotas perros gatos",
    ),
    g(
        "7225",
        "Restaurantes y servicios de alimentos",
        "restaurante comida cafeteria taqueria fonda",
    ),
    g("7224", "Bares y centros nocturnos", "bar cantina antro"),
    g("7211", "Hoteles y moteles", "hotel motel hospedaje"),
    g(
        "8121",
        "Salones de belleza y estéticas",
        "estetica salon belleza barberia peluqueria spa",
    ),
    g("713943", "Gimnasios", "gimnasio gym fitness"),
    g(
        "8111",
        "Talleres mecánicos de autos",
        "taller mecanico automotriz hojalateria",
    ),
    g(
        "8112",
        "Reparación de equipo electrónico",
        "reparacion celulares computadoras electronica",
    ),
    g(
        "5411",
        "Despachos legales",
        "abogado legal notaria juridico",
    ),
    g(
        "5412",
        "Contadores y despachos contables",
        "contador contabilidad fiscal auditoria",
    ),
    g(
        "5413",
        "Arquitectura e ingeniería",
        "arquitecto ingenieria diseno",
    ),
    g(
        "5418",
        "Agencias de publicidad",
        "publicidad marketing agencia",
    ),
    g(
        "5312",
        "Inmobiliarias",
        "inmobiliaria bienes raices corredor",
    ),
    g("5615", "Agencias de viajes", "viajes turismo agencia"),
    g(
        "6111",
        "Escuelas (básica, media)",
        "escuela colegio primaria secundaria preparatoria",
    ),
    g(
        "6116",
        "Otros servicios educativos",
        "idiomas academia cursos clases",
    ),
    g(
        "4611",
        "Abarrotes y alimentos (menudeo)",
        "abarrotes tienda miscelanea",
    ),
    g("4641", "Farmacias y artículos de salud", "farmacia botica"),
    g(
        "4632",
        "Tiendas de ropa y accesorios",
        "ropa boutique moda zapateria",
    ),
    g("4661", "Mueblerías", "muebles muebleria"),
    g("4671", "Ferreterías y tlapalerías", "ferreteria tlapaleria"),
    g(
        "4681",
        "Agencias de autos",
        "autos agencia automotriz concesionaria",
    ),
    g(
        "3118",
        "Panaderías y tortillerías",
        "panaderia tortilleria pasteleria",
    ),
    g(
        "4311",
        "Mayoristas de abarrotes y alimentos",
        "mayoreo distribuidor alimentos",
    ),
    g(
        "2361",
        "Construcción residencial",
        "constructora construccion vivienda",
    ),
    g("4841", "Transporte de carga", "fletes carga transporte"),
    g("4931", "Almacenes y bodegas", "almacen bodega"),
    g(
        "332",
        "Productos metálicos",
        "metalmecanica herreria estructuras",
    ),
    g("3363", "Autopartes", "autopartes automotriz"),
];

/// Lowercase without Spanish accents, for tolerant name matching.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Presets matching every word of `text` (name, keywords or code prefix).
pub fn search(text: &str) -> Vec<&'static GiroPreset> {
    let words = fold(text)
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    PRESETS
        .iter()
        .filter(|p| {
            let hay = format!("{} {} {}", fold(p.name), p.keywords, p.code);
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// SCIAN 2018 sectors (official names, shortened). `codes` are the DENUE sector codes.
pub struct Sector {
    pub id: &'static str,
    pub name: &'static str,
    pub codes: &'static [&'static str],
}

const fn sector(id: &'static str, name: &'static str, codes: &'static [&'static str]) -> Sector {
    Sector { id, name, codes }
}

pub const SECTORS: &[Sector] = &[
    sector("46", "Comercio al por menor (tiendas)", &["46"]),
    sector("72", "Restaurantes, hoteles y alimentos", &["72"]),
    sector("62", "Salud y asistencia social", &["62"]),
    sector(
        "81",
        "Otros servicios (talleres, estéticas, reparación)",
        &["81"],
    ),
    sector(
        "54",
        "Servicios profesionales, científicos y técnicos",
        &["54"],
    ),
    sector("61", "Servicios educativos", &["61"]),
    sector("71", "Esparcimiento, cultura y deporte", &["71"]),
    sector("53", "Inmobiliarios y de alquiler", &["53"]),
    sector("56", "Apoyo a los negocios y manejo de residuos", &["56"]),
    sector("43", "Comercio al por mayor (distribuidores)", &["43"]),
    sector("31-33", "Industrias manufactureras", &["31", "32", "33"]),
    sector("23", "Construcción", &["23"]),
    sector(
        "48-49",
        "Transportes, correos y almacenamiento",
        &["48", "49"],
    ),
    sector("51", "Información en medios masivos", &["51"]),
    sector("52", "Servicios financieros y de seguros", &["52"]),
    sector("11", "Agricultura, ganadería, pesca y forestal", &["11"]),
    sector("21", "Minería", &["21"]),
    sector("22", "Electricidad, agua y gas", &["22"]),
];

/// Every top-level 2-digit sector code across all sectors (for "Select all" actions).
pub fn all_sector_codes() -> Vec<&'static str> {
    SECTORS
        .iter()
        .flat_map(|s| s.codes.iter().copied())
        .collect()
}

/// Sector id ("31-33", "62"…) that a 2–6 digit code belongs to.
pub fn sector_of(code: &str) -> Option<&'static Sector> {
    let two = code.get(..2)?;
    SECTORS.iter().find(|s| s.codes.contains(&two))
}

/// Popular giros inside a sector, for multi-select lists.
pub fn presets_in(sector_id: &str) -> Vec<&'static GiroPreset> {
    PRESETS
        .iter()
        .filter(|p| sector_of(p.code).is_some_and(|s| s.id == sector_id))
        .collect()
}

/// Display name for a code: the preset name, a whole-sector name, or "Giro <code>".
pub fn name(code: &str) -> String {
    if let Some(p) = PRESETS.iter().find(|p| p.code == code) {
        return p.name.to_owned();
    }
    if code.len() == 2
        && let Some(s) = sector_of(code)
    {
        return format!("{} (todo el sector)", s.name);
    }
    if let Some(s) = sector_of(code) {
        return s.name.to_owned();
    }
    format!("Giro {code}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_accents_and_case() {
        assert_eq!(search("Dentista")[0].code, "6212");
        assert!(search("estética").iter().any(|p| p.code == "8121"));
        assert!(search("zzz").is_empty());
    }

    #[test]
    fn every_preset_belongs_to_a_sector() {
        for p in PRESETS {
            assert!(sector_of(p.code).is_some(), "{}", p.code);
        }
        assert!(presets_in("62").iter().any(|p| p.code == "6212"));
        assert!(presets_in("31-33").iter().any(|p| p.code == "3363"));
        assert!(name("62").contains("todo el sector"));
    }

    #[test]
    fn preset_codes_are_valid_denue_segments() {
        for p in PRESETS {
            assert!(crate::updates::split_scian(p.code).is_ok(), "{}", p.code);
        }
    }
}
