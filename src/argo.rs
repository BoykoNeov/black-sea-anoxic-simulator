//! Virtual BGC-Argo float mode.
//!
//! A profiling float is deployed at a lon/lat, parks at depth,
//! drifts with a prescribed cyclonic Rim-Current gyre plus seeded
//! eddy diffusion, and profiles every `cycle_days` (Argo standard
//! 10 d) from the surface to its profile depth. Profiles sample
//! the model column the grid assigns to the float's position
//! (basin/shelf/coast), with optional seeded sensor noise and a
//! linear oxygen-optode drift, so the user sees what a float
//! would report vs the model's true profile and vs the composite
//! observed profile (docs/OBSERVED.md).
//!
//! Honest limits: drift is a prescribed gyre, not momentum
//! physics; columns are the 3-column model, so horizontal
//! structure is only shelf/coast/basin; sensor noise/drift are
//! stated assumptions, labelled in the UI. Real Black Sea Argo
//! floats park shallower than open-ocean 1000 m because the deep
//! basin is anoxic; park/profile depths are user controls here.

use crate::config::Params;
use crate::ensemble::Rng;
use crate::grid2d::{depth_at, kind_at};
use crate::model::Model;
use crate::observed::{field, OBSERVED};
use crate::state::{Column, ColumnKind};

/// Standard profile sample depths (m), dense through the
/// chemocline, Argo-like.
pub const PROFILE_DEPTHS: &[f64] = &[
    5.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0,
    100.0, 110.0, 120.0, 130.0, 140.0, 150.0, 175.0, 200.0,
    250.0, 300.0, 400.0, 500.0, 700.0, 1000.0, 1500.0, 2000.0,
];

#[derive(Debug, Clone, Copy)]
pub struct ArgoConfig {
    pub lon: f64,
    pub lat: f64,
    pub years: f64,
    pub cycle_days: f64,
    pub park_depth_m: f64,
    pub profile_depth_m: f64,
    pub seed: u64,
    /// Sensor noise on/off (seeded): T 0.02 C, S 0.01, O2 3,
    /// NO3 0.5 umol/kg (1-sigma, stated assumptions).
    pub sensor_noise: bool,
    /// Oxygen optode drift, umol/kg per year (linear, applied
    /// as a growing negative bias; 0 = perfect).
    pub o2_drift_per_year: f64,
    pub params: Params,
}

