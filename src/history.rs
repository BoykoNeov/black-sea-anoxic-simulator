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
//! Anchors are September values from the shared 1950-2025 history
//! (identical forcing on all three future paths), so one scoring
//! applies to every path. Observed values are the literature ranges
//! in docs/PHYSICS.md; sigmas combine observational spread with a
//! judgement-based discrepancy allowance. This is not a posterior:
//! retained members are "not implausible", not "probable".

use crate::config::Uncertain;
use crate::ensemble::MemberResult;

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
    (0..9).map(|dim| {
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
        let mut v = [0.0; 9];
        for dim in 0..9 {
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
        Uncertain {
            nutrient_scale: v[0], mixing_scale: v[1], bosphorus_scale: v[2],
            rim_scale: v[3], warming_offset: v[4], kz_scale: v[5],
            production_scale: v[6], martin_b: v[7], sediment_scale: v[8],
        }
    }).collect()
}
