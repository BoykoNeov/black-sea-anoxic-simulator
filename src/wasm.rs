//! WebAssembly interface: the same Rust core, callable from the
//! browser with no wasm-bindgen and no external crates (decision
//! D23, superseding the JavaScript port of D16).
//!
//! Protocol: every export fills a static f64 buffer and returns a
//! pointer to it; the caller reads results from linear memory.
//! Layouts are documented in docs/WASM.md and wrapped by
//! web/black-sea.js. A diagnostics block is always 32 f64s:
//! [year, chemocline, suboxic, fish, anoxic_pct, bottom_h2s, o2_100,
//!  o2_150, h2s_200, cil_temp, cil_depth, shelf_o2, surface_temp,
//!  deep_temp, deep_sal, surface_ph, deep_ph, surface_pco2,
//!  omega_arag, deep_dic, deep_alk, deep_mn2, mno2_peak,
//!  mno2_peak_depth, deep_fe2, roman_wreck_pct, greek_wreck_pct,
//!  0, 0, 0, 0, 0]

#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::rc::Rc;

use crate::config::{Params, Scenario, TimelinePath, Uncertain};
use crate::diagnostics::{wreck_integrity, Diagnostics};
use crate::ensemble::{band, deterministic, latin_hypercube, run_ensemble,
                      sensitivities, EnsembleMode};
use crate::history;
use crate::model::Model;

/// Sized for the largest reply: a 10-year Argo mission (~62k values).
const OUT_LEN: usize = 131072;
static mut OUT: [f64; OUT_LEN] = [0.0; OUT_LEN];

fn out() -> &'static mut [f64] {
    unsafe { &mut *(&raw mut OUT) }
}

fn write_diag(buf: &mut [f64], at: usize, m: &Model, d: &Diagnostics) {
    let v = [
        d.calendar_year, d.chemocline_m, d.suboxic_thickness_m,
        d.fish_habitat_m, 100.0 * d.anoxic_volume_fraction, d.bottom_h2s,
        d.o2_at_100m, d.o2_at_150m, d.h2s_at_200m, d.cil_core_temp,
        d.cil_core_depth_m, d.shelf_bottom_o2, d.surface_temp, d.deep_temp,
        d.deep_sal, d.surface_ph, d.deep_ph, d.surface_pco2,
        d.omega_arag_surface, d.deep_dic, d.deep_alk, d.deep_mn2,
        d.mno2_peak, d.mno2_peak_depth, d.deep_fe2,
        100.0 * wreck_integrity(m, 210.0, 1925.0, false),
        100.0 * wreck_integrity(m, 2000.0, 2425.0, false),
        d.coast_bottom_o2, d.anchovy_index, d.deep_ch4, d.s0_peak, d.lake_no3,
    ];
    buf[at..at + 32].copy_from_slice(&v);
}

fn write_run(m: &Model) -> *const f64 {
    let buf = out();
    let d = Diagnostics::of(m);
    write_diag(buf, 0, m, &d);
    let b = &m.basin;
    let n = b.grid.n();
    buf[32] = n as f64;
    buf[33] = m.shelf.grid.n() as f64;
    let ph: Vec<f64> = (0..n).map(|i| crate::carbonate::solve(
        b.dic[i], b.alk[i], b.temp[i], b.sal[i], b.h2s[i], b.nh4[i]).ph).collect();
    let fields: [&[f64]; 15] = [
        &b.grid.z, &b.temp, &b.sal, &b.o2, &b.h2s, &b.no3, &b.nh4, &b.po4,
        &b.mn2, &b.mno2, &b.fe2, &b.feox, &b.dic, &b.alk, &ph,
    ];
    let mut at = 34;
    for f in fields {
        buf[at..at + n].copy_from_slice(f);
        at += n;
    }
    for f in [&m.shelf.grid.z[..], &m.shelf.o2[..], &m.shelf.temp[..]] {
        buf[at..at + f.len()].copy_from_slice(f);
        at += f.len();
    }
    buf[at] = m.coast.grid.n() as f64;
    at += 1;
    for f in [&m.coast.grid.z[..], &m.coast.o2[..], &m.coast.temp[..]] {
        buf[at..at + f.len()].copy_from_slice(f);
        at += f.len();
    }
    buf.as_ptr()
}

/// Free run with slider forcing. Layout: diag32, basin_n, shelf_n,
/// 15 basin fields x basin_n, then shelf z/o2/temp x shelf_n.
#[no_mangle]
pub extern "C" fn bs_run(nutrient: f64, mixing: f64, bosphorus: f64,
                         warming: f64, rim: f64, co2_ppm: f64,
                         years: f64, mnemiopsis: f64,
                         variability: f64, seed: i32) -> *const f64 {
    let params = Params {
        nutrient: nutrient.clamp(0.0, 4.0),
        mixing: mixing.clamp(0.1, 3.0),
        bosphorus: bosphorus.clamp(0.0, 4.0),
        warming: warming.clamp(-2.0, 6.0),
        rim: rim.clamp(0.0, 4.0),
        co2_ppm: co2_ppm.clamp(250.0, 1200.0),
        mnemiopsis: mnemiopsis.clamp(0.0, 1.0),
        ..Params::default()
    };
    let mut m = Model::new(params);
    if variability > 0.0 {
        m.set_variability(variability.clamp(0.0, 2.0), seed as u32 as u64);
    }
    m.run_years(years.clamp(1.0, 600.0));
    m.advance_to_september();
    write_run(&m)
}

/// Named scenario (index into Scenario::ALL order as in config.rs:
/// modern, eutrophication, preindustrial, warming3, open-strait,
/// closed-strait). Same layout as bs_run.
#[no_mangle]
pub extern "C" fn bs_scenario(index: i32, years: f64) -> *const f64 {
    let scenario = match index {
        1 => Scenario::Eutrophication1970s,
        2 => Scenario::PreIndustrial,
        3 => Scenario::Warming3,
        4 => Scenario::OpenStrait,
        5 => Scenario::ClosedStrait,
        _ => Scenario::Modern,
    };
    let mut m = Model::new(scenario.params());
    m.run_years(years.clamp(1.0, 600.0));
    m.advance_to_september();
    write_run(&m)
}

fn path_of(index: i32) -> TimelinePath {
    match index {
        0 => TimelinePath::Recovery,
        2 => TimelinePath::Fossil,
        _ => TimelinePath::Middle,
    }
}

