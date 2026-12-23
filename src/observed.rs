//! Composite observed reference profile for model-vs-data overlay.
//!
//! Values are representative central-basin values compiled from the
//! published record (see docs/OBSERVED.md for sources and caveats):
//! R/V Knorr 1988/2001 pump-cast profiles (Murray et al. 1989;
//! Codispoti et al. 1991; Glazer et al. 2006), NE basin time series
//! (Yakushev et al.), Mn/Fe redoxcline data (Trouwborst et al. 2006;
//! ISME 2022), carbonate system (Hiscock & Millero 2006). This is a
//! digitised composite, not a single cast: treat point values as
//! +/-20% and depths of features as +/-20 m. Summer/early-autumn
//! conditions, matching the model's September diagnostics.

/// (depth_m, temp_C, sal, o2, h2s, no3, nh4, po4, mn2) — umol/kg.
pub const OBSERVED: &[(f64, f64, f64, f64, f64, f64, f64, f64, f64)] = &[
    (2.0,    24.0, 18.0, 240.0,   0.0, 0.3,  0.3, 0.05, 0.01),
    (10.0,   23.0, 18.1, 245.0,   0.0, 0.3,  0.3, 0.05, 0.01),
    (20.0,   18.0, 18.3, 255.0,   0.0, 0.5,  0.3, 0.08, 0.01),
    (30.0,   12.0, 18.6, 270.0,   0.0, 1.0,  0.3, 0.10, 0.01),
    (40.0,    9.0, 19.0, 285.0,   0.0, 2.0,  0.3, 0.15, 0.01),
    (50.0,    7.8, 19.4, 295.0,   0.0, 3.5,  0.3, 0.25, 0.02),
    (60.0,    7.5, 19.8, 290.0,   0.0, 5.0,  0.3, 0.40, 0.02),
    (70.0,    7.4, 20.2, 270.0,   0.0, 6.5,  0.3, 0.60, 0.03),
    (80.0,    7.6, 20.6, 225.0,   0.0, 7.5,  0.4, 0.90, 0.05),
    (90.0,    7.9, 21.0, 160.0,   0.0, 8.0,  0.5, 1.30, 0.10),
    (100.0,   8.2, 21.3,  95.0,   0.0, 7.5,  0.8, 1.80, 0.30),
    (110.0,   8.4, 21.5,  45.0,   0.0, 6.0,  1.5, 2.40, 0.80),
    (120.0,   8.5, 21.7,  15.0,   0.0, 4.0,  3.0, 3.00, 1.80),
    (130.0,   8.6, 21.9,   5.0,   0.5, 2.0,  6.0, 3.60, 3.20),
    (140.0,   8.7, 22.0,   2.0,   3.0, 0.8, 10.0, 4.10, 4.50),
    (150.0,   8.8, 22.1,   0.5,  10.0, 0.2, 16.0, 4.60, 5.50),
    (175.0,   8.9, 22.2,   0.0,  35.0, 0.0, 28.0, 5.40, 6.50),
    (200.0,   9.0, 22.3,   0.0,  60.0, 0.0, 40.0, 6.00, 7.00),
    (300.0,   9.0, 22.35,  0.0, 140.0, 0.0, 62.0, 6.80, 8.00),
    (500.0,   9.0, 22.4,   0.0, 240.0, 0.0, 80.0, 7.40, 8.60),
    (1000.0,  9.0, 22.4,   0.0, 340.0, 0.0, 90.0, 7.80, 9.00),
    (1500.0,  9.0, 22.4,   0.0, 370.0, 0.0, 95.0, 8.00, 9.20),
    (2000.0,  9.0, 22.4,   0.0, 385.0, 0.0, 98.0, 8.10, 9.40),
    (2200.0,  9.0, 22.4,   0.0, 390.0, 0.0, 100.0, 8.20, 9.50),
];

/// Column indices into OBSERVED tuples.
pub const FIELDS: [&str; 9] = ["depth", "temp", "sal", "o2", "h2s",
                               "no3", "nh4", "po4", "mn2"];

pub fn field(row: &(f64, f64, f64, f64, f64, f64, f64, f64, f64),
             idx: usize) -> f64 {
    match idx {
        0 => row.0, 1 => row.1, 2 => row.2, 3 => row.3, 4 => row.4,
        5 => row.5, 6 => row.6, 7 => row.7, _ => row.8,
    }
}

/// Observed value of one field at a depth, linear between rows.
pub fn at(depth: f64, idx: usize) -> f64 {
    let first = field(&OBSERVED[0], idx);
    OBSERVED.windows(2).find(|w| depth <= w[1].0).map_or(
        field(&OBSERVED[OBSERVED.len() - 1], idx), |w| {
            if depth <= w[0].0 { return first; }
            let t = (depth - w[0].0) / (w[1].0 - w[0].0);
            field(&w[0], idx) + t * (field(&w[1], idx) - field(&w[0], idx))
        })
}

/// RMSE of a model profile against the observed composite for one
/// field, over observed depths (model interpolated).
pub fn rmse(model_z: &[f64], model_v: &[f64], field_idx: usize) -> f64 {
    let mut acc = 0.0;
    for row in OBSERVED {
        let z = row.0;
        let obs = field(row, field_idx);
        let mv = interp(model_z, model_v, z);
        acc += (mv - obs) * (mv - obs);
    }
    (acc / OBSERVED.len() as f64).sqrt()
}

fn interp(z: &[f64], v: &[f64], depth: f64) -> f64 {
    if depth <= z[0] { return v[0]; }
    for i in 1..z.len() {
        if depth <= z[i] {
            let t = (depth - z[i - 1]) / (z[i] - z[i - 1]);
            return v[i - 1] + t * (v[i] - v[i - 1]);
        }
    }
    *v.last().unwrap()
}
