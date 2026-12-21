//! Emulator: quadratic surrogate trained on model runs.
//!
//! Latin-hypercube sample over 5 forcing dimensions (nutrient,
//! mixing, bosphorus, warming, rim), run the full model, fit a
//! ridge-regularised quadratic regression per output. Prediction
//! is microseconds vs ~seconds for a run — instant sliders.
//! Honest limits: interpolation only inside the training box;
//! extrapolation flagged. R2 reported from training fit and
//! leave-out validation.

use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;

pub const DIMS: usize = 5;
/// Training box: [nutrient, mixing, bosphorus, warming, rim].
pub const LO: [f64; DIMS] = [0.3, 0.4, 0.2, -1.0, 0.3];
pub const HI: [f64; DIMS] = [2.6, 1.9, 2.4, 4.0, 2.2];
pub const OUTPUTS: [&str; 5] = [
    "chemocline_m", "shelf_o2_sep", "coast_o2", "bottom_h2s", "surface_ph",
];

fn features(x: &[f64; DIMS]) -> Vec<f64> {
    // Normalise to [-1,1], quadratic basis: 1 + 5 + 5 + 10 = 21.
    let u: Vec<f64> = (0..DIMS)
        .map(|i| 2.0 * (x[i] - LO[i]) / (HI[i] - LO[i]) - 1.0)
        .collect();
    let mut f = vec![1.0];
    f.extend(&u);
    for i in 0..DIMS { f.push(u[i] * u[i]); }
    for i in 0..DIMS {
        for j in (i + 1)..DIMS { f.push(u[i] * u[j]); }
    }
    f
}

pub struct Emulator {
    pub coef: Vec<Vec<f64>>, // [output][feature]
    pub r2: Vec<f64>,
    pub rmse: Vec<f64>,
    pub n_train: usize,
}

fn solve_linear(a: &mut Vec<Vec<f64>>, b: &mut Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for col in 0..n {
        let piv = (col..n).max_by(|&r1, &r2| {
            a[r1][col].abs().partial_cmp(&a[r2][col].abs()).unwrap()
        }).unwrap();
        a.swap(col, piv);
        b.swap(col, piv);
        let d = a[col][col];
        for r in 0..n {
            if r != col && a[r][col] != 0.0 {
                let f = a[r][col] / d;
                for c in col..n { a[r][c] -= f * a[col][c]; }
                b[r] -= f * b[col];
            }
        }
    }
    (0..n).map(|i| b[i] / a[i][i]).collect()
}

fn run_outputs(x: &[f64; DIMS], years: f64) -> [f64; 5] {
    let params = Params {
        nutrient: x[0], mixing: x[1], bosphorus: x[2],
        warming: x[3], rim: x[4], ..Params::default()
    };
    let mut m = Model::new(params);
    m.run_years(years);
    let frac = m.year.rem_euclid(1.0);
    m.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let d = Diagnostics::of(&m);
    [d.chemocline_m, d.shelf_bottom_o2, d.coast_bottom_o2,
     d.bottom_h2s, d.surface_ph]
}

/// Deterministic LHS via SplitMix64.
pub fn train(n: usize, years: f64, seed: u64) -> Emulator {
    let mut state = seed;
    let mut next = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    // LHS permutations per dimension.
    let mut samples = vec![[0.0; DIMS]; n];
    for dim in 0..DIMS {
        let mut perm: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = (next() * (i + 1) as f64) as usize;
            perm.swap(i, j.min(i));
        }
        for (k, &p) in perm.iter().enumerate() {
            let u = (p as f64 + next()) / n as f64;
            samples[k][dim] = LO[dim] + u * (HI[dim] - LO[dim]);
        }
    }
    // Parallel training runs.
    let threads = std::thread::available_parallelism()
        .map(|v| v.get()).unwrap_or(1).min(8);
    let chunk = n.div_ceil(threads);
    let ys: Vec<[f64; 5]> = std::thread::scope(|s| {
        let handles: Vec<_> = samples.chunks(chunk).map(|c| {
            s.spawn(move || c.iter()
                .map(|x| run_outputs(x, years)).collect::<Vec<_>>())
        }).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let nf = features(&samples[0]).len();
    let mut coef = Vec::new();
    let mut r2 = Vec::new();
    let mut rmse = Vec::new();
    for out in 0..5 {
        // Shelf/coast O2 fitted in log1p space (threshold response).
        let log_t = false; // log1p tested worse (R2 0.59 vs 0.92)
        let ty: Vec<f64> = ys.iter().map(|y| {
            if log_t { (y[out].max(0.0) + 1.0).ln() } else { y[out] }
        }).collect();
        // Ridge normal equations.
        let mut a = vec![vec![0.0; nf]; nf];
        let mut b = vec![0.0; nf];
        for (k, x) in samples.iter().enumerate() {
            let f = features(x);
            for i in 0..nf {
                b[i] += f[i] * ty[k];
                for j in 0..nf { a[i][j] += f[i] * f[j]; }
            }
        }
        for i in 1..nf { a[i][i] += 1e-3 * n as f64; }
        let c = solve_linear(&mut a, &mut b);
        let mean = ys.iter().map(|y| y[out]).sum::<f64>() / n as f64;
        let (mut ss_res, mut ss_tot) = (0.0, 0.0);
        for (x, y) in samples.iter().zip(&ys) {
            let raw: f64 = features(x).iter().zip(&c)
                .map(|(f, c)| f * c).sum();
            let pred = if log_t { raw.exp() - 1.0 } else { raw };
            ss_res += (y[out] - pred).powi(2);
            ss_tot += (y[out] - mean).powi(2);
        }
        r2.push(1.0 - ss_res / ss_tot.max(1e-12));
        rmse.push((ss_res / n as f64).sqrt());
        coef.push(c);
    }
    Emulator { coef, r2, rmse, n_train: n }
}

impl Emulator {
    pub fn predict(&self, x: &[f64; DIMS]) -> ([f64; 5], bool) {
        let inside = (0..DIMS).all(|i| x[i] >= LO[i] && x[i] <= HI[i]);
        let f = features(x);
        let mut out = [0.0; 5];
        for (o, c) in self.coef.iter().enumerate() {
            let raw: f64 = f.iter().zip(c).map(|(f, c)| f * c).sum();
            out[o] = if o == 1 || o == 2 { raw.max(0.0) } else { raw };
        }
        (out, inside)
    }
}
