//! Parameter-ensemble / uncertainty runs.
//!
//! Latin-hypercube sampling over the uncertain parameters in
//! [`Uncertain::RANGES`], each member integrated independently
//! (in parallel across CPU cores, std threads only). Outputs are
//! percentile bands (p10/p50/p90) and Spearman rank sensitivities —
//! which uncertain parameter actually moves which output.
//!
//! Ranges are judgement-based plausible ranges, not posteriors; the
//! spread is parameter uncertainty only, not structural or forcing
//! uncertainty. Sampling is seeded and reproducible: the same seed
//! and member count always give the same ensemble, on any machine,
//! regardless of thread count.

use crate::config::{Params, Scenario, TimelinePath, Uncertain};
use crate::diagnostics::{wreck_integrity, Diagnostics};
use crate::history::CastRecord;
use crate::model::Model;

/// SplitMix64: small, fast, deterministic. Good enough for LHS jitter.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self { Rng(seed ^ 0x9E37_79B9_7F4A_7C15) }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Latin hypercube: `members` points in unit space, each of the
/// `Uncertain::N` dimensions stratified into `members` equal-probability bins.
pub fn latin_hypercube(members: usize, seed: u64) -> Vec<[f64; Uncertain::N]> {
    let mut rng = Rng::new(seed);
    let mut pts = vec![[0.0; Uncertain::N]; members];
    for dim in 0..Uncertain::N {
        // Random permutation of bins (Fisher-Yates), jitter inside bin.
        let mut bins: Vec<usize> = (0..members).collect();
        for i in (1..members).rev() {
            let j = (rng.unit() * (i + 1) as f64) as usize;
            bins.swap(i, j.min(i));
        }
        for (m, &b) in bins.iter().enumerate() {
            pts[m][dim] = (b as f64 + rng.unit()) / members as f64;
        }
    }
    pts
}

#[derive(Debug, Clone, Copy)]
pub enum EnsembleMode {
    /// Fixed scenario forcing for `years`, September diagnostics.
    Scenario { scenario: Scenario, years: f64 },
    /// 1950-2100 timeline path, September samples every year.
    Timeline { path: TimelinePath, rim: f64, variability: f64 },
}

#[derive(Debug, Clone)]
pub struct MemberResult {
    pub uncertain: Uncertain,
    /// Final September diagnostics.
    pub diag: Diagnostics,
    pub roman_wreck: f64,
    /// Timeline mode: (year, chemocline, shelf O2, bottom H2S) each Sep.
    pub series: Vec<(f64, f64, f64, f64)>,
    /// Timeline mode: September diagnostics in 1988 (eutrophication
    /// peak) and 2025 (present day), for history matching.
    pub diag_1988: Option<Diagnostics>,
    pub diag_2025: Option<Diagnostics>,
    /// Timeline mode: what the ship and float casts measured.
    pub casts: Option<CastRecord>,
    /// Fraction of Septembers 2070-2099 with shelf O2 < 60
    /// (meaningful with interannual variability; else 0 or 1).
    pub hypoxic_year_frac: f64,
}

impl MemberResult {
    /// Chemocline in 2099 minus 2025, m: the uncertainty of the future
    /// without that of today's depth. None for a scenario run.
    pub fn chemocline_change(&self) -> Option<f64> {
        self.diag_2025.map(|d| self.diag.chemocline_m - d.chemocline_m)
    }
}

fn run_member(mode: EnsembleMode, uncertain: Uncertain, member_seed: u64) -> MemberResult {
    let mut series = Vec::new();
    let (mut diag_1988, mut diag_2025) = (None, None);
    let mut casts = None;
    let m = match mode {
        EnsembleMode::Scenario { scenario, years } => {
            let mut m = Model::new(scenario.params());
            m.uncertain = uncertain;
            m.run_years(years);
            // Advance to September of the current/next year.
            let frac = m.year.rem_euclid(1.0);
            let delta = if frac < 0.70 { 0.70 - frac } else { 1.70 - frac };
            m.run_years(delta);
            m
        }
        EnsembleMode::Timeline { path, rim, variability } => {
            let mut m = Model::timeline(path, rim);
            m.uncertain = uncertain;
            if variability > 0.0 {
                m.set_variability(variability, member_seed);
            }
            let mut record = CastRecord::default();
            for yr in 1950..=2099 {
                record.sample_year(&mut m, yr);
                let d = Diagnostics::of(&m);
                series.push((yr as f64 + 0.70, d.chemocline_m,
                             d.shelf_bottom_o2, d.bottom_h2s));
                if yr == 1988 { diag_1988 = Some(d); }
                if yr == 2025 { diag_2025 = Some(d); }
            }
            casts = Some(record);
            m
        }
    };
    let diag = Diagnostics::of(&m);
    let roman_wreck = wreck_integrity(&m, 210.0, 1925.0, false);
    let late: Vec<f64> = series.iter()
        .filter(|r| r.0 >= 2070.0).map(|r| r.2).collect();
    let hypoxic_year_frac = if late.is_empty() { 0.0 } else {
        late.iter().filter(|&&v| v < 60.0).count() as f64 / late.len() as f64
    };
    MemberResult { uncertain, diag, roman_wreck, series, diag_1988,
                   diag_2025, casts, hypoxic_year_frac }
}

