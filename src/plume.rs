//! Danube plume / dead-zone seasonal dynamics (decision D58).
//!
//! Monthly hypoxic-area time series on the 10x7 grid with a
//! seasonal Danube discharge pulse (spring flood) on top of the
//! mean nutrient load: when in the year does the dead zone form,
//! how big does it get, and how does that scale with load?
//! Observed peak ~40,000 km2 around 1990 (Zaitsev 1993).

use crate::config::Params;
use crate::grid2d::Grid2d;

#[derive(Debug, Clone, Copy)]
pub struct PlumeParams {
    pub nutrient: f64,
    /// Seasonal discharge pulse amplitude (0 = constant load).
    pub pulse: f64,
    pub years: f64,
    pub spinup_years: f64,
}

impl Default for PlumeParams {
    fn default() -> Self {
        PlumeParams { nutrient: 1.85, pulse: 0.6, years: 5.0,
                      spinup_years: 30.0 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PlumeMonth {
    pub t_years: f64,
    pub month: f64, // 0-11
    pub hypoxic_km2: f64,
    pub nutrient_now: f64,
}

#[derive(Debug, Clone)]
pub struct PlumeRun {
    pub months: Vec<PlumeMonth>,
    pub peak_km2: f64,
    pub peak_month: f64,
    pub mean_km2: f64,
    /// Months per year with hypoxic area above 10,000 km2.
    pub months_above_10k: f64,
}

pub fn run(p: &PlumeParams) -> PlumeRun {
    let mut params = Params::default();
    params.nutrient = p.nutrient;
    let mut g = Grid2d::new(params);
    g.run_years(p.spinup_years);
    let start = p.spinup_years; // whole years, so month 0 is January
    let mut months = Vec::new();
    let total_months = (p.years * 12.0).round() as usize;
    for m in 0..total_months {
        // Seasonal discharge: spring flood peak late April.
        let frac = (m % 12) as f64 / 12.0;
        let pulse = 1.0 + p.pulse
            * (-((frac - 0.33) / 0.14).powi(2)).exp()
            - 0.3 * p.pulse * (-((frac - 0.85) / 0.16).powi(2)).exp();
        g.params.nutrient = p.nutrient * pulse.max(0.2);
        // Aim at the calendar: month lengths of whole 5-day steps
        // would drift against the seasonal cycle.
        g.run_years(start + (m + 1) as f64 / 12.0 - g.year);
        months.push(PlumeMonth {
            t_years: m as f64 / 12.0, month: (m % 12) as f64,
            hypoxic_km2: g.hypoxic_area_km2(),
            nutrient_now: g.params.nutrient,
        });
    }
    let peak = months.iter().max_by(|a, b|
        a.hypoxic_km2.partial_cmp(&b.hypoxic_km2).unwrap());
    PlumeRun {
        peak_km2: peak.map(|m| m.hypoxic_km2).unwrap_or(0.0),
        peak_month: peak.map(|m| m.month).unwrap_or(0.0),
        mean_km2: months.iter().map(|m| m.hypoxic_km2).sum::<f64>()
            / months.len().max(1) as f64,
        months_above_10k: months.iter()
            .filter(|m| m.hypoxic_km2 > 10_000.0).count() as f64
            / p.years.max(0.1),
        months,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_load_makes_dead_zone() {
        let r = run(&PlumeParams { years: 2.0, spinup_years: 15.0,
                                   ..Default::default() });
        assert!(r.peak_km2 > 5_000.0, "peak {}", r.peak_km2);
        let modern = run(&PlumeParams { nutrient: 1.0, years: 2.0,
                                        spinup_years: 15.0,
                                        ..Default::default() });
        assert!(modern.peak_km2 <= r.peak_km2);
    }
}
