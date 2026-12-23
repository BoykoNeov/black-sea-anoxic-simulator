//! Dynamic Mnemiopsis-anchovy food web (decision D51).
//!
//! Replaces the prescribed Mnemiopsis index with coupled dynamics:
//! zooplankton (food), anchovy (grazer + fishery), Mnemiopsis
//! leidyi (invader, crops zooplankton and anchovy eggs/larvae),
//! and Beroe ovata (its specialist predator, arrived ~1997).
//! Forcing: nutrient-driven food supply (timeline load index),
//! fishing mortality, invasion/arrival years, winter temperature
//! (Mnemiopsis overwintering). Monthly RK4, 1950-2100 capable.
//!
//! Calibration targets (Daskalov et al.; Oguz et al.): anchovy
//! stock crash 1989-91 to a small fraction of the 1980s peak
//! under combined overfishing + Mnemiopsis outbreak, zooplankton
//! suppression at outbreak, partial recovery after Beroe arrival
//! and reduced fishing. Normalised biomasses; a teaching model,
//! not a stock assessment.

use crate::config::{timeline_params, TimelinePath};

#[derive(Debug, Clone, Copy)]
pub struct FoodwebParams {
    pub start_year: f64,
    pub end_year: f64,
    /// Fishing mortality multiplier (1 = historical-ish).
    pub fishing: f64,
    /// Mnemiopsis introduction year (<=0 or >end = never).
    pub invasion_year: f64,
    /// Beroe arrival year (<=0 or >end = never).
    pub beroe_year: f64,
    /// Nutrient/food multiplier on the timeline load.
    pub nutrient_scale: f64,
    /// Warming offset, degC (Mnemiopsis overwinter survival).
    pub warming: f64,
    /// Policy from a given year on: (year, fishing multiplier,
    /// Mnemiopsis removal rate 1/yr). Earlier years stay historical.
    pub policy: Option<(f64, f64, f64)>,
}