impl Default for ArgoConfig {
    fn default() -> Self {
        ArgoConfig {
            lon: 34.0, lat: 43.0, years: 3.0, cycle_days: 10.0,
            park_depth_m: 750.0, profile_depth_m: 1000.0, seed: 42,
            sensor_noise: true, o2_drift_per_year: 0.0,
            params: Params::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArgoCycle {
    pub day: f64,
    pub lon: f64,
    pub lat: f64,
    pub bottom_depth_m: f64,
    pub kind: ColumnKind,
    /// Sampled (reported) profile at PROFILE_DEPTHS truncated to
    /// min(profile depth, bottom): [z, temp, sal, o2, no3, ph].
    pub profile: Vec<[f64; 6]>,
    /// Chemocline estimated from the reported O2 profile
    /// (first depth O2 < 10, interpolated); NaN if none seen.
    pub chemocline_est_m: f64,
    /// True model chemocline that cycle (basin diagnostics def:
    /// first O2<5 & H2S>5 in the sampled column); NaN if none.
    pub chemocline_true_m: f64,
    pub surface_temp: f64,
    pub surface_sal: f64,
    pub o2_100m: f64,
    pub nitrate_max: f64,
    pub nitrate_max_depth_m: f64,
}

#[derive(Debug, Clone)]
pub struct ArgoMission {
    pub cycles: Vec<ArgoCycle>,
    /// RMSE of reported O2/T/S vs composite observed profile over
    /// all cycles and observed depths the float sampled.
    pub rmse_o2_vs_observed: f64,
    pub rmse_temp_vs_observed: f64,
    pub rmse_sal_vs_observed: f64,
    pub distance_km: f64,
}

fn column_for<'a>(m: &'a Model, kind: ColumnKind) -> &'a Column {
    match kind {
        ColumnKind::Basin => &m.basin,
        ColumnKind::Shelf => &m.shelf,
        ColumnKind::Coast => &m.coast,
    }
}

fn normal(rng: &mut Rng) -> f64 {
    let u1 = rng.unit().max(1e-12);
    let u2 = rng.unit();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// Cyclonic gyre drift (deg/day): tangential around (34E, 43N),
/// strongest at Rim-Current radius, weaker in the interior;
/// plus seeded eddy diffusion. Land cells repel: a step into a
/// land cell is rejected (float grounds / is pushed back).
fn drift_step(lon: f64, lat: f64, days: f64, rng: &mut Rng) -> (f64, f64) {
    let (cx, cy) = (34.0, 43.0);
    // Elliptical coordinates (sea is ~2x wider than tall).
    let dx = (lon - cx) / 5.5;
    let dy = (lat - cy) / 2.2;
    let r = (dx * dx + dy * dy).sqrt().clamp(0.05, 1.05);
    let theta = dy.atan2(dx);
    // Cyclonic angular drift: Rim-Current radius (r~0.85) laps in
    // ~400 days at park depth (~5 km/day); interior slower.
    let omega = 0.016 * (-((r - 0.85) / 0.45).powi(2)).exp() + 0.002;
    let theta2 = theta + omega * days;
    // Seeded eddy diffusion: small radial/angular jitter.
    let r2 = (r + 0.004 * days.sqrt() * normal(rng)).clamp(0.05, 1.02);
    let nlon = (cx + 5.5 * r2 * theta2.cos()
        + 0.004 * days.sqrt() * normal(rng)).clamp(27.6, 42.0);
    let nlat = (cy + 2.2 * r2 * theta2.sin()
        + 0.003 * days.sqrt() * normal(rng)).clamp(40.8, 46.6);
    if depth_at(nlon, nlat) <= 0.0 {
        (lon, lat) // grounded against coast; stay put this cycle
    } else {
        (nlon, nlat)
    }
}

fn chemocline_from_o2(profile: &[[f64; 6]]) -> f64 {
    for w in profile.windows(2) {
        if w[0][3] >= 10.0 && w[1][3] < 10.0 {
            let f = (w[0][3] - 10.0) / (w[0][3] - w[1][3]);
            return w[0][0] + f * (w[1][0] - w[0][0]);
        }
    }
    f64::NAN
}

fn chemocline_true(col: &Column) -> f64 {
    for i in 0..col.grid.n() {
        if col.o2[i] < 5.0 && col.h2s[i] > 5.0 {
            return col.grid.z[i];
        }
    }
    f64::NAN
}

/// Run a mission: 60-year modern spin-up, then drift/profile for
/// `years`. Deterministic for a given seed/config.
pub fn run_mission(cfg: &ArgoConfig) -> ArgoMission {
    let mut m = Model::new(cfg.params);
    m.run_years(60.0);
    let mut rng = Rng::new(cfg.seed);
    let (mut lon, mut lat) = (cfg.lon, cfg.lat);
    if depth_at(lon, lat) <= 0.0 { lon = 34.0; lat = 43.0; }
    let cycles_n = ((cfg.years * 365.25 / cfg.cycle_days).floor() as usize)
        .clamp(1, 400);
    let mut cycles = Vec::with_capacity(cycles_n);
    let (mut se_o2, mut se_t, mut se_s, mut n_obs) = (0.0, 0.0, 0.0, 0usize);
    let mut distance_km = 0.0;
    for c in 0..cycles_n {
        let day = c as f64 * cfg.cycle_days;
        if c > 0 {
            m.run_years(cfg.cycle_days / 365.25);
            let (nlon, nlat) = drift_step(lon, lat, cfg.cycle_days, &mut rng);
            distance_km += ((nlon - lon) * 80.0).hypot((nlat - lat) * 111.0);
            lon = nlon; lat = nlat;
        }
        let bottom = depth_at(lon, lat);
        let kind = kind_at(lon, lat);
        let col = column_for(&m, kind);
        let max_z = cfg.profile_depth_m.min(bottom).min(col.grid.depth_max);
        let drift_bias = -cfg.o2_drift_per_year * (day / 365.25);
        let mut profile = Vec::new();
        for &z in PROFILE_DEPTHS {
            if z > max_z { break; }
            let mut temp = col.grid.interp(&col.temp, z);
            let mut sal = col.grid.interp(&col.sal, z);
            let mut o2 = col.grid.interp(&col.o2, z) + drift_bias;
            let mut no3 = col.grid.interp(&col.no3, z);
            let ph = crate::carbonate::solve(
                col.grid.interp(&col.dic, z), col.grid.interp(&col.alk, z),
                temp, sal, col.grid.interp(&col.h2s, z),
                col.grid.interp(&col.nh4, z)).ph;
            if cfg.sensor_noise {
                temp += 0.02 * normal(&mut rng);
                sal += 0.01 * normal(&mut rng);
                o2 += 3.0 * normal(&mut rng);
                no3 += 0.5 * normal(&mut rng);
            }
            profile.push([z, temp, sal, o2.max(0.0), no3.max(0.0), ph]);
        }
        // Score reported profile vs composite observed (basin only:
        // the composite is a central-basin profile).
        if kind == ColumnKind::Basin {
            for row in OBSERVED {
                if row.0 > max_z { continue; }
                if let Some(p) = profile.iter()
                    .min_by(|a, b| (a[0] - row.0).abs()
                        .partial_cmp(&(b[0] - row.0).abs()).unwrap())
                {
                    if (p[0] - row.0).abs() <= 12.0 {
                        se_o2 += (p[3] - field(row, 3)).powi(2);
                        se_t += (p[1] - field(row, 1)).powi(2);
                        se_s += (p[2] - field(row, 2)).powi(2);
                        n_obs += 1;
                    }
                }
            }
        }
        let (nitrate_max, nitrate_max_depth_m) = profile.iter()
            .map(|p| (p[4], p[0]))
            .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        cycles.push(ArgoCycle {
            day, lon, lat, bottom_depth_m: bottom, kind,
            chemocline_est_m: chemocline_from_o2(&profile),
            chemocline_true_m: chemocline_true(col),
            surface_temp: profile.first().map(|p| p[1]).unwrap_or(f64::NAN),
            surface_sal: profile.first().map(|p| p[2]).unwrap_or(f64::NAN),
            o2_100m: profile.iter().find(|p| (p[0] - 100.0).abs() < 1.0)
                .map(|p| p[3]).unwrap_or(f64::NAN),
            nitrate_max, nitrate_max_depth_m,
            profile,
        });
    }
    let rmse = |se: f64| if n_obs > 0 {
        (se / n_obs as f64).sqrt()
    } else { f64::NAN };
    ArgoMission {
        cycles,
        rmse_o2_vs_observed: rmse(se_o2),
        rmse_temp_vs_observed: rmse(se_t),
        rmse_sal_vs_observed: rmse(se_s),
        distance_km,
    }
}
