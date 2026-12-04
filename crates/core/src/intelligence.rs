//! Territorial intelligence metrics grounded in regional economics (Location Quotient, digital gap, reachability).
use crate::maps::{FitLevel, MapBusiness};
use std::collections::BTreeMap;

/// Location Quotient (Isard / Hoover): relative concentration of a target segment in a local area vs. the full region.
///
/// `LQ = (local_target / local_total) / (region_target / region_total)`
/// - `LQ > 1.2`: specialized cluster
/// - `0.8 <= LQ <= 1.2`: average concentration
/// - `LQ < 0.8`: low concentration
pub fn location_quotient(
    local_target: usize,
    local_total: usize,
    region_target: usize,
    region_total: usize,
) -> f64 {
    if local_total == 0 || region_target == 0 || region_total == 0 {
        return 0.0;
    }
    let local_share = local_target as f64 / local_total as f64;
    let region_share = region_target as f64 / region_total as f64;
    if region_share <= 0.0 {
        0.0
    } else {
        local_share / region_share
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MunicipalityCluster {
    pub municipio: String,
    pub total: usize,
    pub high_fit: usize,
    pub without_site: usize,
    /// Location Quotient of high-affinity (`FitLevel::High`) establishments in this municipality.
    pub priority_lq: f64,
}

impl MunicipalityCluster {
    pub fn lq_band(&self) -> (&'static str, &'static str) {
        if self.priority_lq >= 1.2 {
            ("high", "Zona destacada")
        } else if self.priority_lq >= 0.8 {
            ("medium", "Zona promedio")
        } else {
            ("low", "Menor concentración")
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerritorialSummary {
    pub total: usize,
    pub high_fit: usize,
    pub medium_fit: usize,
    pub low_fit: usize,
    pub without_site: usize,
    pub reachable: usize,
    pub top_municipalities: Vec<MunicipalityCluster>,
}

impl TerritorialSummary {
    pub fn compute(businesses: &[MapBusiness]) -> Self {
        let total = businesses.len();
        if total == 0 {
            return Self::default();
        }
        let mut high_fit = 0usize;
        let mut medium_fit = 0usize;
        let mut low_fit = 0usize;
        let mut without_site = 0usize;
        let mut reachable = 0usize;
        let mut by_muni: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();

        for b in businesses {
            let level = FitLevel::of(b.fit);
            match level {
                FitLevel::High => high_fit += 1,
                FitLevel::Medium => medium_fit += 1,
                FitLevel::Low => low_fit += 1,
            }
            if !b.has_site {
                without_site += 1;
            }
            if b.reachable() {
                reachable += 1;
            }
            let muni = if b.municipio.trim().is_empty() {
                "Sin municipio".to_owned()
            } else {
                b.municipio.trim().to_owned()
            };
            let entry = by_muni.entry(muni).or_default();
            entry.0 += 1;
            if level == FitLevel::High {
                entry.1 += 1;
            }
            if !b.has_site {
                entry.2 += 1;
            }
        }

        let mut clusters: Vec<MunicipalityCluster> = by_muni
            .into_iter()
            .map(
                |(municipio, (m_total, m_high, m_nosite))| MunicipalityCluster {
                    municipio,
                    total: m_total,
                    high_fit: m_high,
                    without_site: m_nosite,
                    priority_lq: location_quotient(m_high, m_total, high_fit, total),
                },
            )
            .collect();
        clusters.sort_by(|a, b| {
            b.high_fit
                .cmp(&a.high_fit)
                .then_with(|| b.total.cmp(&a.total))
                .then_with(|| a.municipio.cmp(&b.municipio))
        });
        clusters.truncate(5);

        Self {
            total,
            high_fit,
            medium_fit,
            low_fit,
            without_site,
            reachable,
            top_municipalities: clusters,
        }
    }

    pub fn pct(&self, count: usize) -> u8 {
        if self.total == 0 {
            0
        } else {
            ((count as f64 / self.total as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn biz(muni: &str, fit: i64, has_site: bool, phone: &str) -> MapBusiness {
        MapBusiness {
            municipio: muni.into(),
            fit,
            has_site,
            phone: phone.into(),
            ..Default::default()
        }
    }

    #[test]
    fn location_quotient_matches_regional_economics_formula() {
        // Region: 50/100 = 0.50. Local A: 15/20 = 0.75 -> LQ = 1.50.
        assert!((location_quotient(15, 20, 50, 100) - 1.5).abs() < 1e-9);
        // Zero guards
        assert_eq!(location_quotient(5, 0, 50, 100), 0.0);
        assert_eq!(location_quotient(5, 10, 0, 100), 0.0);
        assert_eq!(location_quotient(0, 10, 50, 100), 0.0);
    }

    #[test]
    fn territorial_summary_computes_semaphore_gap_and_lq() {
        let list = vec![
            biz("Puebla", 85, false, "2221112222"),
            biz("Puebla", 80, false, "2221113333"),
            biz("Cholula", 55, true, ""),
            biz("Cholula", 25, true, "2221114444"),
        ];
        let s = TerritorialSummary::compute(&list);
        assert_eq!(s.total, 4);
        assert_eq!((s.high_fit, s.medium_fit, s.low_fit), (2, 1, 1));
        assert_eq!(s.pct(s.without_site), 50);
        assert_eq!(s.pct(s.reachable), 75);
        assert_eq!(s.top_municipalities[0].municipio, "Puebla");
        // Puebla: 2/2 = 1.0 vs region 2/4 = 0.5 -> LQ = 2.0
        assert!((s.top_municipalities[0].priority_lq - 2.0).abs() < 1e-9);
        assert_eq!(s.top_municipalities[0].lq_band().0, "high");
    }
}
