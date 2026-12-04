use chrono::NaiveDate;
use prospect_core::{
    Group, Profile, Prospect,
    rules::{self, Offer},
};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
}

fn group() -> Group {
    Group {
        group_key: String::new(),
        possible_chain: 0,
        possible_chain_count: 0,
        group_reason: String::new(),
    }
}

fn dentist() -> Prospect {
    Prospect {
        id: "1".into(),
        nombre: "Clínica Dental Sonrisa Feliz".into(),
        clase_id: "621211".into(),
        clase_actividad: "Consultorios dentales del sector privado".into(),
        estrato: "0 a 5 personas".into(),
        municipio: "Puebla".into(),
        telefono: "2221234567".into(),
        fecha_alta: "2025-03".into(),
        estado: "nuevo".into(),
        ..Default::default()
    }
}

fn offer() -> Offer {
    Offer {
        text: "páginas web para consultorios".into(),
        giros: vec!["6212".into()],
        municipios: vec!["Puebla".into()],
        sizes: vec!["1".into(), "2".into()],
        signals: "digital".into(),
        threshold: 40,
        maturity: "new".into(),
        web: "without_web".into(),
        channel: "phone".into(),
        structure: "independent".into(),
        user_location: None,
        radius_km: 10.0,
    }
}

fn analyze(p: &Prospect, o: &Offer) -> prospect_core::Analysis {
    rules::analyze_with(p, &[], group(), false, today(), Profile::MiOferta, o)
}

#[test]
fn chosen_small_dentist_scores_high_and_is_contactable() {
    let a = analyze(&dentist(), &offer());
    // MCDA exact sum: giro 22 + estrato 16 + web 16 + canal 14 + madurez 12 + zona 12 + estructura 8 = 100
    assert_eq!(a.fit_score, 100);
    assert_eq!(a.fit_breakdown.iter().map(|i| i.maximum).sum::<i64>(), 100);
    assert_eq!(a.giro, "Consultorios dentales");
    assert_ne!(a.action.action, "skip", "{:?}", a.action);
    assert!(a.hypothesis_text.contains("páginas web para consultorios"));
}

#[test]
fn giro_not_chosen_never_passes_45() {
    let mut p = dentist();
    p.clase_id = "722511".into();
    p.clase_actividad = "Restaurantes con servicio de preparación de alimentos a la carta".into();
    let a = analyze(&p, &offer());
    assert!(a.fit_score <= 45, "fit {}", a.fit_score);
}

#[test]
fn reviewing_a_record_does_not_change_fit() {
    let mut p = dentist();
    let before = analyze(&p, &offer()).fit_score;
    p.estado = "revisado".into();
    assert_eq!(analyze(&p, &offer()).fit_score, before);
}

#[test]
fn size_neighbour_and_zone_rules() {
    let mut p = dentist();
    p.estrato = "11 a 30 personas".into();
    p.municipio = "Cholula".into();
    let a = analyze(&p, &offer());
    let pts = |k: &str| {
        a.fit_breakdown
            .iter()
            .find(|i| i.clave == k)
            .map(|i| i.pts)
            .unwrap()
    };
    assert_eq!(pts("estrato"), 8);
    assert_eq!(pts("zona"), 0);
}

#[test]
fn digital_pack_rewards_missing_web_basics() {
    let mut o = offer();
    o.web = "any".into();
    let mut p = dentist();
    p.sitio = "https://dental.mx".into();
    p.whatsapp = "2221234567".into();
    p.correo_web = "hola@dental.mx".into();
    let complete = analyze(&p, &o);
    p.sitio = "http://dental.mx".into();
    p.whatsapp.clear();
    let weak = analyze(&p, &o);
    assert_eq!(weak.fit_score - complete.fit_score, 12);
}

#[test]
fn gravity_decay_and_icp_dimensions_discriminate_leads() {
    assert!((rules::gravity_decay(0.0, 10.0) - 1.0).abs() < 1e-9);
    assert!((rules::gravity_decay(10.0, 10.0) - 0.5).abs() < 1e-9);
    assert!((rules::gravity_decay(20.0, 10.0) - 0.2).abs() < 1e-9);

    let mut o = offer();
    o.user_location = Some((19.0433, -98.2019));
    o.radius_km = 5.0;
    let mut near = dentist();
    near.latitud = Some(19.0433);
    near.longitud = Some(-98.2019);
    let mut far = dentist();
    far.latitud = Some(19.4326);
    far.longitud = Some(-99.1332);
    assert!(analyze(&near, &o).fit_score > analyze(&far, &o).fit_score);

    // Multi-branch chain vs independent preference
    o.structure = "chain".into();
    let chain = Group {
        group_key: "dental".into(),
        possible_chain: 1,
        possible_chain_count: 4,
        group_reason: "razon_social".into(),
    };
    let s_chain = rules::analyze_with(&near, &[], chain, false, today(), Profile::MiOferta, &o);
    let s_single = analyze(&near, &o);
    assert!(s_chain.fit_score > s_single.fit_score);
}

#[test]
fn threshold_comes_from_offer() {
    let mut o = offer();
    o.threshold = 100;
    let mut p = dentist();
    p.fecha_alta = "2001-01".into();
    let a = analyze(&p, &o);
    assert_eq!(a.action.action, "skip");
    assert_eq!(a.offer_gate, Some((100, true)));
}

#[test]
fn legacy_profiles_are_unchanged_by_offer() {
    let p = dentist();
    let plain = rules::analyze(&p, &[], group(), false, today(), Profile::Automatizacion);
    let with = rules::analyze_with(
        &p,
        &[],
        group(),
        false,
        today(),
        Profile::Automatizacion,
        &offer(),
    );
    assert_eq!(plain, with);
    assert_eq!(plain.offer_gate, None);
}
