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
//! Temperature, salinity and oxygen are means of the deep-basin casts of
//! 1985-1999 in the World Ocean Database (D89); oxygen from 60 m down is
//! averaged along density layers and corrected for the bottle offset (D90).
//! Sulfide, ammonium, nitrate and phosphate down to 1000 m are medians of the
//! R/V Knorr cruises of 1988, 2001 and 2003 on the density each depth has here
//! (D108, D109). Manganese comes from casts of 2002 and 2015, again on density
//! layers (D110).

/// (depth_m, temp_C, sal, o2, h2s, no3, nh4, po4, mn2) — umol/kg.
pub const OBSERVED: &[(f64, f64, f64, f64, f64, f64, f64, f64, f64)] = &[
    (2.0,   21.4,  17.91,  257.0,    0.0,    0.1,    0.3,   0.05,   0.01),
    (10.0,   19.7,  17.96,  270.0,    0.0,    0.1,    0.3,   0.05,   0.01),
    (20.0,   14.4,  18.08,  296.0,    0.0,    0.1,    0.3,   0.05,   0.01),
    (30.0,    9.4,  18.20,  292.0,    0.0,    0.1,    0.3,   0.05,   0.01),
    (40.0,    7.5,  18.33,  275.0,    0.0,    0.1,    0.3,   0.08,   0.01),
    (50.0,    7.1,  18.52,  248.0,    0.0,    0.4,    0.3,   0.15,   0.01),
    (60.0,    7.2,  18.81,  237.0,    0.0,    1.1,    0.3,   0.29,   0.01),
    (70.0,    7.4,  19.13,  184.0,    0.0,    3.3,    0.3,   0.50,   0.01),
    (80.0,    7.5,  19.43,  115.0,    0.0,    4.9,    0.3,   0.80,   0.01),
    (90.0,    7.7,  19.73,   62.0,    0.0,    5.8,    0.3,   1.00,   0.01),
    (100.0,    7.9,  20.01,   32.0,    0.0,    6.0,    0.3,   1.00,   0.01),
    (110.0,    8.1,  20.24,   17.0,    0.0,    4.7,    0.3,   0.70,   0.02),
    (120.0,    8.2,  20.44,   10.0,    0.0,    2.5,    0.3,   0.40,   0.15),
    (130.0,    8.3,  20.62,    6.0,    0.0,    0.4,    0.3,   1.60,   0.70),
    (140.0,    8.4,  20.78,    3.0,    0.3,    0.1,    1.2,   4.60,   1.90),
    (150.0,    8.5,  20.93,    1.0,    3.4,    0.0,    3.3,   5.80,   4.10),
    (175.0,    8.6,  21.17,    0.0,   15.0,    0.0,    8.4,   5.10,   8.10),
    (200.0,    8.7,  21.36,    0.0,   28.0,    0.0,   14.0,   4.90,   8.00),
    (300.0,    8.8,  21.74,    0.0,   81.0,    0.0,   31.0,   5.20,   7.10),
    (500.0,    8.9,  22.03,    0.0,  160.0,    0.0,   51.0,   6.10,   5.80),
    (1000.0,    8.9,  22.27,    0.0,  300.0,    0.0,   84.0,   7.70,   4.60),
    (1500.0,    9.0,  22.32,    0.0,  351.0,    0.0,   94.0,   8.10,   5.00),
    (2000.0,    9.1,  22.33,    0.0,  373.0,    0.0,   97.0,   8.30,   5.10),
    (2200.0,    9.1,  22.33,    0.0,  373.0,    0.0,   97.0,   8.30,   5.10),
];

/// Density layers (sigma-t) of `O2_ON_LAYERS`.
pub const O2_LAYERS: [f64; 6] = [14.7, 15.0, 15.4, 15.6, 15.8, 16.0];
/// Oxygen on those layers, umol/kg, by period (first year, last year): deep-basin
/// casts of the World Ocean Database, corrected for the bottle offset and, in
/// 2020-2024, for two floats whose salinity drifted (docs/OBSERVED.md, D115).
pub const O2_ON_LAYERS: [(i64, i64, [f64; 6]); 9] = [
    (1955, 1969, [239.0, 175.0, 93.0, 60.0, 34.0, 16.0]),
    (1970, 1976, [241.0, 168.0, 87.0, 56.0, 30.0, 14.0]),
    (1977, 1984, [184.0, 118.0, 48.0, 27.0, 14.0, 6.0]),
    (1985, 1989, [203.0, 130.0, 52.0, 28.0, 14.0, 7.0]),
    (1990, 1992, [182.0, 115.0, 45.0, 25.0, 14.0, 8.0]),
    (1993, 1999, [228.0, 157.0, 72.0, 40.0, 20.0, 9.0]),
    (2010, 2014, [118.0, 66.0, 18.0, 8.0, 4.0, 2.0]),
    (2015, 2019, [137.0, 75.0, 23.0, 12.0, 6.0, 3.0]),
    (2020, 2024, [175.0, 101.0, 34.0, 17.0, 7.0, 4.0]),
];