impl Default for FoodwebParams {
    fn default() -> Self {
        FoodwebParams {
            start_year: 1950.0, end_year: 2025.0, fishing: 1.0,
            invasion_year: 1982.0, beroe_year: 1997.0,
            nutrient_scale: 1.0, warming: 0.0, policy: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct YearState {
    pub year: f64,
    pub zoo: f64,
    pub anchovy: f64,
    pub mnemiopsis: f64,
    pub beroe: f64,
    pub food: f64,
    /// Anchovy catch index (fishing mortality x stock).
    pub catch: f64,
}

#[derive(Debug, Clone)]
pub struct FoodwebRun {
    pub years: Vec<YearState>,
    /// Anchovy peak before 1995 and trough 1988-2000, ratio.
    pub anchovy_peak: f64,
    pub anchovy_trough: f64,
    pub crash_ratio: f64,
    pub mnemiopsis_peak: f64,
    pub mnemiopsis_peak_year: f64,
    /// Mean anchovy / Mnemiopsis over the last 10 years.
    pub anchovy_recent: f64,
    pub mnemiopsis_recent: f64,
    /// Effective prescribed-index value for the basin model
    /// (recent Mnemiopsis, clamped 0-1).
    pub effective_mnemiopsis: f64,
}

fn deriv(s: [f64; 4], food: f64, fish: f64, winter: f64,
         invaded: bool, beroe_in: bool) -> [f64; 4] {
    let (z, a, m, b) = (s[0].max(0.0), s[1].max(0.0), s[2].max(0.0), s[3].max(0.0));
    // Zooplankton: food-driven logistic growth, cropped by
    // anchovy and (much harder per biomass) Mnemiopsis.
    let dz = 2.6 * food * z * (1.0 - z / 2.2)
        - 1.15 * a * z / (z + 0.55)
        - 2.6 * m * z / (z + 0.45)
        - 0.25 * z;
    // Anchovy: growth on zooplankton, natural + fishing mortality,
    // egg/larval predation by Mnemiopsis.
    let da = 2.0 * a * z / (z + 0.6) * (1.0 - a / 1.6)
        - (0.28 + fish) * a
        - 0.55 * m * a;
    // Mnemiopsis: explosive growth on zooplankton when warm,
    // winter mortality, cropped only by Beroe.
    let dm = if invaded {
        2.9 * m * z / (z + 0.4) * (1.0 - m / 1.35)
            - (0.55 + 1.15 * winter) * m
            - 2.4 * b * m / (m + 0.25)
    } else { -m };
    // Beroe: specialist on Mnemiopsis.
    let db = if beroe_in {
        1.9 * b * m / (m + 0.3) * (1.0 - b / 0.9) - 0.62 * b
    } else { -b };
    [dz, da, dm, db]
}

pub fn run(p: &FoodwebParams) -> FoodwebRun {
    let dt = 1.0 / 12.0;
    let mut s = [1.15f64, 0.85, 0.0, 0.0];
    let mut years = Vec::new();
    let mut year = p.start_year;
    let mut seeded_m = false;
    let mut seeded_b = false;
    while year <= p.end_year + 1e-9 {
        // Annual snapshot (January state + that year's forcing).
        let tp = timeline_params(TimelinePath::Middle, year.min(2100.0), 1.0);
        let food = (0.55 + 0.5 * tp.nutrient * p.nutrient_scale).clamp(0.15, 2.2);
        let fish_hist = if year < 1970.0 { 0.22 }
            else if year < 1989.0 { 0.22 + 0.02 * (year - 1970.0) }
            else if year < 2000.0 { 0.60 }
            else { 0.34 };
        let (fishing, removal) = match p.policy {
            Some((from, fishing, removal)) if year >= from => (fishing, removal),
            _ => (p.fishing, 0.0),
        };
        years.push(YearState {
            year, zoo: s[0], anchovy: s[1], mnemiopsis: s[2],
            beroe: s[3], food, catch: fish_hist * fishing * s[1],
        });
        for month in 0..12 {
            let t = year + month as f64 / 12.0;
            if !seeded_m && p.invasion_year > 0.0 && t >= p.invasion_year {
                s[2] = 0.012; seeded_m = true;
            }
            if !seeded_b && p.beroe_year > 0.0 && t >= p.beroe_year {
                s[3] = 0.01; seeded_b = true;
            }
            let tp = timeline_params(TimelinePath::Middle, t.min(2100.0), 1.0);
            let food = (0.55 + 0.5 * tp.nutrient * p.nutrient_scale).clamp(0.15, 2.2);
            // Seasonal food pulse (spring bloom) + winter severity
            // for Mnemiopsis (warming softens winters).
            let frac = month as f64 / 12.0;
            let bloom = 1.0 + 0.55 * (-((frac - 0.33) / 0.16).powi(2)).exp()
                - 0.35 * (-((frac - 0.02) / 0.14).powi(2)).exp();
            let winter = (-((frac - 0.02) / 0.13).powi(2)).exp()
                * (1.0 - 0.16 * (tp.warming + p.warming)).clamp(0.35, 1.3);
            let fish = fish_hist * fishing;
            let invaded = seeded_m;
            let beroe_in = seeded_b;
            let f = |x: [f64; 4]| {
                let mut d = deriv(x, food * bloom, fish, winter, invaded, beroe_in);
                d[2] -= removal * x[2];
                d
            };
            let k1 = f(s);
            let s2: [f64; 4] = std::array::from_fn(|i| (s[i] + 0.5 * dt * k1[i]).max(0.0));
            let k2 = f(s2);
            let s3: [f64; 4] = std::array::from_fn(|i| (s[i] + 0.5 * dt * k2[i]).max(0.0));
            let k3 = f(s3);
            let s4: [f64; 4] = std::array::from_fn(|i| (s[i] + dt * k3[i]).max(0.0));
            let k4 = f(s4);
            for i in 0..4 {
                s[i] = (s[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
                    .clamp(0.0, 4.0);
            }
        }
        year += 1.0;
    }
    let peak = years.iter().filter(|y| y.year < 1995.0)
        .map(|y| y.anchovy).fold(0.0f64, f64::max);
    let trough = years.iter().filter(|y| (1988.0..=2002.0).contains(&y.year))
        .map(|y| y.anchovy).fold(f64::INFINITY, f64::min);
    let (m_peak, m_year) = years.iter()
        .map(|y| (y.mnemiopsis, y.year))
        .fold((0.0f64, 0.0f64), |acc, x| if x.0 > acc.0 { x } else { acc });
    let recent: Vec<_> = years.iter().rev().take(10).collect();
    let anchovy_recent = recent.iter().map(|y| y.anchovy).sum::<f64>() / recent.len() as f64;
    let mnemiopsis_recent = recent.iter().map(|y| y.mnemiopsis).sum::<f64>() / recent.len() as f64;
    FoodwebRun {
        crash_ratio: if peak > 0.0 { trough / peak } else { 1.0 },
        anchovy_peak: peak, anchovy_trough: trough,
        mnemiopsis_peak: m_peak, mnemiopsis_peak_year: m_year,
        anchovy_recent, mnemiopsis_recent,
        effective_mnemiopsis: mnemiopsis_recent.clamp(0.0, 1.0),
        years,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historical_crash_and_partial_recovery() {
        let r = run(&FoodwebParams::default());
        assert!(r.crash_ratio < 0.45, "crash ratio {}", r.crash_ratio);
        assert!(r.mnemiopsis_peak > 0.45, "m peak {}", r.mnemiopsis_peak);
        assert!((1986.0..=2000.0).contains(&r.mnemiopsis_peak_year),
                "m peak year {}", r.mnemiopsis_peak_year);
        assert!(r.anchovy_recent > r.anchovy_trough,
                "recovery {} vs trough {}", r.anchovy_recent, r.anchovy_trough);
    }

    #[test]
    fn counterfactuals() {
        let hist = run(&FoodwebParams::default());
        let no_inv = run(&FoodwebParams { invasion_year: -1.0, ..Default::default() });
        assert!(no_inv.crash_ratio > hist.crash_ratio + 0.15,
                "no invasion {} vs hist {}", no_inv.crash_ratio, hist.crash_ratio);
        let no_beroe = run(&FoodwebParams { beroe_year: -1.0, ..Default::default() });
        assert!(no_beroe.mnemiopsis_recent > hist.mnemiopsis_recent + 0.1,
                "no beroe {} vs hist {}", no_beroe.mnemiopsis_recent, hist.mnemiopsis_recent);
        let no_fish = run(&FoodwebParams { fishing: 0.0, ..Default::default() });
        assert!(no_fish.anchovy_recent > hist.anchovy_recent);
    }
}
