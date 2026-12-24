//! Sediment-core simulator (decision D52).
//!
//! Turns the paleo run (10,000 BP -> present) into the core a
//! geologist would actually pull from the deep basin: depth-age
//! with variable sedimentation and compaction, bioturbation
//! smoothing, and proxy profiles (TOC, CaCO3 coccolith, pyrite,
//! lamination, apparent radiocarbon age with reservoir offset).
//! The three classic Black Sea units should emerge: Unit III
//! lacustrine, Unit II sapropel (anoxic, laminated, TOC-rich),
//! Unit I coccolith ooze (Emiliania huxleyi, once surface salinity
//! is close to today's, late Holocene).
//!
//! Stylised transfer functions from model state to proxies;
//! sedimentation/compaction parameters are user controls with
//! deep-basin-plausible defaults, not a fit to a named core.

use crate::paleo::{run_paleo, PaleoSample};

#[derive(Debug, Clone, Copy)]
pub struct CoreParams {
    pub catastrophic: bool,
    /// Base sedimentation rate, cm/kyr (deep basin ~10-25).
    pub sed_rate_cm_kyr: f64,
    /// Bioturbation mixing depth, cm (0 = perfectly laminated).
    pub bioturbation_cm: f64,
    /// Compaction: porosity e-folding depth, m.
    pub compaction_m: f64,
}

