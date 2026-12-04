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

fn fold(s: &str) -> String {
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

/// Display name for a code: the preset name, or the code itself.
pub fn name(code: &str) -> String {
    PRESETS
        .iter()
        .find(|p| p.code == code)
        .map(|p| p.name.to_owned())
        .unwrap_or_else(|| format!("SCIAN {code}"))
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
    fn preset_codes_are_valid_denue_segments() {
        for p in PRESETS {
            assert!(crate::updates::split_scian(p.code).is_ok(), "{}", p.code);
        }
    }
}
