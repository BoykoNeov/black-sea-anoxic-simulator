//! History matching: constrain the parameter ensemble against
//! observed anchors, instead of trusting the prior ranges alone.
//!
//! For each anchor we compute an implausibility
//!   I = |model - observed| / sqrt(sigma_obs^2 + sigma_discrepancy^2)
//! where sigma_discrepancy is an explicit allowance for structural
//! model error (1-D columns, parameterised transport, stylised
//! forcing). A member is retained ("not ruled out yet", NROY) if its
//! worst anchor implausibility is below the cutoff (3 by default,
//! the usual history-matching choice). Retained members then give
//! observation-constrained bands for the futures.
//!
//! Anchors come from the shared 1950-2025 history (identical forcing
//! on all three future paths), so one scoring applies to every path:
//! September values of 1988 and 2025, and the ship and float casts of
//! 1955-2024 on density layers (D98). Observed values are the literature ranges
//! in docs/PHYSICS.md; sigmas combine observational spread with a
//! judgement-based discrepancy allowance. This is not a posterior:
//! retained members are "not implausible", not "probable".

use crate::config::Uncertain;
use crate::diagnostics::suboxic_thickness;
use crate::ensemble::MemberResult;
use crate::model::Model;
use crate::observed::{O2_LAYERS, O2_ON_LAYERS, SUBOXIC};
use crate::state::Column;

/// What a timeline member shows where the casts were taken: means over the
/// same periods, on the same density layers (D98).
#[derive(Debug, Clone, Default)]
pub struct CastRecord {
    /// Oxygen, umol/kg, in the order of `O2_ON_LAYERS`.
    pub o2: [[f64; 6]; 9],
    /// Suboxic layer, m, in the order of `SUBOXIC`.
    pub suboxic: [f64; 5],
    /// Sigma-t at which sulfide reaches 3 umol/kg in September 2022.
    pub sulfide_sigma: f64,
}

/// First value of `y` where `x`, searched downward from index `from`,
/// exceeds `limit`; the bottom value if it never does.
fn at_crossing(x: &[f64], y: &[f64], limit: f64, from: usize) -> f64 {
    let Some(i) = (from.max(1)..x.len()).find(|&i| x[i] > limit) else {
        return y[y.len() - 1];
    };
    let t = ((limit - x[i - 1]) / (x[i] - x[i - 1])).max(0.0);
    y[i - 1] + t * (y[i] - y[i - 1])
}

impl CastRecord {
    /// Sigma-t at which sulfide reaches 3 umol/kg, below 40 m.
    pub fn sulfide_onset(b: &Column) -> f64 {
        let from = b.grid.z.iter().position(|&z| z > 40.0).unwrap_or(1);
        at_crossing(&b.h2s, &b.sigma(), 3.0, from)
    }

    /// Add one year of a timeline: oxygen as the mean of March and September,
    /// the suboxic layer in September. Leaves the model in September.
    pub fn sample_year(&mut self, m: &mut Model, year: i64) {
        for season in [0.20, 0.70] {
            m.run_until(year as f64 + season);
            let period = O2_ON_LAYERS.iter().position(|p| (p.0..=p.1).contains(&year));
            let Some(k) = period else { continue };
            let weight = 0.5 / (O2_ON_LAYERS[k].1 - O2_ON_LAYERS[k].0 + 1) as f64;
            let sigma = m.basin.sigma();
            for (mean, layer) in self.o2[k].iter_mut().zip(O2_LAYERS) {
                *mean += weight * at_crossing(&sigma, &m.basin.o2, layer, 1);
            }
        }
        let b = &m.basin;
        if let Some(k) = SUBOXIC.iter().position(|p| (p.0..=p.1).contains(&year)) {
            self.suboxic[k] += suboxic_thickness(&b.grid, &b.o2, &b.h2s)
                / (SUBOXIC[k].1 - SUBOXIC[k].0 + 1) as f64;
        }
        if year == 2022 { self.sulfide_sigma = Self::sulfide_onset(b); }
    }