/// One timeline path. Layout: diag32 (Sep 2099), n_years=150, then
/// 150 x [year, chemocline, shelf_o2, bottom_h2s, surface_ph].
#[no_mangle]
pub extern "C" fn bs_timeline(path: i32, rim: f64) -> *const f64 {
    let mut m = Model::timeline(path_of(path), rim.clamp(0.0, 4.0));
    let buf = out();
    buf[32] = 150.0;
    for (k, yr) in (1950..=2099).enumerate() {
        m.run_until(yr as f64 + 0.70);
        let d = Diagnostics::of(&m);
        let at = 33 + k * 5;
        buf[at] = yr as f64 + 0.70;
        buf[at + 1] = d.chemocline_m;
        buf[at + 2] = d.shelf_bottom_o2;
        buf[at + 3] = d.bottom_h2s;
        buf[at + 4] = d.surface_ph;
        if yr == 2099 {
            write_diag(buf, 0, &m, &d);
        }
    }
    buf.as_ptr()
}

/// All three futures. Layout: for each path in [Recovery, Middle,
/// Fossil]: diag32, then 150 x [year, chemocline, shelf_o2, h2s].
#[no_mangle]
pub extern "C" fn bs_compare(rim: f64) -> *const f64 {
    let rim = rim.clamp(0.0, 4.0);
    let mut at = 0;
    for path in TimelinePath::ALL {
        let mut m = Model::timeline(path, rim);
        for yr in 1950..=2099 {
            m.run_until(yr as f64 + 0.70);
            let d = Diagnostics::of(&m);
            let buf = out();
            let row = at + 32 + (yr - 1950) as usize * 4;
            buf[row] = yr as f64 + 0.70;
            buf[row + 1] = d.chemocline_m;
            buf[row + 2] = d.shelf_bottom_o2;
            buf[row + 3] = d.bottom_h2s;
            if yr == 2099 {
                write_diag(buf, at, &m, &d);
            }
        }
        at += 32 + 150 * 4;
    }
    out().as_ptr()
}

/// One ensemble member (for chunked progress/cancel in the browser).
/// Layout: diag32 (Sep 2099), diag32_1988, diag32_2025, n_years=150,
/// 150 x [year, chemocline, shelf_o2, bottom_h2s], then `Uncertain::N` values.
#[no_mangle]
pub extern "C" fn bs_member(path: i32, rim: f64, members: i32,
                            seed: i32, index: i32) -> *const f64 {
    let members = members.clamp(1, 256) as usize;
    let index = (index.max(0) as usize).min(members - 1);
    let samples = latin_hypercube(members, seed as u32 as u64);
    let uncertain = Uncertain::from_unit(samples[index]);
    let mut m = Model::timeline(path_of(path), rim.clamp(0.0, 4.0));
    m.uncertain = uncertain;
    let buf = out();
    buf[96] = 150.0;
    for (k, yr) in (1950..=2099).enumerate() {
        m.run_until(yr as f64 + 0.70);
        let d = Diagnostics::of(&m);
        let at = 97 + k * 4;
        buf[at] = yr as f64 + 0.70;
        buf[at + 1] = d.chemocline_m;
        buf[at + 2] = d.shelf_bottom_o2;
        buf[at + 3] = d.bottom_h2s;
        if yr == 1988 { write_diag(buf, 32, &m, &d); }
        if yr == 2025 { write_diag(buf, 64, &m, &d); }
        if yr == 2099 { write_diag(buf, 0, &m, &d); }
    }
    let vals = uncertain.values();
    let at = 97 + 150 * 4;
    buf[at..at + Uncertain::N].copy_from_slice(&vals);
    buf.as_ptr()
}

/// Full ensemble in one call. Layout: header [members, hypoxic_frac,
/// deterministic_shelf_o2, deterministic_chemocline], then 150 x
/// [year, shelf p10/p50/p90, chemocline p10/p50/p90], then final
/// p10/p50/p90 for [shelf_o2, chemocline, bottom_h2s, fish, anoxic_pct,
/// roman_wreck, surface_ph, deep_mn2], then Spearman sensitivities
/// N x [vs shelf_o2, vs chemocline] in Uncertain::RANGES order.
#[no_mangle]
pub extern "C" fn bs_ensemble(path: i32, rim: f64, members: i32,
                              seed: i32) -> *const f64 {
    let members = members.clamp(4, 128) as usize;
    let mode = EnsembleMode::Timeline {
        path: path_of(path), rim: rim.clamp(0.0, 4.0), variability: 0.0,
    };
    let results = run_ensemble(mode, members, seed as u32 as u64);
    let det = deterministic(mode);
    let buf = out();
    buf[0] = members as f64;
    buf[1] = results.iter()
        .filter(|r| r.diag.shelf_bottom_o2 < 60.0).count() as f64
        / members as f64;
    buf[2] = det.diag.shelf_bottom_o2;
    buf[3] = det.diag.chemocline_m;
    for k in 0..150 {
        let shelf: Vec<f64> = results.iter().map(|r| r.series[k].2).collect();
        let chemo: Vec<f64> = results.iter().map(|r| r.series[k].1).collect();
        let (s10, s50, s90) = band(&shelf);
        let (c10, c50, c90) = band(&chemo);
        let at = 4 + k * 7;
        buf[at] = results[0].series[k].0;
        buf[at + 1] = s10; buf[at + 2] = s50; buf[at + 3] = s90;
        buf[at + 4] = c10; buf[at + 5] = c50; buf[at + 6] = c90;
    }
    let mut at = 4 + 150 * 7;
    let quantities: [fn(&crate::ensemble::MemberResult) -> f64; 8] = [
        |r| r.diag.shelf_bottom_o2,
        |r| r.diag.chemocline_m,
        |r| r.diag.bottom_h2s,
        |r| r.diag.fish_habitat_m,
        |r| 100.0 * r.diag.anoxic_volume_fraction,
        |r| 100.0 * r.roman_wreck,
        |r| r.diag.surface_ph,
        |r| r.diag.deep_mn2,
    ];
    for q in quantities {
        let vals: Vec<f64> = results.iter().map(q).collect();
        let (a, b, c) = band(&vals);
        buf[at] = a; buf[at + 1] = b; buf[at + 2] = c;
        at += 3;
    }
    let sens_shelf = sensitivities(&results, |r| r.diag.shelf_bottom_o2);
    let sens_chemo = sensitivities(&results, |r| r.diag.chemocline_m);
    // `sensitivities` sorts by strength; write in RANGES order.
    let rho = |rows: &[(&str, f64)], name: &str| rows.iter()
        .find(|r| r.0 == name).map_or(f64::NAN, |r| r.1);
    for (name, ..) in Uncertain::RANGES {
        buf[at] = rho(&sens_shelf, name);
        buf[at + 1] = rho(&sens_chemo, name);
        at += 2;
    }
    buf.as_ptr()
}

