use crate::{AppPaths, Db, Error, Profile, Prospect, Result, Settings, invalid, jobs::JobControl};
use futures_util::stream::{self, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
#[derive(Clone)]
pub struct GovernmentClient {
    client: Client,
}
/// Outcome of a single explicit token probe against the official source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenCheck {
    Valid,
    Rejected,
    /// The source did not answer; the token was neither confirmed nor rejected.
    Unreachable,
}
/// DENUE answers HTTP 200 with a plain message for unknown tokens; only an array is a real answer.
pub fn classify_denue(status: u16, body: &[u8]) -> TokenCheck {
    if status == 429 || status >= 500 {
        return TokenCheck::Unreachable;
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Array(_)) if (200..300).contains(&status) => TokenCheck::Valid,
        _ => TokenCheck::Rejected,
    }
}
pub fn classify_banxico(status: u16, body: &[u8]) -> TokenCheck {
    if status == 429 || status >= 500 {
        return TokenCheck::Unreachable;
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(value) if (200..300).contains(&status) && value["bmx"].is_object() => TokenCheck::Valid,
        _ => TokenCheck::Rejected,
    }
}
impl GovernmentClient {
    /// One bounded request, no retries: `None` means the source could not be reached.
    async fn probe(&self, url: String, banxico: Option<&str>) -> Option<(u16, Vec<u8>)> {
        let mut request = self.client.get(url).timeout(Duration::from_secs(20));
        if let Some(token) = banxico {
            let mut header = reqwest::header::HeaderValue::from_str(token).ok()?;
            header.set_sensitive(true);
            request = request.header("Bmx-Token", header);
        }
        let response = request.send().await.ok()?;
        let status = response.status().as_u16();
        if response.content_length().is_some_and(|n| n > 2_000_000) {
            return None;
        }
        let body = response.bytes().await.ok()?;
        (body.len() <= 2_000_000).then(|| (status, body.to_vec()))
    }
    /// Confirms a DENUE token with one small count query. Runs only on explicit user action.
    pub async fn check_denue(&self, token: &str) -> TokenCheck {
        if !crate::config::token_shape_ok(token) {
            return TokenCheck::Rejected;
        }
        let url = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/Cuantificar/46/09/7/{token}"
        );
        match self.probe(url, None).await {
            Some((status, body)) => classify_denue(status, &body),
            None => TokenCheck::Unreachable,
        }
    }
    /// Confirms a Banxico SIE token with the latest FIX observation.
    pub async fn check_banxico(&self, token: &str) -> TokenCheck {
        if !crate::config::token_shape_ok(token) {
            return TokenCheck::Rejected;
        }
        let url =
            "https://www.banxico.org.mx/SieAPIRest/service/v1/series/SF43718/datos/oportuno".into();
        match self.probe(url, Some(token)).await {
            Some((status, body)) => classify_banxico(status, &body),
            None => TokenCheck::Unreachable,
        }
    }
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(45))
                .user_agent("ProspectIntelligence/0.1 personal use")
                .build()
                .map_err(|_| invalid("No se pudo preparar el cliente de datos"))?,
        })
    }
    async fn json(
        &self,
        url: String,
        banxico: Option<&str>,
        control: &JobControl,
    ) -> Result<Value> {
        for attempt in 0..3 {
            control.check()?;
            control.update(|s| s.requests += 1);
            let mut request = self.client.get(&url);
            if let Some(token) = banxico {
                let mut header = reqwest::header::HeaderValue::from_str(token)
                    .map_err(|_| invalid("Token Banxico inválido"))?;
                header.set_sensitive(true);
                request = request.header("Bmx-Token", header);
            }
            let response = tokio::select! {_=control.token.cancelled()=>return Err(Error::Cancelled),r=request.send()=>match r{Ok(r)=>r,Err(_)=>{if attempt==2{return Err(invalid("No se pudo conectar con la fuente oficial"));}control.wait(Duration::from_secs(2*(attempt+1))).await?;continue;}}};
            let status = response.status();
            if status.as_u16() == 404 || status.as_u16() == 204 {
                return Ok(Value::Array(vec![]));
            }
            if status.as_u16() == 429 || status.is_server_error() {
                if attempt == 2 {
                    return Err(invalid(format!(
                        "Fuente temporalmente no disponible (HTTP {})",
                        status.as_u16()
                    )));
                }
                control.wait(Duration::from_secs(2 * (attempt + 1))).await?;
                continue;
            }
            if !status.is_success() {
                return Err(invalid(format!(
                    "La fuente rechazó la solicitud (HTTP {}); verifica token y permisos",
                    status.as_u16()
                )));
            }
            if response.content_length().is_some_and(|n| n > 20_000_000) {
                return Err(invalid("Respuesta oficial demasiado grande"));
            }
            let mut bytes = Vec::new();
            let mut stream = response.bytes_stream();
            use futures_util::StreamExt;
            while let Some(chunk) = tokio::select! {_=control.token.cancelled()=>return Err(Error::Cancelled),r=stream.next()=>r}
            {
                let chunk = chunk.map_err(|_| invalid("La fuente interrumpió su respuesta"))?;
                if bytes.len() + chunk.len() > 20_000_000 {
                    return Err(invalid("Respuesta oficial demasiado grande"));
                }
                bytes.extend_from_slice(&chunk);
            }
            return serde_json::from_slice(&bytes)
                .map_err(|_| invalid("La fuente no devolvió JSON válido"));
        }
        Err(invalid("La fuente agotó sus reintentos"))
    }
    /// Official municipality names of a state (INEGI geostatistical catalog; no token needed).
    pub async fn municipalities(&self, entity: &str, control: &JobControl) -> Result<Vec<String>> {
        if entity.len() != 2 || !entity.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid("Estado inválido"));
        }
        let value = self
            .json(
                format!("https://gaia.inegi.org.mx/wscatgeo/mgem/{entity}"),
                None,
                control,
            )
            .await?;
        parse_municipalities(&value)
    }
    // Mirrors the official DENUE geographic/sector pagination parameters.
    #[allow(clippy::too_many_arguments)]
    pub async fn denue_page(
        &self,
        token: &str,
        entity: &str,
        sector: &str,
        subsector: &str,
        rama: &str,
        clase: &str,
        stratum: &str,
        start: usize,
        control: &JobControl,
    ) -> Result<Vec<Value>> {
        if token.is_empty() {
            return Err(invalid("Falta DENUE_TOKEN en los secretos locales"));
        }
        if !entity.chars().all(|c| c.is_ascii_digit())
            || !sector.chars().all(|c| c.is_ascii_digit())
            || !subsector.chars().all(|c| c.is_ascii_digit())
            || !rama.chars().all(|c| c.is_ascii_digit())
            || !clase.chars().all(|c| c.is_ascii_digit())
            || !["1", "2", "3", "4", "5", "6", "7"].contains(&stratum)
        {
            return Err(invalid("Consulta DENUE inválida"));
        }
        let end = start + 199;
        let url = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarAreaActEstr/{entity}/0/0/0/0/{sector}/{subsector}/{rama}/{clase}/0/{start}/{end}/0/{stratum}/{token}"
        );
        let value = self.json(url, None, control).await?;
        value
            .as_array()
            .cloned()
            .ok_or_else(|| invalid("DENUE devolvió un esquema inesperado"))
    }
    pub async fn quantify(
        &self,
        token: &str,
        entity: &str,
        sector: &str,
        stratum: &str,
        control: &JobControl,
    ) -> Result<u64> {
        if token.is_empty() {
            return Err(invalid("Falta DENUE_TOKEN"));
        }
        if [entity, sector, stratum]
            .iter()
            .any(|s| s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(invalid("Consulta inválida"));
        }
        let value=self.json(format!("https://www.inegi.org.mx/app/api/denue/v1/consulta/Cuantificar/{sector}/{entity}/{stratum}/{token}"),None,control).await?;
        let arr = value
            .as_array()
            .ok_or_else(|| invalid("Respuesta de cuantificación inesperada"))?;
        Ok(arr
            .iter()
            .filter_map(|v| {
                v["Total"]
                    .as_u64()
                    .or_else(|| v["Total"].as_str().and_then(|s| s.parse().ok()))
            })
            .sum())
    }
    /// Counts establishments across selected states, giros, and strata without inventing estimates.
    pub async fn quantify_selection(
        &self,
        token: &str,
        entities: &[String],
        giros: &[String],
        estratos: &[String],
        control: &JobControl,
    ) -> Result<u64> {
        const MAX_QUANTIFY_CALLS: usize = 24;
        if token.trim().is_empty() {
            return Err(invalid("Falta DENUE_TOKEN"));
        }
        if entities.is_empty() || giros.is_empty() {
            return Err(invalid(
                "Elige al menos un estado y un giro para calcular el total.",
            ));
        }
        let strata: Vec<&str> = if estratos.is_empty() || estratos.len() >= 7 {
            vec!["0"]
        } else {
            estratos.iter().map(String::as_str).collect()
        };
        let mut pairs = Vec::with_capacity(entities.len() * giros.len() * strata.len());
        for entity in entities {
            for giro in giros {
                for stratum in &strata {
                    pairs.push((entity.as_str(), giro.as_str(), *stratum));
                }
            }
        }
        if pairs.len() > MAX_QUANTIFY_CALLS {
            return Err(invalid(
                "Demasiadas combinaciones para previsualizar en un paso; reduce estados, giros o tamaños.",
            ));
        }
        let results: Vec<Result<u64>> = stream::iter(pairs)
            .map(|(entity, giro, stratum)| async move {
                self.quantify(token, entity, giro, stratum, control).await
            })
            .buffer_unordered(4)
            .collect()
            .await;
        let mut total = 0u64;
        for res in results {
            total = total.saturating_add(res?);
        }
        Ok(total)
    }
    pub async fn banxico(&self, token: &str, control: &JobControl) -> Result<Vec<EconomicPoint>> {
        if token.is_empty() {
            return Err(invalid("Falta BANXICO_TOKEN en los secretos locales"));
        }
        let value=self.json("https://www.banxico.org.mx/SieAPIRest/service/v1/series/SF43718,SF61745/datos/oportuno".into(),Some(token),control).await?;
        let series = value["bmx"]["series"]
            .as_array()
            .ok_or_else(|| invalid("Banxico devolvió un esquema inesperado"))?;
        let mut out = Vec::new();
        for s in series {
            let id = s["idSerie"]
                .as_str()
                .ok_or_else(|| invalid("Serie Banxico sin ID"))?;
            let desc = s["titulo"].as_str().unwrap_or("");
            let data = s["datos"]
                .as_array()
                .ok_or_else(|| invalid("Serie Banxico sin observaciones"))?;
            for p in data {
                let period = p["fecha"]
                    .as_str()
                    .ok_or_else(|| invalid("Periodo Banxico inválido"))?;
                let value = p["dato"].as_str().unwrap_or("N/E");
                out.push(EconomicPoint {
                    source: "Banxico SIE".into(),
                    series_id: id.into(),
                    period: period.into(),
                    value: value.into(),
                    unit: if id == "SF43718" {
                        "MXN por USD"
                    } else {
                        "% anual"
                    }
                    .into(),
                    description: desc.into(),
                    updated_at: crate::config::now(),
                });
            }
        }
        Ok(out)
    }
    pub async fn inegi(
        &self,
        token: &str,
        indicator: &str,
        control: &JobControl,
    ) -> Result<Vec<EconomicPoint>> {
        if token.is_empty() {
            return Err(invalid("Falta INEGI_TOKEN (o DENUE_TOKEN compartido)"));
        }
        let (bank, indicator) = indicator.split_once(':').unwrap_or(("BISE", indicator));
        if !["BIE", "BISE"].contains(&bank) {
            return Err(invalid("Banco INEGI inválido"));
        }
        if indicator.is_empty() || !indicator.chars().all(|c| c.is_ascii_digit()) {
            return Err(invalid("ID de indicador inválido"));
        }
        let url = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{indicator}/es/00/true/{bank}/2.0/{token}?type=json"
        );
        let value = self.json(url, None, control).await?;
        let series = value["Series"].as_array().ok_or_else(|| {
            invalid("INEGI rechazó el indicador o el token compartido; no hay Series")
        })?;
        let mut out = Vec::new();
        for s in series {
            let data = s["OBSERVATIONS"]
                .as_array()
                .ok_or_else(|| invalid("Indicador sin observaciones"))?;
            for p in data {
                out.push(EconomicPoint {
                    source: format!("INEGI {bank}"),
                    series_id: indicator.into(),
                    period: p["TIME_PERIOD"].as_str().unwrap_or("").into(),
                    value: p["OBS_VALUE"].as_str().unwrap_or("").into(),
                    unit: s["UNIT"].as_str().unwrap_or("").into(),
                    description: format!(
                        "Indicador {indicator} · área {} · unidad {}",
                        p["COBER_GEO"].as_str().unwrap_or("0700"),
                        s["UNIT"].as_str().unwrap_or("")
                    ),
                    updated_at: crate::config::now(),
                });
            }
        }
        Ok(out)
    }
}
pub fn parse_municipalities(value: &Value) -> Result<Vec<String>> {
    let mut names = value["datos"]
        .as_array()
        .ok_or_else(|| invalid("El catálogo de municipios devolvió un esquema inesperado"))?
        .iter()
        .filter_map(|m| m["nom_agem"].as_str())
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty() && n.chars().count() <= 120)
        .collect::<Vec<_>>();
    names.sort_by_key(|n| crate::catalog::fold(n));
    names.dedup();
    Ok(names)
}
pub fn denue_record(raw: Value, entity: &str) -> Result<Prospect> {
    let obj = raw
        .as_object()
        .ok_or_else(|| invalid("Registro DENUE no es un objeto"))?;
    let required = |key: &str| -> Result<String> {
        let s = obj
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| invalid(format!("Registro DENUE sin {key}")))?;
        if s.trim().is_empty() {
            return Err(invalid(format!("Campo {key} vacío")));
        }
        Ok(s.trim().into())
    };
    let mut p = Prospect {
        id: required("Id")?,
        nombre: required("Nombre")?,
        ..Default::default()
    };
    let mut fields = serde_json::to_value(&p)?;
    let aliases = [
        ("razon_social", "Razon_social"),
        ("clase_actividad", "Clase_actividad"),
        ("estrato", "Estrato"),
        ("tipo_establecimiento", "Tipo"),
        ("calle", "Calle"),
        ("num_exterior", "Num_Exterior"),
        ("num_interior", "Num_Interior"),
        ("edificio", "EDIFICIO"),
        ("numero_local", "numero_local"),
        ("cp", "CP"),
        ("telefono", "Telefono"),
        ("correo", "Correo_e"),
        ("sitio", "Sitio_internet"),
        ("corredor_nombre", "nom_corredor_industrial"),
        ("corredor_tipo", "tipo_corredor_industrial"),
        ("clase_id", "CLASE_ACTIVIDAD_ID"),
        ("rama_id", "RAMA_ACTIVIDAD_ID"),
        ("subrama_id", "SUBRAMA_ACTIVIDAD_ID"),
        ("fecha_alta", "Fecha_Alta"),
    ];
    for (field, key) in aliases {
        let s = match obj.get(key) {
            Some(Value::String(s)) => s.trim(),
            Some(Value::Null) | None => "",
            _ => return Err(invalid(format!("DENUE: tipo inválido en {key}"))),
        };
        fields[field] = s.into();
    }
    p = serde_json::from_value(fields)?;
    let text = |key: &str| obj.get(key).and_then(Value::as_str).unwrap_or("").trim();
    let parts = text("Ubicacion")
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    p.entidad = crate::config::entity_name(entity).into();
    p.municipio = if parts.len() >= 2 {
        crate::rules::title(parts[parts.len() - 2])
    } else {
        String::new()
    };
    p.localidad = parts
        .first()
        .map(|s| crate::rules::title(s))
        .unwrap_or_default();
    p.direccion = [
        text("Tipo_vialidad"),
        &p.calle,
        &p.num_exterior,
        text("Colonia"),
    ]
    .join(" ")
    .trim()
    .into();
    let phone = crate::contacts::phone(&p.telefono);
    if !phone.is_empty() {
        p.telefono = phone;
    }
    p.correo = p.correo.to_lowercase();
    p.dominio = crate::contacts::domain(&p.sitio);
    p.giro = crate::rules::classify(&p.clase_id, &p.clase_actividad).giro;
    let coord = |key: &str, min: f64, max: f64| {
        text(key)
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= min && *n <= max)
    };
    p.latitud = coord("Latitud", 14.0, 33.5);
    p.longitud = coord("Longitud", -119.0, -86.0);
    p.estado = "nuevo".into();
    Ok(p)
}
/// Compatibility entry point: an explicit call is now bounded and skips completed scopes.
pub async fn pull(
    db: &Db,
    _paths: &AppPaths,
    settings: &Settings,
    profile: Profile,
    limit: Option<usize>,
    control: &JobControl,
) -> Result<usize> {
    let mut settings = settings.clone();
    settings.denue_pages = crate::updates::record_limit_pages(limit, settings.denue_pages)?;
    crate::updates::pull_batch(
        db,
        &settings,
        profile,
        crate::updates::ImportMode::New,
        control,
    )
    .await
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomicPoint {
    pub source: String,
    pub series_id: String,
    pub period: String,
    pub value: String,
    pub unit: String,
    pub description: String,
    pub updated_at: String,
}
impl Db {
    pub async fn store_economics(&self, rows: Vec<EconomicPoint>) -> Result<usize> {
        self.call(move|c|{let tx=c.transaction()?;for p in &rows{tx.execute("INSERT INTO economic_series(source,series_id,period,value,unit,description,updated_at) VALUES (?,?,?,?,?,?,?) ON CONFLICT(source,series_id,period) DO UPDATE SET value=excluded.value,unit=excluded.unit,description=excluded.description,updated_at=excluded.updated_at",rusqlite::params![p.source,p.series_id,p.period,p.value,p.unit,p.description,p.updated_at])?;}tx.commit()?;Ok(rows.len())}).await
    }
    pub async fn economics(&self) -> Result<Vec<EconomicPoint>> {
        self.call(|c|{let mut s=c.prepare("SELECT source,series_id,period,value,unit,description,updated_at FROM economic_series ORDER BY source,series_id,updated_at DESC LIMIT 100")?;Ok(s.query_map([],|r|Ok(EconomicPoint{source:r.get(0)?,series_id:r.get(1)?,period:r.get(2)?,value:r.get(3)?,unit:r.get(4)?,description:r.get(5)?,updated_at:r.get(6)?}))?.collect::<std::result::Result<Vec<_>,_>>()?)}).await
    }
}
pub async fn sync_economics(
    db: &Db,
    paths: &AppPaths,
    source: &str,
    indicator: &str,
    control: &JobControl,
) -> Result<usize> {
    if !["banxico", "inegi"].contains(&source) {
        return Err(invalid("Fuente de indicadores inválida"));
    }
    let scope = if source == "banxico" {
        "banxico".to_owned()
    } else {
        format!("inegi:{indicator}")
    };
    db.source_attempt(scope.clone(), source.into()).await?;
    let result = async {
        let secrets = paths.secrets()?;
        let client = GovernmentClient::new()?;
        let values = if source == "banxico" {
            client.banxico(&secrets.banxico, control).await?
        } else {
            client.inegi(&secrets.inegi, indicator, control).await?
        };
        control.check()?;
        if values.is_empty() {
            return Err(invalid(
                "La fuente no devolvió observaciones. Se conservan los datos anteriores.",
            ));
        }
        let n = db.store_economics(values).await?;
        control.update(|s| s.processed = n);
        Ok(n)
    }
    .await;
    db.source_result(
        scope,
        result.is_ok(),
        result
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default(),
    )
    .await?;
    result
}

#[cfg(test)]
mod token_check_tests {
    use super::*;

    #[test]
    fn official_rejections_and_outages_are_told_apart() {
        // Observed DENUE answer for an unknown token: HTTP 200 with a plain JSON string.
        let denied = "\"No autorizado. Utilice una clave válida.\"".as_bytes();
        assert_eq!(classify_denue(200, denied), TokenCheck::Rejected);
        assert_eq!(
            classify_denue(200, b"[{\"Total\":\"3\"}]"),
            TokenCheck::Valid
        );
        assert_eq!(classify_denue(503, b""), TokenCheck::Unreachable);
        assert_eq!(classify_denue(429, b"[]"), TokenCheck::Unreachable);
        let invalid = "{\"error\":{\"mensaje\":\"Token inválido\"}}".as_bytes();
        assert_eq!(classify_banxico(400, invalid), TokenCheck::Rejected);
        assert_eq!(
            classify_banxico(200, b"{\"bmx\":{\"series\":[]}}"),
            TokenCheck::Valid
        );
        assert_eq!(classify_banxico(500, b""), TokenCheck::Unreachable);
    }

    #[tokio::test]
    async fn malformed_tokens_are_rejected_without_any_request() {
        let client = GovernmentClient::new().unwrap();
        assert_eq!(client.check_denue("a/b").await, TokenCheck::Rejected);
        assert_eq!(client.check_banxico("corto").await, TokenCheck::Rejected);
    }
}

#[cfg(test)]
mod municipality_tests {
    #[test]
    fn parses_and_sorts_official_catalog() {
        let value = serde_json::json!({"datos":[{"nom_agem":"Tehuacán"},{"nom_agem":"Acajete"},{"nom_agem":"Ángel"}]});
        assert_eq!(
            super::parse_municipalities(&value).unwrap(),
            ["Acajete", "Ángel", "Tehuacán"]
        );
        assert!(super::parse_municipalities(&serde_json::json!({})).is_err());
    }
    #[tokio::test]
    async fn quantify_selection_rejects_empty_or_oversized_inputs() {
        let client = super::GovernmentClient::new().unwrap();
        let control = crate::jobs::JobControl::new("Cuantificar");
        assert!(
            client
                .quantify_selection("", &["21".into()], &["31".into()], &[], &control)
                .await
                .is_err()
        );
        assert!(
            client
                .quantify_selection("tok", &[], &["31".into()], &[], &control)
                .await
                .is_err()
        );
        let too_many_giros: Vec<String> = (1..=25).map(|i| format!("{i:02}")).collect();
        assert!(
            client
                .quantify_selection("tok", &["21".into()], &too_many_giros, &[], &control)
                .await
                .is_err()
        );
    }
}
