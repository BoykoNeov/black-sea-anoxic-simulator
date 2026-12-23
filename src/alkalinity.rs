//! Alkalinity enhancement experiment (decision D59).
//!
//! Add alkalinity to the surface layer (ocean alkalinity
//! enhancement geoengineering) at a sustained rate and measure
//! pH / aragonite saturation / CO2 uptake response vs side
//! effects (chemocline, shelf O2) in the full model, with a
//! crude cost scale. Baseline vs dosed, September diagnostics.

use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;

#[derive(Debug, Clone, Copy)]
pub struct AlkParams {
    /// Alkalinity addition, umol/kg/yr to surface layer.
    pub dose: f64,
    pub years: f64,
    pub co2_ppm: f64,
}

impl Default for AlkParams {
    fn default() -> Self {
        AlkParams { dose: 120.0, years: 30.0, co2_ppm: 600.0 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AlkYear {
    pub year: f64,
    pub surface_ph: f64,
    pub omega: f64,
    pub surface_pco2: f64,
    pub chemocline_m: f64,
    pub shelf_o2: f64,
}

#[derive(Debug, Clone)]
pub struct AlkRun {
    pub baseline: Vec<AlkYear>,
    pub dosed: Vec<AlkYear>,
    pub d_ph: f64,
    pub d_omega: f64,
    pub d_pco2: f64,
    /// CO2 uptake efficiency, mol CO2 per mol alkalinity: extra DIC
    /// in the basin column over alkalinity added (theory: 0.7-0.9).
    pub efficiency: f64,
}

/// One leg: yearly diagnostics, final basin DIC inventory and alkalinity added to the basin column, both mol/m2.
fn run_leg(p: &AlkParams, dose: f64) -> (Vec<AlkYear>, f64, f64) {
    let mut params = Params::default();
    params.co2_ppm = p.co2_ppm;
    let mut m = Model::new(params);
    let spin = (40.0 / m.dt).round() as usize;
    for _ in 0..spin { m.step(); }
    let mut out = Vec::new();
    let steps = (p.years / m.dt).round() as usize;
    let mut next_sep = 0.72;
    let mut added = 0.0;
    for _ in 0..steps {
        m.step();
        if dose > 0.0 {
            added += dose * m.dt * m.basin.grid.dz[0] / 1000.0;
            // Surface-layer alkalinity addition, basin+shelf+coast.
            for col in [&mut m.basin, &mut m.shelf, &mut m.coast] {
                col.alk[0] += dose * m.dt;
            }
        }
        let t = m.year - 40.0;
        if t >= next_sep {
            let d = Diagnostics::of(&m);
            out.push(AlkYear {
                year: t.floor(), surface_ph: d.surface_ph,
                omega: d.omega_arag_surface, surface_pco2: d.surface_pco2,
                chemocline_m: d.chemocline_m, shelf_o2: d.shelf_bottom_o2,
            });
            next_sep += 1.0;
        }
    }
    let dic = crate::model::inventory(&m.basin, &m.basin.dic);
    (out, dic, added)
}

pub fn run(p: &AlkParams) -> AlkRun {
    let mut legs = crate::par::par_map(2, |i| run_leg(p, if i == 1 { p.dose } else { 0.0 }));
    let (dosed, dic1, added) = legs.pop().unwrap();
    let (baseline, dic0, _) = legs.pop().unwrap();
    let (b, d) = (baseline.last().copied(), dosed.last().copied());
    let (d_ph, d_omega, d_pco2) = match (b, d) {
        (Some(b), Some(d)) => (d.surface_ph - b.surface_ph,
                               d.omega - b.omega,
                               d.surface_pco2 - b.surface_pco2),
        _ => (0.0, 0.0, 0.0),
    };
    AlkRun {
        // Extra carbon now held in the basin per alkalinity added.
        efficiency: if added > 0.0 { (dic1 - dic0) / added } else { 0.0 },
        d_ph, d_omega, d_pco2, baseline, dosed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dosing_raises_ph() {
        let r = run(&AlkParams { years: 12.0, ..Default::default() });
        assert!(r.d_ph > 0.01, "dph {}", r.d_ph);
        assert!(r.d_pco2 < 0.0, "dpco2 {}", r.d_pco2);
        assert!((0.3..1.05).contains(&r.efficiency), "eff {}", r.efficiency);
    }
}
