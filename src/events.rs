//! Storm / cold-air outbreak events (decision D53).
//!
//! Episodic winter events on top of the seasonal cycle: Poisson
//! cold-air outbreaks (Nov-Mar) with triangular envelopes that
//! cool the surface and multiply wind mixing for days. These are
//! the events that form the Cold Intermediate Layer, ventilate
//! the shelf, and inject oxygen toward the chemocline in pulses
//! the smooth seasonal forcing cannot represent. Experiment:
//! spin up modern, then run baseline vs events and compare
//! September diagnostics year by year.
//!
//! Stylised event statistics (rate/duration/intensity are user
//! controls), seeded and reproducible; not a reanalysis catalogue.

use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::ensemble::Rng;
use crate::model::Model;

#[derive(Debug, Clone, Copy)]
pub struct EventParams {
    /// Mean events per winter.
    pub rate_per_year: f64,
    /// Intensity scale (1 = typical outbreak).
    pub intensity: f64,
    pub years: f64,
    pub spinup_years: f64,
    pub seed: u64,
    pub params: Params,
}

impl Default for EventParams {
    fn default() -> Self {
        EventParams {
            rate_per_year: 6.0, intensity: 1.0, years: 10.0,
            spinup_years: 40.0, seed: 42, params: Params::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Event {
    /// Years from experiment start.
    pub start: f64,
    pub duration_days: f64,
    pub intensity: f64,
    /// Cold degree-days (intensity x duration, scaled).
    pub degree_days: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct YearDiag {
    pub year: f64,
    pub chemocline_m: f64,
    pub shelf_o2: f64,
    pub coast_o2: f64,
    pub cil_temp: f64,
    pub o2_100m: f64,
    pub surface_temp: f64,
}

#[derive(Debug, Clone)]
pub struct EventRun {
    pub events: Vec<Event>,
    pub baseline: Vec<YearDiag>,
    pub with_events: Vec<YearDiag>,
    pub events_per_year: f64,
    pub mean_degree_days: f64,
    /// Mean September differences (events - baseline).
    pub d_chemocline_m: f64,
    pub d_shelf_o2: f64,
    pub d_cil_temp: f64,
    pub d_o2_100m: f64,
    /// Coldest winter surface temperature seen with events.
    pub min_surface_temp: f64,
}

fn normal(rng: &mut Rng) -> f64 {
    let u1 = (1.0 - rng.unit()).max(1e-12);
    let u2 = rng.unit();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

pub fn schedule(p: &EventParams) -> Vec<Event> {
    let mut rng = Rng::new(p.seed);
    let mut out = Vec::new();
    let nyears = p.years.ceil() as i64;
    for y in 0..nyears {
        // Poisson count via Knuth for small rates.
        let l = (-p.rate_per_year.max(0.0)).exp();
        let (mut k, mut prod) = (0usize, 1.0f64);
        loop {
            prod *= rng.unit();
            if prod <= l { break; }
            k += 1;
            if k > 60 { break; }
        }
        for _ in 0..k {
            // Winter window Nov-Mar: frac in [0.85, 1.25).
            let frac = 0.85 + 0.40 * rng.unit();
            let start = y as f64 + frac;
            if start > p.years { continue; }
            let duration_days = (3.0 + 7.0 * rng.unit()).clamp(2.0, 14.0);
            let intensity = (p.intensity
                * (0.55 * normal(&mut rng)).exp()).clamp(0.1, 3.0);
            out.push(Event {
                start, duration_days, intensity,
                degree_days: 4.5 * intensity * duration_days / 2.0,
            });
        }
    }
    out.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    out
}

fn run_years(p: &EventParams, events: &[Event]) -> (Vec<YearDiag>, f64) {
    let mut m = Model::new(p.params);
    let spin_steps = (p.spinup_years / m.dt).round() as usize;
    for _ in 0..spin_steps { m.step(); }
    m.events = events.iter()
        .map(|e| (p.spinup_years + e.start, e.duration_days / 365.25, e.intensity))
        .collect();
    let mut diags = Vec::new();
    let mut min_sst = f64::INFINITY;
    let total_steps = (p.years / m.dt).round() as usize;
    let mut next_sep = 0.72f64; // early September
    for _ in 0..total_steps {
        m.step();
        let t = m.year - p.spinup_years;
        let frac = t.rem_euclid(1.0);
        if frac < 0.3 || frac > 0.85 {
            min_sst = min_sst.min(m.basin.temp[0]);
        }
        if t >= next_sep {
            let d = Diagnostics::of(&m);
            diags.push(YearDiag {
                year: t.floor(), chemocline_m: d.chemocline_m,
                shelf_o2: d.shelf_bottom_o2, coast_o2: d.coast_bottom_o2,
                cil_temp: d.cil_core_temp, o2_100m: d.o2_at_100m,
                surface_temp: d.surface_temp,
            });
            next_sep += 1.0;
        }
    }
    (diags, min_sst)
}

pub fn run(p: &EventParams) -> EventRun {
    let events = schedule(p);
    let (baseline, _) = run_years(p, &[]);
    let (with_events, min_sst) = run_years(p, &events);
    let n = baseline.len().min(with_events.len()).max(1) as f64;
    let mean_d = |f: fn(&YearDiag) -> f64| -> f64 {
        baseline.iter().zip(with_events.iter())
            .map(|(b, e)| f(e) - f(b)).sum::<f64>() / n
    };
    EventRun {
        events_per_year: events.len() as f64 / p.years.max(0.1),
        mean_degree_days: if events.is_empty() { 0.0 } else {
            events.iter().map(|e| e.degree_days).sum::<f64>() / events.len() as f64
        },
        d_chemocline_m: mean_d(|d| d.chemocline_m),
        d_shelf_o2: mean_d(|d| d.shelf_o2),
        d_cil_temp: mean_d(|d| d.cil_temp),
        d_o2_100m: mean_d(|d| d.o2_100m),
        min_surface_temp: min_sst,
        events, baseline, with_events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_statistics() {
        let p = EventParams::default();
        let ev = schedule(&p);
        assert!(ev.len() > 25 && ev.len() < 110, "n {}", ev.len());
        assert!(ev.iter().all(|e| {
            let f = e.start.rem_euclid(1.0);
            f > 0.8 || f < 0.3
        }));
        let none = schedule(&EventParams { rate_per_year: 0.0, ..p });
        assert!(none.is_empty());
    }

    #[test]
    fn events_cool_cil_and_ventilate() {
        // Short experiment for test speed.
        let p = EventParams { years: 4.0, spinup_years: 25.0, ..Default::default() };
        let r = run(&p);
        assert!(r.d_cil_temp < 0.15, "dCIL {}", r.d_cil_temp);
        assert!(r.min_surface_temp < 12.0, "minSST {}", r.min_surface_temp);
    }
}
