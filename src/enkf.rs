//! Ensemble Kalman filter data assimilation.
//!
//! An ensemble of models with perturbed uncertain parameters is
//! integrated and periodically updated against the composite
//! observed profile (T/S/O2/H2S at observed depths) using the
//! stochastic EnKF (perturbed observations, Burgers et al. 1998).
//! State vector: basin temp/sal/o2/h2s at all grid levels.
//! Covariance localisation by depth distance avoids spurious
//! long-range updates. This is the research-grade upgrade over
//! nudging (assimilation.rs); see D34.

use crate::config::{Params, Uncertain};
use crate::ensemble::{latin_hypercube, Rng};
use crate::model::Model;
use crate::observed::{rmse, OBSERVED};

pub struct EnkfResult {
    pub members: usize,
    pub free_rmse_o2: f64,
    pub enkf_rmse_o2: f64,
    pub free_rmse_sal: f64,
    pub enkf_rmse_sal: f64,
    pub spread_o2_before: f64,
    pub spread_o2_after: f64,
}

fn gauss(rng: &mut Rng) -> f64 {
    // Box-Muller.
    let u1 = rng.unit().max(1e-12);
    let u2 = rng.unit();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

pub fn run_enkf(members: usize, years: f64, seed: u64) -> EnkfResult {
    let members = members.clamp(8, 64);
    let mut rng = Rng::new(seed);
    // Ensemble with LHS-style perturbed uncertain parameters.
    let samples = latin_hypercube(members, seed);
    let mut ens: Vec<Model> = samples.into_iter().map(|u| {
        let mut m = Model::new(Params::default());
        m.uncertain = Uncertain::from_unit(u);
        m.parallel_columns = false; // members already run in parallel
        m
    }).collect();
    let mut free = Model::new(Params::default());

    let obs_fields: [(usize, f64); 4] = [(1, 0.8), (2, 0.25), (3, 18.0), (4, 25.0)];
    // (field index into OBSERVED, obs error sigma)
    let mut spread_before = 0.0;
    let mut spread_after = 0.0;

    let cycles = years.round() as usize;
    for _cycle in 0..cycles {
        // Assimilate once per year, in September: the composite is a
        // late-summer profile.
        crate::par::par_for_each_mut(&mut ens, |m| {
            m.run_years(0.5);
            m.advance_to_september();
        });
        free.run_years(0.5);
        free.advance_to_september();
        spread_before = o2_spread(&ens);
        for &(field_idx, sigma) in &obs_fields {
            for obs in OBSERVED {
                let z_obs = obs.0;
                let y_obs = crate::observed::field(obs, field_idx);
                // Ensemble predicted observations.
                let hx: Vec<f64> = ens.iter().map(|m| {
                    let col = &m.basin;
                    let v = match field_idx {
                        1 => &col.temp, 2 => &col.sal,
                        3 => &col.o2, _ => &col.h2s,
                    };
                    col.grid.interp(v, z_obs)
                }).collect();
                let mean_hx = hx.iter().sum::<f64>() / members as f64;
                let var_hx = hx.iter().map(|v| (v - mean_hx).powi(2)).sum::<f64>()
                    / (members - 1) as f64;
                if var_hx < 1e-12 { continue; }
                // One perturbed observation per member, shared by all
                // levels it updates (Burgers et al. 1998).
                let innov: Vec<f64> = hx.iter()
                    .map(|h| y_obs + sigma * gauss(&mut rng) - h).collect();
                // Update every level of the same field with
                // depth localisation (150 m scale).
                let n = ens[0].basin.grid.n();
                for level in 0..n {
                    let z = ens[0].basin.grid.z[level];
                    let loc = (-((z - z_obs) / 150.0).powi(2)).exp();
                    if loc < 0.01 { continue; }
                    let state: Vec<f64> = ens.iter().map(|m| {
                        let col = &m.basin;
                        match field_idx {
                            1 => col.temp[level], 2 => col.sal[level],
                            3 => col.o2[level], _ => col.h2s[level],
                        }
                    }).collect();
                    let mean_s = state.iter().sum::<f64>() / members as f64;
                    let cov = state.iter().zip(&hx)
                        .map(|(s, h)| (s - mean_s) * (h - mean_hx)).sum::<f64>()
                        / (members - 1) as f64;
                    let gain = loc * cov / (var_hx + sigma * sigma);
                    if gain.abs() < 1e-9 { continue; }
                    for (k, m) in ens.iter_mut().enumerate() {
                        let innov = innov[k];
                        let col = &mut m.basin;
                        match field_idx {
                            1 => col.temp[level] += gain * innov,
                            2 => col.sal[level] += gain * innov,
                            3 => col.o2[level] = (col.o2[level] + gain * innov).max(0.0),
                            _ => col.h2s[level] = (col.h2s[level] + gain * innov).max(0.0),
                        }
                    }
                }
            }
        }
        spread_after = o2_spread(&ens);
    }

    // Ensemble mean profile RMSE.
    let n = ens[0].basin.grid.n();
    let mean_o2: Vec<f64> = (0..n).map(|i| {
        ens.iter().map(|m| m.basin.o2[i]).sum::<f64>() / members as f64
    }).collect();
    let mean_sal: Vec<f64> = (0..n).map(|i| {
        ens.iter().map(|m| m.basin.sal[i]).sum::<f64>() / members as f64
    }).collect();
    let z = &ens[0].basin.grid.z;
    EnkfResult {
        members,
        free_rmse_o2: rmse(&free.basin.grid.z, &free.basin.o2, 3),
        enkf_rmse_o2: rmse(z, &mean_o2, 3),
        free_rmse_sal: rmse(&free.basin.grid.z, &free.basin.sal, 2),
        enkf_rmse_sal: rmse(z, &mean_sal, 2),
        spread_o2_before: spread_before,
        spread_o2_after: spread_after,
    }
}

fn o2_spread(ens: &[Model]) -> f64 {
    // Mean ensemble std of O2 over observed depths.
    let mut acc = 0.0;
    for obs in OBSERVED {
        let vals: Vec<f64> = ens.iter()
            .map(|m| m.basin.grid.interp(&m.basin.o2, obs.0)).collect();
        let mean = vals.iter().sum::<f64>() / vals.len() as f64;
        let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
            / (vals.len() - 1) as f64;
        acc += var.sqrt();
    }
    acc / OBSERVED.len() as f64
}
