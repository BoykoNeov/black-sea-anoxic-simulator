//! Gradual vs catastrophic reconnection: core-signature test
//! (decision D57). Run both paleo styles through the sediment
//! core and ask which proxies actually discriminate them, and
//! by how much relative to bioturbation smearing.

use crate::sedcore::{run as core_run, CoreParams, CoreRun};

#[derive(Debug, Clone)]
pub struct FloodTest {
    pub gradual: CoreRun,
    pub catastrophic: CoreRun,
    /// Differences (catastrophic - gradual).
    pub d_unit2_onset_bp: f64,
    pub d_toc_max: f64,
    /// TOC transition width at Unit II base (cm between 25% and
    /// 75% of the step), each style: the sharpness discriminator.
    pub toc_width_gradual_cm: f64,
    pub toc_width_catastrophic_cm: f64,
    /// Apparent 14C jump across the boundary, years.
    pub c14_jump_gradual: f64,
    pub c14_jump_catastrophic: f64,
}

fn toc_width(r: &CoreRun) -> f64 {
    // Around Unit II onset depth, find depths where TOC crosses
    // 25%/75% between lake and sapropel levels.
    let onset = r.unit2_onset_cm;
    let near: Vec<_> = r.layers.iter()
        .filter(|l| (l.depth_cm - onset).abs() < 40.0).collect();
    if near.len() < 4 { return f64::NAN; }
    let lo = near.iter().map(|l| l.toc_pct).fold(f64::INFINITY, f64::min);
    let hi = near.iter().map(|l| l.toc_pct).fold(0.0f64, f64::max);
    let (q1, q3) = (lo + 0.25 * (hi - lo), lo + 0.75 * (hi - lo));
    let d_at = |target: f64| near.iter()
        .min_by(|a, b| (a.toc_pct - target).abs()
            .partial_cmp(&(b.toc_pct - target).abs()).unwrap())
        .map(|l| l.depth_cm).unwrap_or(onset);
    (d_at(q1) - d_at(q3)).abs()
}

fn c14_jump(r: &CoreRun) -> f64 {
    let onset = r.unit2_onset_cm;
    let above = r.layers.iter().filter(|l| l.depth_cm < onset - 3.0)
        .last();
    let below = r.layers.iter().find(|l| l.depth_cm > onset + 3.0);
    match (above, below) {
        (Some(a), Some(b)) => (b.age_14c_bp - a.age_14c_bp)
            - (b.age_bp - a.age_bp),
        _ => f64::NAN,
    }
}

pub fn run(bioturbation_cm: f64) -> FloodTest {
    let mut legs = crate::par::par_map(2, |i| core_run(&CoreParams {
        catastrophic: i == 1, bioturbation_cm, ..Default::default() }));
    let catastrophic = legs.pop().unwrap();
    let gradual = legs.pop().unwrap();
    compare(gradual, catastrophic)
}

/// Discriminators between two finished cores.
pub fn compare(gradual: CoreRun, catastrophic: CoreRun) -> FloodTest {
    FloodTest {
        d_unit2_onset_bp: catastrophic.unit2_onset_bp - gradual.unit2_onset_bp,
        d_toc_max: catastrophic.toc_max_pct - gradual.toc_max_pct,
        toc_width_gradual_cm: toc_width(&gradual),
        toc_width_catastrophic_cm: toc_width(&catastrophic),
        c14_jump_gradual: c14_jump(&gradual),
        c14_jump_catastrophic: c14_jump(&catastrophic),
        gradual, catastrophic,
    }
}