/// Optional history matching (never applied by default; D18).
/// Layout: header [members, retained, cutoff, implausibility
/// min/median/max], anchor rejection counts, N x [prior_lo,
/// prior_hi, retained_lo, retained_hi, retained_median], then per
/// path [Recovery, Middle, Fossil] x [all shelf p10/p50/p90,
/// retained shelf p10/p50/p90, all hypoxic frac, retained hypoxic
/// frac] (retained bands are NaN if nothing retained).
#[no_mangle]
pub extern "C" fn bs_history(members: i32, seed: i32, cutoff: f64,
                             waves: i32) -> *const f64 {
    let members = members.clamp(8, 96) as usize;
    let cutoff = cutoff.clamp(1.0, 6.0);
    let mode = EnsembleMode::Timeline { path: TimelinePath::Middle, rim: 1.0, variability: 0.0 };
    let mut results = run_ensemble(mode, members, seed as u32 as u64);
    if waves >= 2 {
        let retained = history::retained_indices(&results, cutoff);
        if retained.len() >= 4 {
            let samples = history::refocus_samples(&results, &retained, members,
                                                   seed as u32 as u64 + 1);
            results = crate::ensemble::run_samples(mode, samples);
        }
    }
    let retained = history::retained_indices(&results, cutoff);
    let mut imps: Vec<f64> = results.iter()
        .map(history::max_implausibility).collect();
    imps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let buf = out();
    buf[0] = members as f64;
    buf[1] = retained.len() as f64;
    buf[2] = cutoff;
    buf[3] = imps.first().copied().unwrap_or(f64::NAN);
    buf[4] = imps.get(imps.len() / 2).copied().unwrap_or(f64::NAN);
    buf[5] = imps.last().copied().unwrap_or(f64::NAN);
    for (i, anchor) in history::ANCHORS.iter().enumerate() {
        buf[6 + i] = results.iter()
            .filter(|r| anchor.implausibility(r)
                .map(|v| v >= cutoff).unwrap_or(false))
            .count() as f64;
    }
    let constraints = history::parameter_constraints(&results, &retained);
    let mut at = 6 + history::ANCHORS.len();
    for (i, (_, lo, hi, _)) in Uncertain::RANGES.iter().enumerate() {
        buf[at] = *lo;
        buf[at + 1] = *hi;
        buf[at + 2] = constraints[i].3;
        buf[at + 3] = constraints[i].4;
        buf[at + 4] = constraints[i].5;
        at += 5;
    }
    // Per-path bands: same samples on every path (seeded LHS).
    for path in TimelinePath::ALL {
        let mode = EnsembleMode::Timeline { path, rim: 1.0, variability: 0.0 };
        let samples: Vec<Uncertain> = results.iter().map(|r| r.uncertain).collect();
        let path_results = crate::ensemble::run_samples(mode, samples);
        let all: Vec<f64> = path_results.iter()
            .map(|r| r.diag.shelf_bottom_o2).collect();
        let (a, b, c) = band(&all);
        buf[at] = a; buf[at + 1] = b; buf[at + 2] = c;
        if retained.is_empty() {
            buf[at + 3] = f64::NAN; buf[at + 4] = f64::NAN; buf[at + 5] = f64::NAN;
            buf[at + 7] = f64::NAN;
        } else {
            let ret: Vec<f64> = retained.iter()
                .map(|&i| path_results[i].diag.shelf_bottom_o2).collect();
            let (a, b, c) = band(&ret);
            buf[at + 3] = a; buf[at + 4] = b; buf[at + 5] = c;
            buf[at + 7] = ret.iter().filter(|&&v| v < 60.0).count() as f64
                / ret.len() as f64;
        }
        buf[at + 6] = all.iter().filter(|&&v| v < 60.0).count() as f64
            / all.len() as f64;
        at += 8;
    }
    buf.as_ptr()
}

/// 300-year modern spin-up diagnostics (diag32 layout).
#[no_mangle]
pub extern "C" fn bs_validate() -> *const f64 {
    let mut m = Model::new(Params::default());
    m.run_years(300.0);
    m.advance_to_september();
    write_run(&m)
}

type PaleoRun = (Vec<crate::paleo::PaleoSample>, Model, Option<f64>);

/// The 10,000-year run at standard inflow, integrated once per
/// reconnection style: the paleo panel, the sediment core (any core
/// settings) and the flood test all read the same history.
fn paleo_run(catastrophic: bool) -> Rc<PaleoRun> {
    thread_local! {
        static RUNS: RefCell<[Option<Rc<PaleoRun>>; 2]> =
            const { RefCell::new([None, None]) };
    }
    RUNS.with(|runs| runs.borrow_mut()[catastrophic as usize]
        .get_or_insert_with(|| Rc::new(crate::paleo::run_paleo(catastrophic, 1.0)))
        .clone())
}

/// Holocene reconnection 10,000 BP -> present.
/// Layout: header [n_samples, onset_bp (NaN if none)], diag32
/// (present day), then n_samples x [bp, surface_sal, deep_sal,
/// chemocline, bottom_h2s, anoxic_pct, deep_o2, burial_index,
/// surface_ph, deep_mn2].
#[no_mangle]
pub extern "C" fn bs_paleo(catastrophic: i32, inflow_scale: f64) -> *const f64 {
    let scale = inflow_scale.clamp(0.2, 3.0);
    let run = if scale == 1.0 { paleo_run(catastrophic != 0) }
              else { Rc::new(crate::paleo::run_paleo(catastrophic != 0, scale)) };
    let (samples, m, onset) = &*run;
    let buf = out();
    buf[0] = samples.len() as f64;
    buf[1] = onset.unwrap_or(f64::NAN);
    let d = Diagnostics::of(m);
    write_diag(buf, 2, m, &d);
    for (k, s) in samples.iter().enumerate() {
        let at = 34 + k * 10;
        buf[at] = s.bp;
        buf[at + 1] = s.surface_sal;
        buf[at + 2] = s.deep_sal;
        buf[at + 3] = s.chemocline_m;
        buf[at + 4] = s.bottom_h2s;
        buf[at + 5] = s.anoxic_pct;
        buf[at + 6] = s.deep_o2;
        buf[at + 7] = s.burial_index;
        buf[at + 8] = s.surface_ph;
        buf[at + 9] = s.deep_mn2;
    }
    buf.as_ptr()
}

/// Composite observed profile. Layout: [n], then n x [depth, temp,
/// sal, o2, h2s, no3, nh4, po4, mn2].
#[no_mangle]
pub extern "C" fn bs_observed() -> *const f64 {
    let buf = out();
    buf[0] = crate::observed::OBSERVED.len() as f64;
    for (k, row) in crate::observed::OBSERVED.iter().enumerate() {
        for f in 0..9 {
            buf[1 + k * 9 + f] = crate::observed::field(row, f);
        }
    }
    buf.as_ptr()
}