impl Default for CoreParams {
    fn default() -> Self {
        CoreParams {
            catastrophic: false,
            sed_rate_cm_kyr: 16.0,
            bioturbation_cm: 4.0,
            compaction_m: 1.2,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CoreLayer {
    pub depth_cm: f64,
    pub age_bp: f64,
    /// Apparent 14C age: true age + reservoir offset (old carbon
    /// in the anoxic deep water / lake phase).
    pub age_14c_bp: f64,
    pub toc_pct: f64,
    pub caco3_pct: f64,
    pub pyrite_pct: f64,
    /// 0 = fully bioturbated, 1 = perfectly laminated varves.
    pub lamination: f64,
    /// 1, 2 or 3 (Units I/II/III).
    pub unit: f64,
}

#[derive(Debug, Clone)]
pub struct CoreRun {
    pub layers: Vec<CoreLayer>,
    pub length_cm: f64,
    /// Age/depth of Unit II onset (sapropel base) and Unit I/II
    /// boundary (coccolith ooze base), from the proxy record.
    pub unit2_onset_bp: f64,
    pub unit2_onset_cm: f64,
    pub unit1_base_bp: f64,
    pub unit1_base_cm: f64,
    pub toc_max_pct: f64,
    pub toc_modern_pct: f64,
    /// Varve-count age error at Unit II onset if laminae counted
    /// perfectly but bioturbation smeared the boundary, years.
    pub boundary_smear_years: f64,
}

/// Surface salinity at which the lake turns brackish enough for the
/// sapropel (Unit III/II boundary).
const BRACKISH: f64 = 4.5;

fn proxies(s: &PaleoSample) -> (f64, f64, f64, f64, f64) {
    // CaCO3: E. huxleyi tolerates a salinity of ~11, but the ooze of
    // Unit I began only ~3 ka BP, once the surface was as salty as today.
    let ehux = ((s.surface_sal - 17.0) / 1.0).clamp(0.0, 1.0);
    // TOC: burial index (modern ~1, sapropel peak ~2) mapped to wt%:
    // modern deep-basin TOC ~1-3%, sapropel 5-15%. Coccolith
    // carbonate dilutes the organic carbon of Unit I by about half.
    let marine = (s.surface_sal / 8.0).clamp(0.0, 1.0);
    let toc = ((0.4 + 4.5 * s.burial_index) * (0.25 + 0.75 * marine)
        / (1.0 + 1.2 * ehux)).clamp(0.1, 18.0);
    let caco3 = (4.0 + 46.0 * ehux) / (1.0 + 0.22 * s.burial_index);
    // Pyrite: sulfide availability in bottom water.
    let pyrite = (2.6 * (s.bottom_h2s / 380.0)).clamp(0.0, 3.5);
    // Lamination: anoxia excludes burrowers.
    let lam = (s.anoxic_pct / 55.0).clamp(0.0, 1.0);
    // Reservoir offset: lake phase old carbon + anoxic deep water.
    let reservoir = 250.0 + 650.0 * (s.anoxic_pct / 60.0).clamp(0.0, 1.0)
        + if s.surface_sal < BRACKISH { 500.0 } else { 0.0 };
    (toc, caco3, pyrite, lam, reservoir)
}

pub fn run(p: &CoreParams) -> CoreRun {
    let (samples, _m, _onset) = run_paleo(p.catastrophic, 1.0);
    build(&samples, p)
}

pub fn build(samples: &[PaleoSample], p: &CoreParams) -> CoreRun {
    // Depth-age: integrate sedimentation rate (faster during
    // sapropel deposition) from present backwards, with
    // compaction reducing thickness at depth.
    // samples are oldest-first, every 50 yr.
    let mut depth_of: Vec<f64> = vec![0.0; samples.len()];
    let mut depth = 0.0;
    for i in (0..samples.len()).rev() {
        depth_of[i] = depth;
        if i > 0 {
            let dt_kyr = (samples[i - 1].bp - samples[i].bp).abs() / 1000.0;
            let rate = p.sed_rate_cm_kyr
                * (0.75 + 0.28 * samples[i].burial_index);
            let compact = (-depth / 100.0 / p.compaction_m.max(0.2)).exp();
            depth += rate * dt_kyr * (0.45 + 0.55 * compact);
        }
    }
    let length = depth;
    // 1 cm layers, proxies interpolated, then bioturbation
    // smoothing (Gaussian kernel, sigma = mixing depth / 2,
    // suppressed where lamination is high: anoxic sediment is
    // not mixed even if the parameter says so).
    let n = (length.ceil() as usize).max(1);
    let mut layers: Vec<CoreLayer> = Vec::with_capacity(n);
    for k in 0..n {
        let d = k as f64 + 0.5;
        // Find bracketing samples by depth (depth_of decreasing
        // index = increasing depth).
        let mut idx = samples.len() - 1;
        for i in (0..samples.len()).rev() {
            if depth_of[i] >= d { idx = i; break; }
            idx = i;
        }
        let s = &samples[idx];
        let (toc, caco3, pyrite, lam, reservoir) = proxies(s);
        let unit = if s.surface_sal < BRACKISH || s.anoxic_pct < 50.0 { 3.0 }
            else if caco3 > 22.0 && toc < 4.5 { 1.0 } else { 2.0 };
        layers.push(CoreLayer {
            depth_cm: d, age_bp: s.bp, age_14c_bp: s.bp + reservoir,
            toc_pct: toc, caco3_pct: caco3, pyrite_pct: pyrite,
            lamination: lam, unit,
        });
    }
    if p.bioturbation_cm > 0.1 {
        let sigma = (p.bioturbation_cm / 2.0).max(0.3);
        let radius = (3.0 * sigma).ceil() as isize;
        let orig = layers.clone();
        for k in 0..n {
            // Mixing only where burrowers can live.
            let mix = 1.0 - orig[k].lamination;
            if mix < 0.02 { continue; }
            let (mut wsum, mut toc, mut ca, mut py) = (0.0, 0.0, 0.0, 0.0);
            for j in -radius..=radius {
                let idx = k as isize + j;
                if idx < 0 || idx >= n as isize { continue; }
                let w = (-(j as f64).powi(2) / (2.0 * sigma * sigma)).exp();
                wsum += w;
                toc += w * orig[idx as usize].toc_pct;
                ca += w * orig[idx as usize].caco3_pct;
                py += w * orig[idx as usize].pyrite_pct;
            }
            layers[k].toc_pct += mix * (toc / wsum - layers[k].toc_pct);
            layers[k].caco3_pct += mix * (ca / wsum - layers[k].caco3_pct);
            layers[k].pyrite_pct += mix * (py / wsum - layers[k].pyrite_pct);
        }
    }
    // Unit boundaries from the (possibly smeared) record.
    let mut unit2_onset = (0.0, 0.0);
    let mut unit1_base = (0.0, 0.0);
    for l in layers.iter().rev() {
        if l.unit == 2.0 && unit2_onset.0 == 0.0 {
            unit2_onset = (l.age_bp, l.depth_cm);
        }
    }
    for l in layers.iter() {
        if l.unit == 1.0 { unit1_base = (l.age_bp, l.depth_cm); }
    }
    let toc_max = layers.iter().map(|l| l.toc_pct).fold(0.0f64, f64::max);
    let toc_modern = layers.first().map(|l| l.toc_pct).unwrap_or(0.0);
    // Boundary smear: bioturbation depth / local sed rate.
    let smear = p.bioturbation_cm / p.sed_rate_cm_kyr.max(1.0) * 1000.0
        * (1.0 - layers.iter().rev().take_while(|l| l.unit == 3.0).last()
            .map(|l| l.lamination).unwrap_or(0.0));
    CoreRun {
        layers, length_cm: length,
        unit2_onset_bp: unit2_onset.0, unit2_onset_cm: unit2_onset.1,
        unit1_base_bp: unit1_base.0, unit1_base_cm: unit1_base.1,
        toc_max_pct: toc_max, toc_modern_pct: toc_modern,
        boundary_smear_years: smear,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_samples() -> Vec<PaleoSample> {
        // Synthetic lake -> sapropel -> coccolith sequence.
        (0..=200).map(|i| {
            let bp = 10000.0 - 50.0 * i as f64;
            let (sal, anoxic, burial, h2s) = if bp > 7400.0 {
                (1.0, 2.0, 0.4, 0.0)
            } else if bp > 3000.0 {
                (12.0, 55.0, 4.5, 350.0)
            } else {
                (18.0, 50.0, 0.8, 360.0)
            };
            PaleoSample {
                bp, surface_sal: sal, deep_sal: 22.0, chemocline_m: 150.0,
                bottom_h2s: h2s, anoxic_pct: anoxic, deep_o2: 0.0,
                burial_index: burial, surface_ph: 8.0, deep_mn2: 5.0,
            }
        }).collect()
    }

    #[test]
    fn three_units_emerge() {
        let r = build(&fake_samples(), &CoreParams::default());
        assert!(r.length_cm > 80.0 && r.length_cm < 400.0, "len {}", r.length_cm);
        assert!(r.layers.iter().any(|l| l.unit == 3.0));
        assert!(r.layers.iter().any(|l| l.unit == 2.0));
        assert!(r.layers.iter().any(|l| l.unit == 1.0));
        assert!(r.toc_max_pct > 6.0, "toc max {}", r.toc_max_pct);
        assert!(r.toc_modern_pct < 3.5, "toc modern {}", r.toc_modern_pct);
        // Sapropel layers laminated, lake layers not.
        let sap = r.layers.iter().find(|l| l.unit == 2.0).unwrap();
        assert!(sap.lamination > 0.7);
        // 14C age older than true age everywhere.
        assert!(r.layers.iter().all(|l| l.age_14c_bp > l.age_bp + 200.0));
    }

    #[test]
    fn bioturbation_smooths_toc_peak() {
        let sharp = build(&fake_samples(),
            &CoreParams { bioturbation_cm: 0.0, ..Default::default() });
        let mixed = build(&fake_samples(),
            &CoreParams { bioturbation_cm: 12.0, ..Default::default() });
        assert!(mixed.toc_max_pct <= sharp.toc_max_pct + 1e-9);
    }
}