/// Run the whole ensemble. Members are split across available cores;
/// results come back in member order, identical for any thread count.
pub fn run_ensemble(mode: EnsembleMode, members: usize, seed: u64) -> Vec<MemberResult> {
    let samples: Vec<Uncertain> = latin_hypercube(members, seed)
        .into_iter().map(Uncertain::from_unit).collect();
    run_samples(mode, samples)
}

/// Run an explicit list of parameter sets (history-matching waves).
pub fn run_samples(mode: EnsembleMode, samples: Vec<Uncertain>) -> Vec<MemberResult> {
    let members = samples.len();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get()).unwrap_or(1).min(members.max(1));
    if threads <= 1 {
        return samples.into_iter().enumerate()
            .map(|(i, u)| run_member(mode, u, 0xB529_7A4D + i as u64)).collect();
    }
    let chunk = members.div_ceil(threads);
    std::thread::scope(|scope| {
        let indexed: Vec<(usize, Uncertain)> = samples.into_iter().enumerate().collect();
        let handles: Vec<_> = indexed.chunks(chunk).map(|group| {
            let group: Vec<(usize, Uncertain)> = group.to_vec();
            scope.spawn(move || {
                group.into_iter()
                    .map(|(i, u)| run_member(mode, u, 0xB529_7A4D + i as u64))
                    .collect::<Vec<_>>()
            })
        }).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Deterministic (identity-uncertainty) reference member.
pub fn deterministic(mode: EnsembleMode) -> MemberResult {
    run_member(mode, Uncertain::default(), 0xB529_7A4D)
}

/// Linear-interpolated percentile of a sample (q in 0..1).
pub fn percentile(values: &[f64], q: f64) -> f64 {
    assert!(!values.is_empty());
    let mut v: Vec<f64> = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pos = q * (v.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(v.len() - 1);
    v[lo] + (pos - lo as f64) * (v[hi] - v[lo])
}

pub fn band(values: &[f64]) -> (f64, f64, f64) {
    (percentile(values, 0.10), percentile(values, 0.50), percentile(values, 0.90))
}

fn ranks(values: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..values.len()).collect();
    idx.sort_by(|&a, &b| values[a].partial_cmp(&values[b]).unwrap());
    let mut r = vec![0.0; values.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && values[idx[j + 1]] == values[idx[i]] { j += 1; }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j { r[idx[k]] = avg; }
        i = j + 1;
    }
    r
}

/// Spearman rank correlation in [-1, 1]: monotonic sensitivity of an
/// output to a sampled parameter, robust to nonlinearity/outliers.
pub fn spearman(x: &[f64], y: &[f64]) -> f64 {
    let (rx, ry) = (ranks(x), ranks(y));
    let n = x.len() as f64;
    let (mx, my) = (rx.iter().sum::<f64>() / n, ry.iter().sum::<f64>() / n);
    let (mut cov, mut vx, mut vy) = (0.0, 0.0, 0.0);
    for i in 0..x.len() {
        cov += (rx[i] - mx) * (ry[i] - my);
        vx += (rx[i] - mx).powi(2);
        vy += (ry[i] - my).powi(2);
    }
    if vx == 0.0 || vy == 0.0 { 0.0 } else { cov / (vx * vy).sqrt() }
}

/// Sensitivity of an output extractor to all parameters, sorted by
/// |rho| descending: (parameter name, rho).
pub fn sensitivities<F: Fn(&MemberResult) -> f64>(
    members: &[MemberResult], output: F,
) -> Vec<(&'static str, f64)> {
    let y: Vec<f64> = members.iter().map(&output).collect();
    let mut out: Vec<(&'static str, f64)> = (0..Uncertain::N).map(|dim| {
        let x: Vec<f64> = members.iter().map(|m| m.uncertain.values()[dim]).collect();
        (Uncertain::RANGES[dim].0, spearman(&x, &y))
    }).collect();
    out.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    out
}

/// Convenience: base params actually used by a scenario (for docs/CLI).
pub fn scenario_base(s: Scenario) -> Params { s.params() }
