//! Tipping points & hysteresis (decision D54).
//!
//! Quasi-static ramp experiment: drive nutrient load (or warming)
//! up in steps, holding each level for several years, then ramp
//! back down the same steps. If the September state (chemocline,
//! shelf O2) at a given forcing differs between the up and down
//! legs, the system has memory/hysteresis: recovery is not
//! collapse run backwards. Sediment nutrient recycling and the
//! H2S inventory are the expected memory carriers.

use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Driver {
    Nutrient,
    Warming,
}

#[derive(Debug, Clone, Copy)]
pub struct HysteresisParams {
    pub driver: Driver,
    pub low: f64,
    pub high: f64,
    pub steps: usize,
    pub hold_years: f64,
    pub spinup_years: f64,
}

impl Default for HysteresisParams {
    fn default() -> Self {
        HysteresisParams {
            driver: Driver::Nutrient, low: 0.5, high: 2.5,
            steps: 11, hold_years: 8.0, spinup_years: 40.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RampPoint {
    pub forcing: f64,
    pub chemocline_m: f64,
    pub shelf_o2: f64,
    pub coast_o2: f64,
    pub bottom_h2s: f64,
}

#[derive(Debug, Clone)]
pub struct HysteresisRun {
    pub up: Vec<RampPoint>,
    pub down: Vec<RampPoint>,
    /// Mean |shelf O2 difference| between legs at same forcing.
    pub loop_shelf_o2: f64,
    pub loop_chemocline_m: f64,
    /// Forcing where shelf Sep O2 crosses 60 umol/kg (hypoxia
    /// threshold) on each leg; NaN if never crossed.
    pub hypoxia_forcing_up: f64,
    pub hypoxia_forcing_down: f64,
}

fn apply(p: &mut Params, driver: Driver, v: f64) {
    match driver {
        Driver::Nutrient => p.nutrient = v,
        Driver::Warming => p.warming = v,
    }
}

fn september_diag(m: &mut Model) -> RampPoint {
    // Advance to early September of the current year.
    let frac = m.year.rem_euclid(1.0);
    let mut advance = 0.72 - frac;
    if advance < 0.0 { advance += 1.0; }
    let steps = (advance / m.dt).round() as usize;
    for _ in 0..steps { m.step(); }
    let d = Diagnostics::of(m);
    RampPoint {
        forcing: 0.0, chemocline_m: d.chemocline_m,
        shelf_o2: d.shelf_bottom_o2, coast_o2: d.coast_bottom_o2,
        bottom_h2s: d.bottom_h2s,
    }
}

fn crossing(points: &[RampPoint]) -> f64 {
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.shelf_o2 - 60.0) * (b.shelf_o2 - 60.0) <= 0.0
            && (a.shelf_o2 - b.shelf_o2).abs() > 1e-9 {
            let f = (a.shelf_o2 - 60.0) / (a.shelf_o2 - b.shelf_o2);
            return a.forcing + f * (b.forcing - a.forcing);
        }
    }
    f64::NAN
}

pub fn run(p: &HysteresisParams) -> HysteresisRun {
    let mut m = Model::new(Params::default());
    apply(&mut m.params, p.driver, p.low);
    let spin = (p.spinup_years / m.dt).round() as usize;
    for _ in 0..spin { m.step(); }
    let steps = p.steps.max(2);
    let levels: Vec<f64> = (0..steps).map(|i| {
        p.low + (p.high - p.low) * i as f64 / (steps - 1) as f64
    }).collect();
    let leg = |m: &mut Model, levels: &[f64]| -> Vec<RampPoint> {
        levels.iter().map(|&v| {
            apply(&mut m.params, p.driver, v);
            let hold = (p.hold_years / m.dt).round() as usize;
            for _ in 0..hold { m.step(); }
            let mut pt = september_diag(m);
            pt.forcing = v;
            pt
        }).collect()
    };
    let up = leg(&mut m, &levels);
    let down_levels: Vec<f64> = levels.iter().rev().cloned().collect();
    let down = leg(&mut m, &down_levels);
    // Compare legs at matched forcing (down is reversed order).
    let n = up.len().min(down.len());
    let (mut ls, mut lc) = (0.0, 0.0);
    for i in 0..n {
        let d = &down[down.len() - 1 - i];
        ls += (up[i].shelf_o2 - d.shelf_o2).abs();
        lc += (up[i].chemocline_m - d.chemocline_m).abs();
    }
    HysteresisRun {
        loop_shelf_o2: ls / n as f64,
        loop_chemocline_m: lc / n as f64,
        hypoxia_forcing_up: crossing(&up),
        hypoxia_forcing_down: crossing(&down),
        up, down,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nutrient_ramp_collapses_shelf() {
        let p = HysteresisParams { steps: 5, hold_years: 5.0,
                                   spinup_years: 25.0, ..Default::default() };
        let r = run(&p);
        assert!(r.up.last().unwrap().shelf_o2 < r.up.first().unwrap().shelf_o2);
        assert_eq!(r.up.len(), 5);
        assert_eq!(r.down.len(), 5);
    }
}
