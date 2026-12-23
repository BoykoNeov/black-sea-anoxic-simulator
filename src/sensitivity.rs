//! Sensitivity tornado audit (D67): one-at-a-time perturbations.
use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;

#[derive(Debug, Clone)]
pub struct SensRow {
    /// Index into `CASES`, so callers can label rows after sorting.
    pub case: usize,
    pub name: &'static str,
    pub d_chemocline: f64,
    pub d_shelf_o2: f64,
    pub d_h2s: f64,
}

pub const CASES: [(&str, fn(&mut Params)); 7] = [
    ("nutrient +20%", |p| p.nutrient *= 1.2),
    ("mixing +20%", |p| p.mixing *= 1.2),
    ("bosphorus +20%", |p| p.bosphorus *= 1.2),
    ("warming +1C", |p| p.warming += 1.0),
    ("rim +20%", |p| p.rim *= 1.2),
    ("mnemiopsis +0.2", |p| p.mnemiopsis = (p.mnemiopsis + 0.2).min(1.0)),
    ("co2 +100ppm", |p| p.co2_ppm += 100.0),
];

/// September response after 60 years, largest chemocline shift first.
pub fn run() -> Vec<SensRow> {
    let runs = crate::par::par_map(CASES.len() + 1, |i| {
        let mut p = Params::default();
        if i > 0 { CASES[i - 1].1(&mut p); }
        let mut m = Model::new(p);
        m.run_years(60.0);
        m.advance_to_september();
        let d = Diagnostics::of(&m);
        (d.chemocline_m, d.shelf_bottom_o2, d.bottom_h2s)
    });
    let base = runs[0];
    let mut rows: Vec<SensRow> = CASES.iter().zip(&runs[1..]).enumerate()
        .map(|(case, ((name, _), r))| SensRow {
            case, name, d_chemocline: r.0 - base.0,
            d_shelf_o2: r.1 - base.1, d_h2s: r.2 - base.2,
        }).collect();
    rows.sort_by(|a, b| b.d_chemocline.abs().total_cmp(&a.d_chemocline.abs()));
    rows
}