/// Sulfide and ammonium on density layers, umol/kg: medians of the casts of R/V
/// Knorr in the deep basin (docs/OBSERVED.md, D108). Sigma-t; sulfide in May-July
/// 1988, May-June 2001 and March-May 2003; ammonium in 1988 and 2001.
pub const KNORR: [(f64, [f64; 3], [f64; 2]); 6] = [
    (16.3, [8.7, 6.0, 12.7], [7.4, 5.0]),
    (16.4, [17.0, 15.5, 21.6], [10.6, 8.5]),
    (16.5, [28.3, 26.8, 30.3], [14.6, 12.8]),
    (16.6, [42.9, 39.7, 42.1], [19.7, 16.2]),
    (16.7, [64.1, 55.2, 58.1], [25.7, 19.2]),
    (16.8, [93.5, 93.6, 78.6], [32.8, 34.9]),
];

/// Phosphate on density layers, umol/kg, from the same casts (D109): 1988, 2001
/// and 2003.
pub const KNORR_PO4: [(f64, [f64; 3]); 12] = [
    (15.0, [0.6, 0.6, 0.8]),
    (15.4, [1.1, 1.0, 1.2]),
    (15.6, [1.1, 0.9, 0.8]),
    (15.8, [0.4, 0.4, 1.2]),
    (15.9, [0.4, 0.5, 1.1]),
    (16.0, [1.9, 2.3, 2.6]),
    (16.1, [5.0, 4.2, 5.4]),
    (16.2, [5.9, 5.4, 6.1]),
    (16.3, [5.3, 4.9, 5.6]),
    (16.4, [5.0, 4.8, 5.2]),
    (16.5, [4.9, 4.8, 5.0]),
    (16.6, [4.9, 4.7, 5.0]),
];

/// Dissolved manganese on density layers, umol/kg (docs/OBSERVED.md, D110): July
/// 2002 in the north-east, and the mean of two deep stations of R/V Pelagia in
/// September 2015 (one station only above sigma-t 16.35). None where not measured.
pub const MN2_ON_LAYERS: [(f64, Option<f64>, f64); 10] = [
    (15.9, Some(0.4), 0.0),
    (16.0, Some(1.5), 0.4),
    (16.1, Some(2.8), 1.6),
    (16.2, Some(4.1), 4.3),
    (16.3, None, 6.8),
    (16.4, None, 8.3),
    (16.5, None, 8.0),
    (16.6, None, 7.8),
    (16.8, None, 7.0),
    (17.0, None, 5.8),
];

/// Oxygen of the upper 50 m by season, umol/kg: 11-12 oxygen floats over beds
/// deeper than 450 m, 2012-2019, each float weighted equally (docs/OBSERVED.md,
/// D112). Depth, then December-February, March-May, June-August and
/// September-November.
pub const O2_BY_SEASON: [(f64, [f64; 4]); 6] = [
    (22.5, [291.0, 303.0, 296.0, 269.0]),
    (27.5, [287.0, 299.0, 288.0, 265.0]),
    (32.5, [280.0, 291.0, 278.0, 257.0]),
    (37.5, [267.0, 279.0, 263.0, 244.0]),
    (42.5, [247.0, 260.0, 243.0, 225.0]),
    (47.5, [225.0, 233.0, 215.0, 202.0]),
];

/// Temperature on sigma-t 14.7, 15.0, 15.4, 15.8 and 16.2 in the deep basin, degC:
/// means of five years, given by the first, from the World Ocean Database, corrected for
/// where and in which month the casts were taken (docs/OBSERVED.md, D113).
pub const T_LAYERS: [f64; 5] = [14.7, 15.0, 15.4, 15.8, 16.2];
pub const T_ON_LAYERS: [(i64, [f64; 5]); 14] = [
    (1955, [7.42, 7.52, 7.78, 8.09, 8.42]),
    (1960, [7.76, 7.85, 8.08, 8.29, 8.50]),
    (1965, [7.78, 7.87, 8.10, 8.33, 8.52]),
    (1970, [7.68, 7.84, 8.12, 8.37, 8.56]),
    (1975, [7.42, 7.65, 8.01, 8.32, 8.56]),
    (1980, [7.78, 7.93, 8.15, 8.35, 8.55]),
    (1985, [7.00, 7.30, 7.77, 8.20, 8.52]),
    (1990, [6.98, 7.29, 7.72, 8.10, 8.45]),
    (1995, [7.18, 7.34, 7.62, 8.00, 8.39]),
    (2000, [7.79, 7.84, 7.96, 8.14, 8.38]),
    (2005, [7.66, 7.82, 8.05, 8.26, 8.47]),
    (2010, [8.09, 8.11, 8.27, 8.43, 8.56]),
    (2015, [8.28, 8.36, 8.49, 8.58, 8.66]),
    (2020, [8.80, 8.71, 8.76, 8.79, 8.80]),
];

/// Suboxic layer, m, from the density at which O2 falls to 10 umol/kg down to
/// sigma-t 16.15: ships until 1999, corrected for the 8 umol/kg they read in
/// sulfidic water, then floats (docs/OBSERVED.md).
pub const SUBOXIC: [(i64, i64, f64); 5] = [
    (1980, 1989, 27.0), (1990, 1999, 26.0), (2010, 2014, 38.0),
    (2015, 2019, 34.0), (2020, 2024, 27.0),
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