/// x-z section NW shelf -> Bosphorus.
/// Layout: [n_nodes], per node [depth, width, chemocline, bottom_o2,
/// bottom_h2s, surface_sal, n_cells], then per node n_cells x
/// [z, temp, sal, o2, h2s] (variable length; read sequentially).
#[no_mangle]
pub extern "C" fn bs_section(years: f64, nutrient: f64, rim: f64,
                             warming: f64, bosphorus: f64) -> *const f64 {
    let params = Params {
        nutrient: nutrient.clamp(0.0, 4.0),
        rim: rim.clamp(0.0, 4.0),
        warming: warming.clamp(-2.0, 6.0),
        bosphorus: bosphorus.clamp(0.0, 4.0),
        ..Params::default()
    };
    let mut sec = crate::section::Section::new(params);
    sec.run_years(years.clamp(1.0, 300.0));
    let frac = sec.year.rem_euclid(1.0);
    sec.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    write_section(&sec)
}

/// The same section in September of a calendar year from 1990 on, after the
/// real history of river load, winters and density layers. Layout as
/// `bs_section`.
#[no_mangle]
pub extern "C" fn bs_section_year(path: i32, rim: f64, year: f64) -> *const f64 {
    let mut sec = crate::section::Section::timeline(path_of(path), rim.clamp(0.0, 4.0));
    sec.run_until(year.clamp(crate::section::HISTORY_FROM, 2099.0).floor() + 0.70);
    write_section(&sec)
}

fn write_section(sec: &crate::section::Section) -> *const f64 {
    let buf = out();
    buf[0] = sec.nodes.len() as f64;
    let diag = sec.node_diag();
    let mut at = 1;
    for (node, d) in sec.nodes.iter().zip(&diag) {
        buf[at] = node.depth_m;
        buf[at + 1] = node.width_km;
        buf[at + 2] = d.0;
        buf[at + 3] = d.1;
        buf[at + 4] = d.2;
        buf[at + 5] = d.3;
        buf[at + 6] = node.col.grid.n() as f64;
        at += 7;
    }
    for node in &sec.nodes {
        let c = &node.col;
        for i in 0..c.grid.n() {
            buf[at] = c.grid.z[i];
            buf[at + 1] = c.temp[i];
            buf[at + 2] = c.sal[i];
            buf[at + 3] = c.o2[i];
            buf[at + 4] = c.h2s[i];
            at += 5;
        }
    }
    buf.as_ptr()
}

/// Lat-lon grid. Layout: [nx, ny, hypoxic_area_km2], then ny*nx x
/// [depth, chemocline, bottom_o2, bottom_h2s] (NaN = land).
#[no_mangle]
pub extern "C" fn bs_grid2d(years: f64, nutrient: f64, rim: f64,
                            warming: f64) -> *const f64 {
    let params = Params {
        nutrient: nutrient.clamp(0.0, 4.0),
        rim: rim.clamp(0.0, 4.0),
        warming: warming.clamp(-2.0, 6.0),
        ..Params::default()
    };
    let mut g = crate::grid2d::Grid2d::new(params);
    g.run_years(years.clamp(1.0, 200.0));
    let frac = g.year.rem_euclid(1.0);
    g.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let buf = out();
    buf[0] = crate::grid2d::NX as f64;
    buf[1] = crate::grid2d::NY as f64;
    buf[2] = g.hypoxic_area_km2();
    for (k, d) in g.cell_diag().iter().enumerate() {
        let y = k / crate::grid2d::NX;
        let x = k % crate::grid2d::NX;
        let at = 3 + k * 4;
        buf[at] = crate::grid2d::DEPTHS[y][x];
        buf[at + 1] = d.0;
        buf[at + 2] = d.1;
        buf[at + 3] = d.2;
    }
    buf.as_ptr()
}

/// Ring of coastal columns. Layout: [n=9], then n x [bottom_o2,
/// bottom_h2s] (8 ring nodes + centre).
#[no_mangle]
pub extern "C" fn bs_ring(years: f64, nutrient: f64, rim: f64) -> *const f64 {
    let params = Params {
        nutrient: nutrient.clamp(0.0, 4.0),
        rim: rim.clamp(0.0, 4.0),
        ..Params::default()
    };
    let mut ring = crate::ring::Ring::new(params);
    ring.run_years(years.clamp(1.0, 300.0));
    let frac = ring.year.rem_euclid(1.0);
    ring.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let buf = out();
    let diag = ring.diag();
    buf[0] = diag.len() as f64;
    for (k, (_, o2, h2s)) in diag.iter().enumerate() {
        buf[1 + k * 2] = *o2;
        buf[2 + k * 2] = *h2s;
    }
    buf.as_ptr()
}

/// Shipwreck explorer. Layout: [n], then n x [depth, age, o2, h2s,
/// wood, iron], then [m], m x [depth, wood1500] profile to 400 m.
#[no_mangle]
pub extern "C" fn bs_wrecks(years: f64, nutrient: f64, mixing: f64,
                            bosphorus: f64, warming: f64, rim: f64)
    -> *const f64 {
    let params = Params {
        nutrient: nutrient.clamp(0.0, 4.0),
        mixing: mixing.clamp(0.1, 3.0),
        bosphorus: bosphorus.clamp(0.0, 4.0),
        warming: warming.clamp(-2.0, 6.0),
        rim: rim.clamp(0.0, 4.0),
        ..Params::default()
    };
    let mut m = Model::new(params);
    m.run_years(years.clamp(1.0, 300.0));
    m.advance_to_september();
    let buf = out();
    let wrecks = crate::wrecks::evaluate(&m.basin);
    buf[0] = wrecks.len() as f64;
    for (k, w) in wrecks.iter().enumerate() {
        let at = 1 + k * 6;
        buf[at] = w.depth_m;
        buf[at + 1] = w.age_years;
        buf[at + 2] = w.o2;
        buf[at + 3] = w.h2s;
        buf[at + 4] = w.wood;
        buf[at + 5] = w.iron;
    }
    let prof: Vec<(f64, f64)> = crate::wrecks::wood_profile(&m.basin, 1500.0)
        .into_iter().filter(|(z, _)| *z <= 400.0).collect();
    let base = 1 + wrecks.len() * 6;
    buf[base] = prof.len() as f64;
    for (k, (z, f)) in prof.iter().enumerate() {
        buf[base + 1 + k * 2] = *z;
        buf[base + 2 + k * 2] = *f;
    }
    buf.as_ptr()
}

#[no_mangle]
pub extern "C" fn bs_place(idx: f64, nutrient: f64, mixing: f64,
                           bosphorus: f64, warming: f64, rim: f64)
    -> *const f64 {
    let params = Params {
        nutrient: nutrient.clamp(0.0, 4.0),
        mixing: mixing.clamp(0.1, 3.0),
        bosphorus: bosphorus.clamp(0.0, 4.0),
        warming: warming.clamp(-2.0, 6.0),
        rim: rim.clamp(0.0, 4.0),
        ..Params::default()
    };
    let i = (idx as usize).min(crate::places::PLACES.len() - 1);
    let pl = &crate::places::PLACES[i];
    let r = crate::places::evaluate(i, &params);
    let buf = out();
    buf[0] = pl.lat; buf[1] = pl.lon; buf[2] = pl.depth_m;
    buf[3] = r.bottom_o2; buf[4] = r.bottom_h2s;
    buf[5] = r.o2_at_depth; buf[6] = r.h2s_at_depth;
    buf[7] = r.chemocline_m; buf[8] = r.surface_temp;
    buf.as_ptr()
}