    /// Rms misfit of oxygen over the periods starting in `from..=to`, in units
    /// of 4 umol/kg + 20% of the measured value.
    pub fn o2_misfit(&self, from: i64, to: i64) -> f64 {
        let (mut sum, mut n) = (0.0, 0.0);
        for (model, period) in self.o2.iter().zip(&O2_ON_LAYERS) {
            if !(from..=to).contains(&period.0) { continue; }
            for (v, seen) in model.iter().zip(&period.2) {
                sum += ((v - seen) / (4.0 + 0.2 * seen)).powi(2);
                n += 1.0;
            }
        }
        (sum / n).sqrt()
    }

    /// Mean absolute misfit of the suboxic layer, m.
    pub fn suboxic_misfit(&self) -> f64 {
        self.suboxic.iter().zip(&SUBOXIC).map(|(v, p)| (v - p.2).abs()).sum::<f64>()
            / SUBOXIC.len() as f64
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    pub name: &'static str,
    pub observed: f64,
    pub sigma_obs: f64,
    pub sigma_discrepancy: f64,
    pub extract: fn(&MemberResult) -> Option<f64>,
}

impl Anchor {
    pub fn sigma(&self) -> f64 {
        (self.sigma_obs.powi(2) + self.sigma_discrepancy.powi(2)).sqrt()
    }
    /// Decimals that show both the value and its error.
    pub fn decimals(&self) -> usize { if self.sigma() < 0.5 { 2 } else { 1 } }
    pub fn implausibility(&self, m: &MemberResult) -> Option<f64> {
        (self.extract)(m).map(|v| (v - self.observed).abs() / self.sigma())
    }
}

// The chemocline is the sulfide boundary at sigma-t 16.10-16.20, which lies
// at 117-127 m in the float profiles of 2020-2024; the cold layer is their
// mean at 60-75 m (docs/OBSERVED.md).
pub const ANCHORS: &[Anchor] = &[
    Anchor { name: "chemocline 2025 (m)", observed: 125.0,
             sigma_obs: 15.0, sigma_discrepancy: 12.0,
             extract: |m| m.diag_2025.map(|d| d.chemocline_m) },
    Anchor { name: "bottom H2S 2025 (umol/kg)", observed: 375.0,
             sigma_obs: 25.0, sigma_discrepancy: 20.0,
             extract: |m| m.diag_2025.map(|d| d.bottom_h2s) },
    Anchor { name: "anoxic volume 2025 (%)", observed: 90.0,
             sigma_obs: 1.5, sigma_discrepancy: 1.5,
             extract: |m| m.diag_2025.map(|d| 100.0 * d.anoxic_volume_fraction) },
    Anchor { name: "CIL core temp 2025 (C)", observed: 8.6,
             sigma_obs: 0.4, sigma_discrepancy: 0.35,
             extract: |m| m.diag_2025.map(|d| d.cil_core_temp) },
    Anchor { name: "deep temp 2025 (C)", observed: 9.0,
             sigma_obs: 0.1, sigma_discrepancy: 0.15,
             extract: |m| m.diag_2025.map(|d| d.deep_temp) },
    Anchor { name: "deep salinity 2025", observed: 22.3,
             sigma_obs: 0.15, sigma_discrepancy: 0.18,
             extract: |m| m.diag_2025.map(|d| d.deep_sal) },
    Anchor { name: "O2 at 150 m 2025 (umol/kg)", observed: 0.0,
             sigma_obs: 3.0, sigma_discrepancy: 4.0,
             extract: |m| m.diag_2025.map(|d| d.o2_at_150m) },
    Anchor { name: "shelf bottom O2 Sep 2025 (umol/kg)", observed: 90.0,
             sigma_obs: 35.0, sigma_discrepancy: 28.0,
             extract: |m| m.diag_2025.map(|d| d.shelf_bottom_o2) },
    Anchor { name: "shelf bottom O2 Sep 1988 (umol/kg)", observed: 10.0,
             sigma_obs: 12.0, sigma_discrepancy: 12.0,
             extract: |m| m.diag_1988.map(|d| d.shelf_bottom_o2) },
    Anchor { name: "coast bottom O2 2025 (umol/kg)", observed: 180.0,
             sigma_obs: 25.0, sigma_discrepancy: 25.0,
             extract: |m| m.diag_2025.map(|d| d.coast_bottom_o2) },
    Anchor { name: "surface pH 2025", observed: 8.15,
             sigma_obs: 0.05, sigma_discrepancy: 0.08,
             extract: |m| m.diag_2025.map(|d| d.surface_ph) },
    // Casts of 1955-2024 (D98). Two of them are misfits over many periods, so
    // the observed value is 0. At the default cutoff of 3 the limits are those
    // of D96 and D97: 16.10 +/- 0.15, 11 m and 2 error units.
    Anchor { name: "sulfide onset 2022 (sigma-t)", observed: 16.10,
             sigma_obs: 0.03, sigma_discrepancy: 0.04,
             extract: |m| m.casts.as_ref().map(|c| c.sulfide_sigma) },
    Anchor { name: "suboxic layer misfit 1980-2024 (m)", observed: 0.0,
             sigma_obs: 2.0, sigma_discrepancy: 3.07,
             extract: |m| m.casts.as_ref().map(|c| c.suboxic_misfit()) },
    Anchor { name: "O2 on density layers, misfit 1955-2024", observed: 0.0,
             sigma_obs: 0.35, sigma_discrepancy: 0.567,
             extract: |m| m.casts.as_ref().map(|c| c.o2_misfit(1955, 2024)) },
];

/// Per-anchor implausibilities for one member (timeline mode only).
pub fn implausibilities(m: &MemberResult) -> Vec<(&'static str, f64)> {
    ANCHORS.iter()
        .filter_map(|a| a.implausibility(m).map(|i| (a.name, i)))
        .collect()
}

pub fn max_implausibility(m: &MemberResult) -> f64 {
    implausibilities(m).into_iter().map(|(_, i)| i)
        .fold(0.0, f64::max)
}

/// Below this many retained members the p10-p90 bands are mostly chance.
pub const FEW_RETAINED: usize = 15;

/// Indices of members not ruled out at the given cutoff.
pub fn retained_indices(members: &[MemberResult], cutoff: f64) -> Vec<usize> {
    members.iter().enumerate()
        .filter(|(_, m)| max_implausibility(m) < cutoff)
        .map(|(i, _)| i).collect()
}

/// For each parameter: (name, prior low, prior high, retained low,
/// retained high, retained median). Shows what the observations
/// actually teach about each parameter.
pub fn parameter_constraints(
    members: &[MemberResult], retained: &[usize],
) -> Vec<(&'static str, f64, f64, f64, f64, f64)> {
    (0..Uncertain::N).map(|dim| {
        let (name, lo, hi, _) = Uncertain::RANGES[dim];
        let mut vals: Vec<f64> = retained.iter()
            .map(|&i| members[i].uncertain.values()[dim]).collect();
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (rlo, rhi, rmed) = if vals.is_empty() {
            (f64::NAN, f64::NAN, f64::NAN)
        } else {
            (vals[0], vals[vals.len() - 1],
             crate::ensemble::percentile(&vals, 0.5))
        };
        (name, lo, hi, rlo, rhi, rmed)
    }).collect()
}

/// Wave-2 refocusing: sample new members by Latin hypercube inside
/// the retained parameter bounding box (expanded slightly toward the
/// prior, so the box can still grow where the cutoff was marginal).
pub fn refocus_samples(
    members: &[MemberResult], retained: &[usize], count: usize, seed: u64,
) -> Vec<Uncertain> {
    let cons = parameter_constraints(members, retained);
    crate::ensemble::latin_hypercube(count, seed).into_iter().map(|u| {
        let mut v = [0.0; Uncertain::N];
        for dim in 0..Uncertain::N {
            let (_, plo, phi, rlo, rhi, _) = cons[dim];
            let log = Uncertain::RANGES[dim].3;
            // Expand retained box by 15% of prior width, clipped to prior.
            let (mut lo, mut hi) = if log {
                ((rlo.ln() - 0.15 * (phi.ln() - plo.ln())).exp().max(plo),
                 (rhi.ln() + 0.15 * (phi.ln() - plo.ln())).exp().min(phi))
            } else {
                ((rlo - 0.15 * (phi - plo)).max(plo),
                 (rhi + 0.15 * (phi - plo)).min(phi))
            };
            if !(lo < hi) { lo = plo; hi = phi; }
            v[dim] = if log {
                (lo.ln() + u[dim] * (hi.ln() - lo.ln())).exp()
            } else {
                lo + u[dim] * (hi - lo)
            };
        }
        Uncertain::from_values(v)
    }).collect()
}