static mut GAME: Option<crate::game::Game> = None;

#[no_mangle]
pub extern "C" fn bs_game_new(seed: f64) -> *const f64 {
    unsafe { GAME = Some(crate::game::Game::new(seed as u64)); }
    let buf = out();
    buf[0] = 2025.0;
    buf.as_ptr()
}

#[no_mangle]
pub extern "C" fn bs_game_turn(ww: f64, fe: f64, fi: f64, mc: f64)
    -> *const f64 {
    let buf = out();
    unsafe {
        if let Some(g) = (*&raw mut GAME).as_mut() {
            let r = g.turn(ww, fe, fi, mc);
            buf[0] = r.year as f64; buf[1] = r.shelf_o2;
            buf[2] = r.coast_o2; buf[3] = r.chemocline_m;
            buf[4] = r.anchovy; buf[5] = r.score;
            buf[6] = r.budget; buf[7] = if r.finished { 1.0 } else { 0.0 };
            // event code
            buf[8] = match r.event {
                e if e.starts_with("Drought") => 1.0,
                e if e.starts_with("Cold") => 2.0,
                e if e.starts_with("Mnemiopsis") => 3.0,
                e if e.starts_with("EU") => 4.0,
                _ => 0.0,
            };
        }
    }
    buf.as_ptr()
}

/// Virtual BGC-Argo mission. Layout: header [n_cycles,
/// rmse_o2, rmse_temp, rmse_sal, distance_km, n_profile_depths],
/// then per cycle [day, lon, lat, bottom, kind(0 basin/1 shelf/
/// 2 coast), chem_est, chem_true, surf_temp, surf_sal, o2_100,
/// no3_max, no3_max_depth, n_profile], then per cycle profile
/// rows [z,temp,sal,o2,no3,ph] (variable; read sequentially).
#[no_mangle]
pub extern "C" fn bs_argo(lon: f64, lat: f64, years: f64, seed: f64,
                          park: f64, profile_depth: f64,
                          noise: i32, o2_drift: f64) -> *const f64 {
    let cfg = crate::argo::ArgoConfig {
        lon, lat,
        years: years.clamp(0.1, 10.0),
        seed: seed as u64,
        park_depth_m: park,
        profile_depth_m: profile_depth.clamp(50.0, 2000.0),
        sensor_noise: noise != 0,
        o2_drift_per_year: o2_drift,
        ..crate::argo::ArgoConfig::default()
    };
    let mission = crate::argo::run_mission(&cfg);
    let buf = out();
    buf[0] = mission.cycles.len() as f64;
    buf[1] = mission.rmse_o2_vs_observed;
    buf[2] = mission.rmse_temp_vs_observed;
    buf[3] = mission.rmse_sal_vs_observed;
    buf[4] = mission.distance_km;
    let mut at = 5;
    for c in &mission.cycles {
        buf[at] = c.day; buf[at + 1] = c.lon; buf[at + 2] = c.lat;
        buf[at + 3] = c.bottom_depth_m;
        buf[at + 4] = match c.kind {
            crate::state::ColumnKind::Basin => 0.0,
            crate::state::ColumnKind::Shelf => 1.0,
            crate::state::ColumnKind::Coast => 2.0,
        };
        buf[at + 5] = c.chemocline_est_m;
        buf[at + 6] = c.chemocline_true_m;
        buf[at + 7] = c.surface_temp;
        buf[at + 8] = c.surface_sal;
        buf[at + 9] = c.o2_100m;
        buf[at + 10] = c.nitrate_max;
        buf[at + 11] = c.nitrate_max_depth_m;
        buf[at + 12] = c.profile.len() as f64;
        at += 13;
        for p in &c.profile {
            buf[at..at + 6].copy_from_slice(p);
            at += 6;
        }
    }
    buf.as_ptr()
}

/// One paleo-ensemble member (chunked for progress/cancel).
/// Layout: [onset_bp, present_chemocline, present_bottom_h2s,
/// burial_max, burial_max_bp, n_samples], then N sampled params,
/// then samples x [bp, chemocline, bottom_h2s, burial, surf_sal].
/// Unconstrained ensemble; history matching never applied.
#[no_mangle]
pub extern "C" fn bs_paleo_member(catastrophic: i32, members: i32,
                                  seed: i32, index: i32) -> *const f64 {
    let m = crate::paleo::run_paleo_member(
        catastrophic != 0, members.clamp(1, 128) as usize,
        seed as u64, index.max(0) as usize);
    let buf = out();
    buf[0] = m.onset_bp.unwrap_or(f64::NAN);
    buf[1] = m.present_chemocline_m;
    buf[2] = m.present_bottom_h2s;
    buf[3] = m.burial_max;
    buf[4] = m.burial_max_bp;
    buf[5] = m.samples.len() as f64;
    let mut at = 6 + Uncertain::N;
    buf[6..at].copy_from_slice(&m.uncertain.values());
    for s in &m.samples {
        buf[at] = s.bp;
        buf[at + 1] = s.chemocline_m;
        buf[at + 2] = s.bottom_h2s;
        buf[at + 3] = s.burial_index;
        buf[at + 4] = s.surface_sal;
        at += 5;
    }
    buf.as_ptr()
}

/// Bosphorus two-layer exchange, daily core downsampled weekly.
/// Layout: [mean_upper, mean_lower, mean_net, mean_interface,
/// blocked_dpy, reversed_dpy, longest_block, salt_import,
/// effective_multiplier, n_points], then points x [day, dh_cm,
/// q_upper, q_lower, interface_m, u_upper, u_lower].
#[no_mangle]
pub extern "C" fn bs_bosphorus(sill: f64, width: f64, freshwater: f64,
                               wind: f64, delta_sal: f64, years: f64,
                               seed: f64) -> *const f64 {
    let p = crate::bosphorus::BosphorusParams {
        sill_depth_m: sill.clamp(0.0, 200.0),
        width_m: width.clamp(0.0, 10000.0),
        freshwater_km3yr: freshwater.clamp(-200.0, 1200.0),
        wind_scale: wind.clamp(0.0, 4.0),
        delta_sal: delta_sal.clamp(0.0, 40.0),
        years: years.clamp(0.1, 50.0),
        seed: seed as u64, ..Default::default()
    };
    let r = crate::bosphorus::run(&p);
    let buf = out();
    let pts: Vec<_> = r.days.iter().step_by(7).collect();
    buf[0] = r.mean_upper; buf[1] = r.mean_lower; buf[2] = r.mean_net;
    buf[3] = r.mean_interface_m; buf[4] = r.blocked_days_per_year;
    buf[5] = r.reversed_days_per_year; buf[6] = r.longest_block_days;
    buf[7] = r.salt_import; buf[8] = r.effective_multiplier;
    buf[9] = pts.len() as f64;
    let mut at = 10;
    for d in pts {
        buf[at] = d.day; buf[at + 1] = d.dh_cm;
        buf[at + 2] = d.q_upper; buf[at + 3] = d.q_lower;
        buf[at + 4] = d.interface_m; buf[at + 5] = d.u_upper;
        buf[at + 6] = d.u_lower;
        at += 7;
    }
    buf.as_ptr()
}

/// Food web run. Layout: [anchovy_peak, trough, crash_ratio,
/// mnemiopsis_peak, peak_year, anchovy_recent, mnemiopsis_recent,
/// effective_mnemiopsis, n_years], then years x [year, zoo,
/// anchovy, mnemiopsis, beroe, food, catch].
#[no_mangle]
pub extern "C" fn bs_foodweb(fishing: f64, invasion: f64, beroe: f64,
                             nutrient: f64, warming: f64,
                             end_year: f64) -> *const f64 {
    let p = crate::foodweb::FoodwebParams {
        fishing: fishing.clamp(0.0, 3.0),
        invasion_year: invasion,
        beroe_year: beroe,
        nutrient_scale: nutrient.clamp(0.0, 3.0),
        warming: warming.clamp(-2.0, 6.0),
        end_year: end_year.clamp(1960.0, 2100.0),
        ..crate::foodweb::FoodwebParams::default()
    };
    let r = crate::foodweb::run(&p);
    let buf = out();
    buf[0] = r.anchovy_peak; buf[1] = r.anchovy_trough;
    buf[2] = r.crash_ratio; buf[3] = r.mnemiopsis_peak;
    buf[4] = r.mnemiopsis_peak_year; buf[5] = r.anchovy_recent;
    buf[6] = r.mnemiopsis_recent; buf[7] = r.effective_mnemiopsis;
    buf[8] = r.years.len() as f64;
    let mut at = 9;
    for y in &r.years {
        buf[at] = y.year; buf[at + 1] = y.zoo; buf[at + 2] = y.anchovy;
        buf[at + 3] = y.mnemiopsis; buf[at + 4] = y.beroe;
        buf[at + 5] = y.food; buf[at + 6] = y.catch;
        at += 7;
    }
    buf.as_ptr()
}

/// Sediment core from the paleo run (full 10 kyr integration).
/// Layout: [length_cm, unit2_onset_bp, unit2_onset_cm,
/// unit1_base_bp, unit1_base_cm, toc_max, toc_modern,
/// boundary_smear_years, n_layers], then layers x [depth_cm,
/// age_bp, age_14c_bp, toc, caco3, pyrite, lamination, unit].
#[no_mangle]
pub extern "C" fn bs_core(catastrophic: i32, sed_rate: f64,
                          bioturbation: f64, compaction: f64) -> *const f64 {
    let p = crate::sedcore::CoreParams {
        catastrophic: catastrophic != 0,
        sed_rate_cm_kyr: sed_rate.clamp(2.0, 80.0),
        bioturbation_cm: bioturbation.clamp(0.0, 30.0),
        compaction_m: compaction.clamp(0.2, 10.0),
    };
    let r = crate::sedcore::build(&paleo_run(p.catastrophic).0, &p);
    let buf = out();
    buf[0] = r.length_cm; buf[1] = r.unit2_onset_bp;
    buf[2] = r.unit2_onset_cm; buf[3] = r.unit1_base_bp;
    buf[4] = r.unit1_base_cm; buf[5] = r.toc_max_pct;
    buf[6] = r.toc_modern_pct; buf[7] = r.boundary_smear_years;
    buf[8] = r.layers.len() as f64;
    let mut at = 9;
    for l in &r.layers {
        buf[at] = l.depth_cm; buf[at + 1] = l.age_bp;
        buf[at + 2] = l.age_14c_bp; buf[at + 3] = l.toc_pct;
        buf[at + 4] = l.caco3_pct; buf[at + 5] = l.pyrite_pct;
        buf[at + 6] = l.lamination; buf[at + 7] = l.unit;
        at += 8;
    }
    buf.as_ptr()
}

/// Storm/cold-air event experiment. Layout: [events_per_year,
/// mean_degree_days, d_chemocline, d_shelf_o2, d_cil, d_o2_100,
/// min_sst, n_years, n_events], then years x [year, base_chem,
/// base_shelf, base_cil, base_o2_100, ev_chem, ev_shelf, ev_cil,
/// ev_o2_100], then events x [start, duration_days, intensity].
#[no_mangle]
pub extern "C" fn bs_events(rate: f64, intensity: f64, years: f64,
                            seed: f64) -> *const f64 {
    let p = crate::events::EventParams {
        rate_per_year: rate.clamp(0.0, 30.0),
        intensity: intensity.clamp(0.0, 3.0),
        years: years.clamp(1.0, 40.0),
        seed: seed as u64,
        ..crate::events::EventParams::default()
    };
    let r = crate::events::run(&p);
    let buf = out();
    buf[0] = r.events_per_year; buf[1] = r.mean_degree_days;
    buf[2] = r.d_chemocline_m; buf[3] = r.d_shelf_o2;
    buf[4] = r.d_cil_temp; buf[5] = r.d_o2_100m;
    buf[6] = r.min_surface_temp;
    buf[7] = r.baseline.len() as f64;
    buf[8] = r.events.len() as f64;
    let mut at = 9;
    for (b, e) in r.baseline.iter().zip(r.with_events.iter()) {
        buf[at] = b.year; buf[at + 1] = b.chemocline_m;
        buf[at + 2] = b.shelf_o2; buf[at + 3] = b.cil_temp;
        buf[at + 4] = b.o2_100m; buf[at + 5] = e.chemocline_m;
        buf[at + 6] = e.shelf_o2; buf[at + 7] = e.cil_temp;
        buf[at + 8] = e.o2_100m;
        at += 9;
    }
    for e in &r.events {
        buf[at] = e.start; buf[at + 1] = e.duration_days;
        buf[at + 2] = e.intensity;
        at += 3;
    }
    buf.as_ptr()
}

/// Hysteresis ramp. Layout: [loop_shelf, loop_chem, hyp_up,
/// hyp_down, n], then up points x [forcing, chem, shelf, coast,
/// h2s], then down points same.
#[no_mangle]
pub extern "C" fn bs_hysteresis(driver: i32, low: f64, high: f64,
                                steps: f64, hold: f64) -> *const f64 {
    let p = crate::hysteresis::HysteresisParams {
        driver: if driver == 1 { crate::hysteresis::Driver::Warming }
                else { crate::hysteresis::Driver::Nutrient },
        low, high,
        steps: (steps as usize).clamp(3, 31),
        hold_years: hold.clamp(1.0, 30.0),
        spinup_years: 40.0,
    };
    let r = crate::hysteresis::run(&p);
    let buf = out();
    buf[0] = r.loop_shelf_o2; buf[1] = r.loop_chemocline_m;
    buf[2] = r.hypoxia_forcing_up; buf[3] = r.hypoxia_forcing_down;
    buf[4] = r.up.len() as f64;
    let mut at = 5;
    for pt in r.up.iter().chain(r.down.iter()) {
        buf[at] = pt.forcing; buf[at + 1] = pt.chemocline_m;
        buf[at + 2] = pt.shelf_o2; buf[at + 3] = pt.coast_o2;
        buf[at + 4] = pt.bottom_h2s;
        at += 5;
    }
    buf.as_ptr()
}

/// Age tracers. [age100, age500, age1500, penetration, n],
/// layers x [depth, cfc, sf6, age_cfc, age_sf6].
#[no_mangle]
pub extern "C" fn bs_age(kz: f64) -> *const f64 {
    let r = crate::agetracer::run(&crate::agetracer::AgeParams {
        kz_scale: kz.clamp(0.1, 10.0), ..Default::default() });
    let buf = out();
    buf[0] = r.age_100m; buf[1] = r.age_500m; buf[2] = r.age_1500m;
    buf[3] = r.cfc_penetration_m; buf[4] = r.layers.len() as f64;
    let mut at = 5;
    for l in &r.layers {
        buf[at] = l.depth_m; buf[at + 1] = l.cfc12; buf[at + 2] = l.sf6;
        buf[at + 3] = l.age_cfc_years; buf[at + 4] = l.age_sf6_years;
        at += 5;
    }
    buf.as_ptr()
}

/// Methane seep. [hydrate_top, warmed_top, frac_atm, diss_depth,
/// rise_h, n], profile x [depth, radius_mm, frac].
#[no_mangle]
pub extern "C" fn bs_methane(depth: f64, bubble: f64, warming: f64) -> *const f64 {
    let r = crate::methane::run(&crate::methane::MethaneParams {
        seep_depth_m: depth.clamp(30.0, 2200.0),
        bubble_mm: bubble.clamp(0.3, 12.0),
        warming: warming.clamp(-2.0, 6.0), ..Default::default() });
    let buf = out();
    buf[0] = r.hydrate_top_m; buf[1] = r.hydrate_top_warmed_m;
    buf[2] = r.fraction_to_atmosphere; buf[3] = r.dissolution_depth_m;
    buf[4] = r.rise_time_hours; buf[5] = r.profile.len() as f64;
    let mut at = 6;
    for pt in &r.profile {
        buf[at] = pt.depth_m; buf[at + 1] = pt.radius_mm;
        buf[at + 2] = pt.fraction_remaining;
        at += 3;
    }
    buf.as_ptr()
}

/// Flood test summary: [grad_onset, cat_onset, d_onset,
/// grad_tocmax, cat_tocmax, width_grad, width_cat,
/// c14_grad, c14_cat, grad_len, cat_len].
#[no_mangle]
pub extern "C" fn bs_floodtest(bioturbation: f64) -> *const f64 {
    let leg = |catastrophic: bool| crate::sedcore::build(&paleo_run(catastrophic).0,
        &crate::sedcore::CoreParams { catastrophic,
            bioturbation_cm: bioturbation.clamp(0.0, 30.0), ..Default::default() });
    let r = crate::floodtest::compare(leg(false), leg(true));
    let buf = out();
    buf[0] = r.gradual.unit2_onset_bp;
    buf[1] = r.catastrophic.unit2_onset_bp;
    buf[2] = r.d_unit2_onset_bp;
    buf[3] = r.gradual.toc_max_pct;
    buf[4] = r.catastrophic.toc_max_pct;
    buf[5] = r.toc_width_gradual_cm;
    buf[6] = r.toc_width_catastrophic_cm;
    buf[7] = r.c14_jump_gradual;
    buf[8] = r.c14_jump_catastrophic;
    buf[9] = r.gradual.length_cm;
    buf[10] = r.catastrophic.length_cm;
    buf.as_ptr()
}

/// Plume dead zone. [peak, peak_month, mean, months_above, n],
/// months x [t, month, km2, nutrient].
#[no_mangle]
pub extern "C" fn bs_plume(nutrient: f64, pulse: f64, years: f64) -> *const f64 {
    let r = crate::plume::run(&crate::plume::PlumeParams {
        nutrient: nutrient.clamp(0.0, 4.0),
        pulse: pulse.clamp(0.0, 2.0),
        years: years.clamp(1.0, 20.0), ..Default::default() });
    let buf = out();
    buf[0] = r.peak_km2; buf[1] = r.peak_month; buf[2] = r.mean_km2;
    buf[3] = r.months_above_10k; buf[4] = r.months.len() as f64;
    let mut at = 5;
    for m in &r.months {
        buf[at] = m.t_years; buf[at + 1] = m.month;
        buf[at + 2] = m.hypoxic_km2; buf[at + 3] = m.nutrient_now;
        at += 4;
    }
    buf.as_ptr()
}

/// Alkalinity. [d_ph, d_omega, d_pco2, efficiency, n],
/// years x [year, base_ph, dosed_ph, base_omega, dosed_omega,
/// base_chem, dosed_chem, base_shelf, dosed_shelf].
#[no_mangle]
pub extern "C" fn bs_alkalinity(dose: f64, years: f64, co2: f64) -> *const f64 {
    let r = crate::alkalinity::run(&crate::alkalinity::AlkParams {
        dose: dose.clamp(0.0, 300.0), years: years.clamp(5.0, 80.0),
        co2_ppm: co2.clamp(280.0, 1200.0) });
    let buf = out();
    buf[0] = r.d_ph; buf[1] = r.d_omega; buf[2] = r.d_pco2;
    buf[3] = r.efficiency; buf[4] = r.baseline.len() as f64;
    let mut at = 5;
    for (b, d) in r.baseline.iter().zip(r.dosed.iter()) {
        buf[at] = b.year; buf[at + 1] = b.surface_ph;
        buf[at + 2] = d.surface_ph; buf[at + 3] = b.omega;
        buf[at + 4] = d.omega; buf[at + 5] = b.chemocline_m;
        buf[at + 6] = d.chemocline_m; buf[at + 7] = b.shelf_o2;
        buf[at + 8] = d.shelf_o2;
        at += 9;
    }
    buf.as_ptr()
}

#[no_mangle] pub extern "C" fn bs_azov(don:f64,warming:f64)->*const f64{
 let r=crate::azov::run(&crate::azov::AzovParams{don_km3:don.clamp(0.0,80.0),warming:warming.clamp(-2.0,6.0),..Default::default()});
 let buf=out();buf[0]=r.mean_salinity;buf[1]=r.mean_ice_frac;buf[2]=r.net_kerch_km3_yr;buf[3]=r.summer_temp;buf[4]=r.months.len() as f64;
 let mut at=5;for m in &r.months{buf[at]=m.t;buf[at+1]=m.salinity;buf[at+2]=m.temp;buf[at+3]=m.ice_frac;buf[at+4]=m.kerch_out_km3_yr;buf[at+5]=m.kerch_in_km3_yr;at+=6;}
 buf.as_ptr()}
/// O2 budget, mol/m2: [start, end, delta, air-sea, plume, lateral,
/// mixing, biology, residual, chemocline, shelf_o2].
#[no_mangle]
pub extern "C" fn bs_o2budget() -> *const f64 {
    let r = crate::o2budget::run(60.0);
    let t = r.terms;
    let buf = out();
    buf[..11].copy_from_slice(&[
        r.inventory_start, r.inventory_end, r.delta, t.air_sea, t.plume,
        t.lateral, t.mixing, t.biology, r.closure_residual,
        r.chemocline_m, r.shelf_o2]);
    buf.as_ptr()
}
#[no_mangle] pub extern "C" fn bs_noctiluca(nutrient:f64,warming:f64)->*const f64{
 let r=crate::noctiluca::run(&crate::noctiluca::NoctParams{nutrient:nutrient.clamp(0.0,4.0),warming:warming.clamp(-2.0,6.0),..Default::default()});
 let buf=out();buf[0]=r.mean_noctiluca;buf[1]=r.bloom_years_frac;buf[2]=r.mean_mnemiopsis;buf[3]=r.years.len() as f64;
 let mut at=4;for y in &r.years{buf[at]=y.year;buf[at+1]=y.zoo;buf[at+2]=y.noctiluca;buf[at+3]=y.mnemiopsis;buf[at+4]=y.bloom_peak;at+=5;}
 buf.as_ptr()}
#[no_mangle] pub extern "C" fn bs_sealevel()->*const f64{
 let pts=crate::sealevel::run();let buf=out();buf[0]=pts.len() as f64;
 let mut at=1;for p in &pts{buf[at]=p.delta_h_cm;buf[at+1]=p.upper_km3;buf[at+2]=p.lower_km3;buf[at+3]=p.blocked_days;buf[at+4]=p.multiplier;at+=5;}
 buf.as_ptr()}
#[no_mangle] pub extern "C" fn bs_particles(source:f64,years:f64)->*const f64{
 let r=crate::particles::run(&crate::particles::ParticleParams{source:source as i32,years:years.clamp(0.5,10.0),..Default::default()});
 let buf=out();buf[0]=r.beached_frac;buf[1]=r.mean_lon;buf[2]=r.mean_lat;buf[3]=r.frac_bulgarian_coast;buf[4]=r.frac_bosphorus_exit;buf[5]=r.ends.len() as f64;
 let mut at=6;for e in &r.ends{buf[at]=e.lon;buf[at+1]=e.lat;buf[at+2]=if e.exited{2.0}else if e.beached{1.0}else{0.0};at+=3;}
 buf.as_ptr()}
#[no_mangle] pub extern "C" fn bs_coldevent(severity:f64,freshwater:f64)->*const f64{
 let r=crate::coldevent::run(&crate::coldevent::ColdParams{severity:severity.clamp(0.0,3.0),freshwater:freshwater.clamp(0.3,3.0),..Default::default()});
 let buf=out();buf[0]=r.baseline_chemocline;buf[1]=r.final_chemocline;buf[2]=r.min_cil_temp;buf[3]=r.score;buf[4]=r.years.len() as f64;
 let mut at=5;for y in &r.years{buf[at]=y.year;buf[at+1]=y.chemocline_m;buf[at+2]=y.shelf_o2;buf[at+3]=y.cil_temp;at+=4;}
 buf.as_ptr()}

/// Sensitivity tornado. [n], n x [case index into sensitivity::CASES,
/// d_chemocline, d_shelf_o2, d_h2s], strongest chemocline shift first.
#[no_mangle]
pub extern "C" fn bs_sensitivity() -> *const f64 {
    let rows = crate::sensitivity::run();
    let buf = out();
    buf[0] = rows.len() as f64;
    for (r, row) in rows.iter().zip(buf[1..].chunks_exact_mut(4)) {
        row.copy_from_slice(&[r.case as f64, r.d_chemocline, r.d_shelf_o2, r.d_h2s]);
    }
    buf.as_ptr()
}
#[no_mangle] pub extern "C" fn bs_fisheries(quota:f64,control:f64)->*const f64{
 let r=crate::fisheries::run(&crate::fisheries::FishParams{quota:quota.clamp(0.0,1.5),mnemiopsis_control:control.clamp(0.0,1.0),..Default::default()});
 let buf=out();buf[0]=r.total_catch;buf[1]=r.final_anchovy;buf[2]=r.min_anchovy;buf[3]=r.score;buf[4]=r.years.len() as f64;
 let mut at=5;for y in &r.years{buf[at]=y.0;buf[at+1]=y.1;buf[at+2]=y.2;at+=3;}
 buf.as_ptr()}
/// DIC budget, mol/m2: [start, end, delta, air-sea, plume, lateral,
/// mixing, biology, export, surface pH, surface pCO2, omega].
#[no_mangle]
pub extern "C" fn bs_carbon() -> *const f64 {
    let r = crate::carbonbudget::run();
    let t = r.terms;
    let buf = out();
    buf[..12].copy_from_slice(&[
        r.dic_start, r.dic_end, r.delta, t.air_sea, t.plume, t.lateral,
        t.mixing, t.biology, r.export, r.surface_ph, r.surface_pco2, r.omega]);
    buf.as_ptr()
}
#[no_mangle] pub extern "C" fn bs_varna(wastewater:f64,canal:f64)->*const f64{
 let r=crate::varna::run(&crate::varna::VarnaParams{wastewater:wastewater.clamp(0.0,4.0),canal:canal.clamp(0.0,4.0),..Default::default()});
 let buf=out();buf[0]=r.min_bottom_o2;buf[1]=r.mean_din;buf[2]=r.anoxic_months_frac;buf[3]=r.months.len() as f64;
 let mut at=4;for m in &r.months{buf[at]=m.t;buf[at+1]=m.surface_o2;buf[at+2]=m.bottom_o2;buf[at+3]=m.din;buf[at+4]=m.temp;at+=5;}
 buf.as_ptr()}
