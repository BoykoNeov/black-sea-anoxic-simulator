use black_sea::config::{Params, Scenario};
use black_sea::diagnostics::Diagnostics;
use black_sea::eos;
use black_sea::model::Model;

#[test]
fn eos_known_values() {
    // EOS-80 check values: sigma-theta at T=5,S=35 is ~27.68;
    // Black Sea deep water T=9,S=22.3 is ~17.1.
    assert!((eos::sigma_theta(5.0, 35.0) - 27.68).abs() < 0.05);
    assert!((eos::sigma_theta(9.0, 22.3) - 17.1).abs() < 0.15);
    assert!(eos::sigma_theta(9.0, 22.3) > eos::sigma_theta(20.0, 18.0));
}

#[test]
fn oxygen_solubility_known_values() {
    // Garcia & Gordon: ~457 umol/kg at 0C/S=0 (14.6 mg/L), ~225 at 20C/S=35.
    assert!((eos::o2_saturation_umol_kg(0.0, 0.0) - 457.0).abs() < 5.0);
    assert!((eos::o2_saturation_umol_kg(20.0, 35.0) - 225.0).abs() < 4.0);
    // Black Sea surface, winter: cold + brackish holds a lot of O2.
    assert!(eos::o2_saturation_umol_kg(6.0, 18.0) > 300.0);
}

#[test]
fn modern_anchors_after_spinup() {
    let mut m = Model::new(Params::default());
    m.run_years(200.0);
    let d = Diagnostics::of(&m);
    assert!((110.0..=220.0).contains(&d.chemocline_m), "chemocline {}", d.chemocline_m);
    assert!(d.o2_at_150m < 20.0, "O2@150 {}", d.o2_at_150m);
    assert!((280.0..=470.0).contains(&d.bottom_h2s), "H2S {}", d.bottom_h2s);
    assert!(d.anoxic_volume_fraction > 0.78);
    assert!((20.0..=34.0).contains(&d.suboxic_thickness_m), "suboxic {}", d.suboxic_thickness_m);
    assert!(d.mno2_peak < 0.15, "MnO2 peak {}", d.mno2_peak);
}

/// The oxycline must have its observed shape: well ventilated at
/// 70-80 m, steep at 80-110 m, almost nothing left at 130 m.
#[test]
fn oxycline_matches_the_composite() {
    let mut m = Model::new(Params::default());
    m.dt = 5.0 / 365.25;
    m.run_years(300.7);
    for row in black_sea::observed::OBSERVED.iter().filter(|r| (60.0..=140.0).contains(&r.0)) {
        let z = row.0;
        let o2 = m.basin.grid.interp(&m.basin.o2, z);
        assert!((o2 - row.3).abs() < 15.0 + 0.2 * row.3, "O2 at {z} m: {o2} vs {}", row.3);
    }
    let uniform = black_sea::diagnostics::largest_uniform_layer(&m.basin, 300.0, 1500.0);
    assert!(uniform < 60.0, "uniform layer of {uniform} m");
}

#[test]
fn eutrophication_shoals_chemocline_and_kills_shelf() {
    let mut modern = Model::new(Scenario::Modern.params());
    modern.run_years(60.7);
    let mut eutro = Model::new(Scenario::Eutrophication1970s.params());
    eutro.run_years(60.7);
    let (dm, de) = (Diagnostics::of(&modern), Diagnostics::of(&eutro));
    assert!(de.chemocline_m <= dm.chemocline_m);
    assert!(de.shelf_bottom_o2 < dm.shelf_bottom_o2);
}

#[test]
fn rim_current_flushes_shelf() {
    let run = |rim: f64| {
        let mut p = Params::default();
        p.rim = rim;
        let mut m = Model::new(p);
        m.run_years(40.7); // September
        *m.shelf.o2.last().unwrap()
    };
    assert!(run(3.0) > run(0.0) + 20.0);
}

#[test]
fn latin_hypercube_is_stratified_and_seeded() {
    use black_sea::ensemble::latin_hypercube;
    let pts = latin_hypercube(32, 42);
    assert_eq!(pts.len(), 32);
    for dim in 0..black_sea::config::Uncertain::N {
        let mut bins: Vec<usize> = pts.iter().map(|p| (p[dim] * 32.0) as usize).collect();
        bins.sort_unstable();
        assert_eq!(bins, (0..32).collect::<Vec<_>>(), "dim {dim} not stratified");
    }
    // Same seed, same ensemble; different seed, different ensemble.
    assert_eq!(latin_hypercube(8, 7), latin_hypercube(8, 7));
    assert_ne!(latin_hypercube(8, 7), latin_hypercube(8, 8));
}

#[test]
fn percentile_and_spearman_known_values() {
    use black_sea::ensemble::{percentile, spearman};
    let v: Vec<f64> = (0..=100).map(|i| i as f64).collect();
    assert!((percentile(&v, 0.5) - 50.0).abs() < 1e-9);
    assert!((percentile(&v, 0.1) - 10.0).abs() < 1e-9);
    let x: Vec<f64> = (0..20).map(|i| i as f64).collect();
    let up: Vec<f64> = x.iter().map(|v| v * v).collect();
    let down: Vec<f64> = x.iter().map(|v| -v).collect();
    assert!((spearman(&x, &up) - 1.0).abs() < 1e-9);
    assert!((spearman(&x, &down) + 1.0).abs() < 1e-9);
}

#[test]
fn ensemble_spreads_and_is_reproducible() {
    use black_sea::config::TimelinePath;
    use black_sea::ensemble::{band, run_ensemble, EnsembleMode};
    let mode = EnsembleMode::Timeline { path: TimelinePath::Middle, rim: 1.0, variability: 0.0 };
    let a = run_ensemble(mode, 12, 42);
    let b = run_ensemble(mode, 12, 42);
    let shelf = |rs: &[black_sea::ensemble::MemberResult]| {
        rs.iter().map(|m| m.diag.shelf_bottom_o2).collect::<Vec<_>>()
    };
    assert_eq!(shelf(&a), shelf(&b), "same seed must reproduce");
    let (p10, p50, p90) = band(&shelf(&a));
    assert!(p90 > p10 + 5.0, "band too narrow: {p10} {p50} {p90}");
    assert!(a.iter().all(|m| m.series.len() == 150));
    assert!(a.iter().all(|m| m.diag.chemocline_m.is_finite()
        && m.diag.bottom_h2s.is_finite()));
}

#[test]
fn future_only_uncertainty_leaves_the_record_alone() {
    use black_sea::config::{timeline_params, TimelinePath, Uncertain};
    let at = |u: &Uncertain, year: f64| {
        let base = timeline_params(TimelinePath::Middle, year, 1.0);
        let mut p = u.apply(base);
        u.apply_future(&mut p, &base, year);
        (p.cold_formed.unwrap() / base.cold_formed.unwrap(),
         p.halocline_m.unwrap() - base.halocline_m.unwrap(),
         p.halocline_top_m.unwrap() - base.halocline_top_m.unwrap())
    };
    let warm = Uncertain { warming_offset: 0.5, halocline_shift_m: -15.0, ..Default::default() };
    let cool = Uncertain { warming_offset: -0.5, ..Default::default() };
    for year in [1950.0, 1990.1, 2019.5, 2022.4] {
        assert_eq!(at(&warm, year), (1.0, 0.0, 0.0), "measured years stay as measured");
    }
    assert_eq!(at(&warm, 2026.5).0, 1.0, "the winters are measured to 2026");
    for year in [2027.5, 2050.0, 2099.7] {
        assert_eq!(at(&Uncertain::default(), year), (1.0, 0.0, 0.0));
        // Half a degree halves the cold water of very warm winters, less before.
        assert!((0.5..0.9).contains(&at(&warm, year).0), "{:?}", at(&warm, year));
        assert!((1.1..2.0).contains(&at(&cool, year).0), "{:?}", at(&cool, year));
    }
    let (_, middle, top) = at(&warm, 2099.7);
    assert!((middle + 15.0).abs() < 1e-9 && (top + 15.0).abs() < 1e-9);
}

/// Each source of uncertainty about the winters and the layers must reach
/// the sulfide boundary of 2099 (D95).
#[test]
fn winters_and_halocline_move_the_2099_chemocline() {
    use black_sea::config::{TimelinePath, Uncertain};
    use black_sea::ensemble::{run_samples, EnsembleMode};
    let d = Uncertain::default();
    let mode = EnsembleMode::Timeline { path: TimelinePath::Middle, rim: 1.0, variability: 0.0 };
    let r = run_samples(mode, vec![
        Uncertain { warming_offset: 0.5, ..d }, Uncertain { warming_offset: -0.5, ..d },
        Uncertain { winterless_share: 0.15, ..d }, Uncertain { winterless_share: 0.5, ..d },
        Uncertain { halocline_shift_m: -15.0, ..d }, Uncertain { halocline_shift_m: 15.0, ..d },
    ]);
    for pair in r.chunks(2) {
        let (shallow, deep) = (pair[0].diag.chemocline_m, pair[1].diag.chemocline_m);
        assert!(deep - shallow > 4.0, "{shallow} to {deep} for {:?}", pair[0].uncertain);
    }
}

/// The ensemble's range of interior mixing must end where the model stops
/// fitting today's sea: sulfide at 117-127 m in 2020-2024 (D96). The other
/// parameters add their own spread, so the ends may miss it by some metres.
/// The 10,000-year runs keep the wider range.
#[test]
fn range_of_interior_mixing_fits_todays_sea() {
    use black_sea::config::{TimelinePath, Uncertain};
    use black_sea::paleo::paleo_member_params;
    let (_, lo, hi, _) = *Uncertain::RANGES.iter().find(|r| r.0 == "kz_scale").unwrap();
    let depth_2025 = |kz_scale: f64| {
        let mut m = Model::timeline(TimelinePath::Middle, 1.0);
        m.uncertain = Uncertain { kz_scale, ..Default::default() };
        m.run_until(2025.7);
        Diagnostics::of(&m).chemocline_m
    };
    let (deep, shallow) = (depth_2025(lo), depth_2025(hi));
    assert!(deep < 141.0 && shallow > 104.0, "{shallow} to {deep} m in 2025");
    assert!(deep > 127.0 && shallow < 117.0, "range too narrow: {shallow} to {deep} m");

    let kz: Vec<f64> = (0..16).map(|i| paleo_member_params(16, 42, i).kz_scale).collect();
    assert!(kz.iter().any(|&k| k < 0.45) && kz.iter().any(|&k| k > 2.3), "{kz:?}");
}

#[test]
fn history_matching_implausibility() {
    use black_sea::config::TimelinePath;
    use black_sea::ensemble::{deterministic, EnsembleMode};
    use black_sea::history;
    // Deterministic member must not be ruled out by its own anchors.
    let det = deterministic(EnsembleMode::Timeline {
        path: TimelinePath::Middle, rim: 1.0, variability: 0.0 });
    let imps = history::implausibilities(&det);
    assert_eq!(imps.len(), history::ANCHORS.len());
    assert!(history::max_implausibility(&det) < 3.0,
            "deterministic ruled out: {imps:?}");
    // A member with absurd 2025 chemocline is ruled out.
    let mut bad = det.clone();
    if let Some(d) = bad.diag_2025.as_mut() { d.chemocline_m = 40.0; }
    assert!(history::max_implausibility(&bad) >= 3.0);
    // So is one whose sulfide starts at the wrong density, or whose oxygen on
    // the density layers is far too high, though its depths of 2025 are right.
    let (mut dense, mut rich) = (det.clone(), det.clone());
    dense.casts.as_mut().unwrap().sulfide_sigma = 15.8;
    for v in rich.casts.as_mut().unwrap().o2.iter_mut().flatten() { *v += 60.0; }
    let members = vec![det, bad, dense, rich];
    assert_eq!(history::retained_indices(&members, 3.0), vec![0]);
}

/// The casts rule out what the values of 2025 alone let through: too much
/// mixing thins the suboxic layer and lifts the sulfide to lighter water (D98).
#[test]
fn history_matching_uses_the_casts() {
    use black_sea::config::{TimelinePath, Uncertain};
    use black_sea::ensemble::{run_samples, EnsembleMode};
    use black_sea::history;
    let mode = EnsembleMode::Timeline {
        path: TimelinePath::Middle, rim: 1.0, variability: 0.0 };
    let samples = [1.0, 1.5].map(|kz_scale| Uncertain { kz_scale, ..Uncertain::default() });
    let r = run_samples(mode, samples.to_vec());
    let (old, new) = history::ANCHORS.split_at(11);
    let worst = |anchors: &[history::Anchor], k: usize| anchors.iter()
        .map(|a| a.implausibility(&r[k]).unwrap()).fold(0.0, f64::max);
    assert!(worst(new, 0) < 2.0, "model as it is: {}", worst(new, 0));
    assert!(worst(old, 1) < 3.0 && worst(new, 1) > 3.0,
            "strong mixing: {} {}", worst(old, 1), worst(new, 1));
}

#[test]
fn carbonate_system_anchors() {
    use black_sea::carbonate::solve;
    // Open-ocean sanity: DIC 2100, TA 2300, 15 C, S 35 -> pH ~8.0.
    let ocean = solve(2100.0, 2300.0, 15.0, 35.0, 0.0, 0.0);
    assert!((7.9..8.15).contains(&ocean.ph), "ocean pH {}", ocean.ph);
    // Black Sea surface: DIC ~3000, TA ~3300 -> pH ~8.2-8.35.
    let surf = solve(3000.0, 3300.0, 15.0, 18.0, 0.0, 0.0);
    assert!((8.1..8.45).contains(&surf.ph), "surface pH {}", surf.ph);
    // Deep anoxic: DIC 4100, TA 4400, H2S 380, NH4 90 -> pH well
    // below surface, pCO2 far above atmospheric.
    let deep = solve(4100.0, 4400.0, 9.0, 22.3, 380.0, 90.0);
    assert!(deep.ph < surf.ph - 0.35, "deep pH {}", deep.ph);
    assert!(deep.pco2_uatm > 1000.0);
    assert!(deep.omega_aragonite < surf.omega_aragonite);
}

#[test]
fn mn_fe_shuttle_and_carbonate_state() {
    let mut m = Model::new(Params::default());
    m.run_years(120.0);
    let d = Diagnostics::of(&m);
    assert!((2.0..14.0).contains(&d.deep_mn2), "deep Mn2+ {}", d.deep_mn2);
    assert!(d.mno2_peak > 0.005 && (50.0..220.0).contains(&d.mno2_peak_depth),
            "MnO2 peak {} at {}", d.mno2_peak, d.mno2_peak_depth);
    assert!((7.9..8.5).contains(&d.surface_ph), "surface pH {}", d.surface_ph);
    assert!(d.deep_ph < d.surface_ph - 0.15);
    assert!((3600.0..4400.0).contains(&d.deep_dic));
    // Dissolved Mn onset below the oxic layer, not at the surface.
    assert!(m.basin.mn2[0] < 0.5);
    assert!(*m.basin.mn2.last().unwrap() > 2.0);
}

#[test]
fn paleo_forcing_shapes() {
    use black_sea::paleo::paleo_params;
    // Lake: no inflow, fresh surface, deep ventilation.
    let lake = paleo_params(9500.0, false, 1.0);
    assert!(lake.bosphorus < 0.05 && lake.surface_sal < 2.5 && lake.kz_scale > 5.0);
    // Gradual spillover peaks mid-Holocene, relaxes to modern.
    assert!(paleo_params(6500.0, false, 1.0).bosphorus > 1.2);
    assert!((paleo_params(0.0, false, 1.0).bosphorus - 1.0).abs() < 0.01);
    assert!((paleo_params(0.0, false, 1.0).surface_sal - 18.1).abs() < 0.01);
    // Catastrophic: sealed until the flood pulse.
    assert_eq!(paleo_params(8000.0, true, 1.0).bosphorus, 0.0);
    assert!(paleo_params(7550.0, true, 1.0).bosphorus > 2.5);
}

#[test]
#[ignore = "full 10,000-year run; run with --ignored"]
fn paleo_holocene_reconnection() {
    let (samples, m, onset) = black_sea::paleo::run_paleo(false, 1.0);
    let onset = onset.expect("anoxia establishes");
    assert!((6500.0..8500.0).contains(&onset), "onset {onset} BP");
    let last = samples.last().unwrap();
    assert!(last.deep_sal > 21.9 && last.bottom_h2s > 200.0);
    assert!(samples[0].bottom_h2s < 20.0, "lake starts non-euxinic");
    // The deep phosphate store builds up and the chemocline ends near
    // today's depth. (It sank to 201 m while the store stayed at ~1.)
    assert!((130.0..172.0).contains(&last.chemocline_m), "chemocline {}", last.chemocline_m);
    let b = &m.basin;
    let po4 = b.po4.iter().zip(&b.grid.dz).map(|(c, dz)| c * dz).sum::<f64>()
        / b.grid.dz.iter().sum::<f64>();
    // About 6.9 in the sea; it ended at 8.1 while the rivers brought too much (D111).
    assert!((6.0..7.8).contains(&po4), "mean PO4 {po4}");
}

#[test]
fn coast_column_and_mnemiopsis() {
    use black_sea::config::{Params, Scenario};
    use black_sea::diagnostics::Diagnostics;
    use black_sea::model::Model;
    // Coast is healthier than NW shelf under eutrophication but hypoxic.
    let mut m = Model::new(Scenario::Eutrophication1970s.params());
    m.run_years(40.7); // September
    let d = Diagnostics::of(&m);
    assert!(d.coast_bottom_o2 > d.shelf_bottom_o2);
    assert!(d.coast_bottom_o2 < 90.0, "coast O2 {}", d.coast_bottom_o2);
    // Mnemiopsis outbreak crushes anchovy index and raises export.
    let run = |mnem: f64| {
        let mut m = Model::new(Params { mnemiopsis: mnem, ..Params::default() });
        let (mut acc, mut n) = (0.0, 0);
        for _ in 0..(365 * 5) { m.step(); acc += m.export_basin; n += 1; }
        (Diagnostics::of(&m).anchovy_index, acc / n as f64)
    };
    let (a0, e0) = run(0.0);
    let (a1, e1) = run(1.0);
    assert!(a1 < 0.4 * a0, "anchovy {a0} -> {a1}");
    assert!(e1 > e0, "export {e0} -> {e1}");
}

#[test]
fn interannual_variability_seeded() {
    use black_sea::config::Params;
    use black_sea::model::Model;
    let run = |seed: u64| {
        let mut m = Model::new(Params::default());
        m.set_variability(1.0, seed);
        m.run_years(30.0);
        *m.shelf.o2.last().unwrap()
    };
    assert_eq!(run(7), run(7), "same seed, same weather");
    assert_ne!(run(7), run(8), "different seed, different weather");
}

#[test]
fn section_transect_sane() {
    use black_sea::config::Params;
    use black_sea::section::Section;
    let mut sec = Section::new(Params::default());
    sec.run_years(30.7);
    let d = sec.node_diag();
    assert_eq!(d.len(), 9);
    // Shelf nodes oxygenated at bottom, basin centre sulfidic.
    assert!(d[0].1 > 60.0, "Danube shelf O2 {}", d[0].1);
    assert!(d[4].2 > 200.0, "centre H2S {}", d[4].2);
    assert!((120.0..200.0).contains(&d[4].0), "centre chemocline {}", d[4].0);
    // The layers dome as in the casts of 1985-1999 (D99): salinity 20.5 lies
    // 43 m deeper over the western slope than in the centre, 30 m deeper over
    // the Anatolian one.
    let halocline = |i: usize| black_sea::physics::salinity_depth(&sec.nodes[i].col, 20.5);
    let (west, south) = (halocline(3) - halocline(4), halocline(6) - halocline(4));
    assert!((35.0..51.0).contains(&west), "western slope {west} m deeper");
    assert!((22.0..38.0).contains(&south), "Anatolian slope {south} m deeper");
    // No inflow is lost, so the halocline does not sink (D105). Casts: 96 m.
    assert!((90.0..115.0).contains(&halocline(4)), "centre halocline {}", halocline(4));
    // The sulfide follows, because it starts on nearly the same density
    // everywhere (D100): sigma-t 16.0-16.2 in the open sea.
    assert!((30.0..55.0).contains(&(d[3].0 - d[4].0)), "sulfide: slope {} centre {}", d[3].0, d[4].0);
    for n in &sec.nodes[3..7] {
        let c = &n.col;
        let i = c.h2s.iter().position(|&v| v > 5.0).unwrap();
        let sigma = black_sea::eos::sigma_theta(c.temp[i], c.sal[i]);
        assert!((15.95..16.25).contains(&sigma), "{}: sulfide at sigma-t {sigma}", n.name);
    }
    // Eddies even out each density layer (D101): nitrate peaks at much the
    // same level in all deep columns.
    let peaks: Vec<f64> = sec.nodes[3..7].iter()
        .map(|n| n.col.no3.iter().zip(&n.col.grid.z).filter(|(_, &z)| z > 60.0)
            .fold(0.0f64, |m, (&v, _)| m.max(v))).collect();
    let (low, high) = peaks.iter().fold((f64::MAX, 0.0f64), |(l, h), &v| (l.min(v), h.max(v)));
    assert!(high - low < 1.0, "nitrate peaks {peaks:?}");
    // The shelf edge off Varna is renewed fast enough to keep oxygen at its
    // bed (D102): casts of 1985-1996 give 36-70 umol/kg at 120 m.
    assert!((15.0..75.0).contains(&d[2].1), "bed off Varna: O2 {}", d[2].1);
    // Surface salinity of the shelf, measured 17.3-17.9 from the delta outwards.
    for i in 0..3 { assert!((17.1..18.1).contains(&d[i].3), "{} {}", sec.nodes[i].name, d[i].3); }
    // No tracer explosions anywhere.
    for node in &sec.nodes {
        assert!(node.col.sal.iter().all(|&v| (0.0..40.0).contains(&v)));
        assert!(node.col.o2.iter().all(|&v| v < 700.0));
    }
}

/// The section after the real history, against measurements of the 2010s
/// (docs/OBSERVED.md), D104.
#[test]
fn section_follows_the_history_to_2018() {
    use black_sea::config::TimelinePath;
    use black_sea::section::Section;
    let mut sec = Section::timeline(TimelinePath::Middle, 1.0);
    sec.run_until(2018.7);
    let on_sigma = |i: usize, layer: f64| {
        let c = &sec.nodes[i].col;
        let s = c.sigma();
        let k = s.iter().position(|&v| v > layer).unwrap();
        let t = (layer - s[k - 1]) / (s[k] - s[k - 1]);
        let at = |f: &[f64]| f[k - 1] + t * (f[k] - f[k - 1]);
        (at(&c.grid.z), at(&c.o2))
    };
    // Depth of sigma-t 16.2 in 2010-2020: 122 m in the centre, 155 m over the slopes.
    let centre = on_sigma(4, 16.2).0;
    let slopes = 0.5 * (on_sigma(3, 16.2).0 + on_sigma(6, 16.2).0);
    assert!((110.0..134.0).contains(&centre), "centre {centre}");
    assert!((143.0..167.0).contains(&slopes), "slopes {slopes}");
    for i in 3..7 {
        let name = sec.nodes[i].name;
        // Measured 4-5.7; the section runs low, as does the three-column model.
        let no3 = sec.nitrate_peak(i);
        assert!((2.5..5.7).contains(&no3), "{name}: nitrate {no3}");
        // Oxygen on sigma-t 15.4 in 2015-2019: 23 umol/kg.
        let o2 = on_sigma(i, 15.4).1;
        assert!((12.0..35.0).contains(&o2), "{name}: oxygen {o2}");
        // Sulfide starts at 16.10-16.15 in the sea. Up to v0.69 it had drifted
        // up to 16.02-16.03 by 2018 (D107).
        let c = &sec.nodes[i].col;
        let s = c.sigma();
        let k = c.h2s.iter().position(|&v| v > 3.0).unwrap();
        let t = (3.0 - c.h2s[k - 1]) / (c.h2s[k] - c.h2s[k - 1]);
        let onset = s[k - 1] + t * (s[k] - s[k - 1]);
        assert!((16.05..16.2).contains(&onset), "{name}: sulfide at {onset}");
    }
}

#[test]
fn grid2d_and_ring_sane() {
    use black_sea::config::Params;
    use black_sea::grid2d::Grid2d;
    use black_sea::ring::Ring;
    let mut g = Grid2d::new(Params::default());
    g.run_years(15.7);
    assert!(g.hypoxic_area_km2() < 60000.0);
    let diag = g.cell_diag();
    assert!(diag.iter().any(|d| d.2 > 200.0), "deep H2S somewhere");
    let mut ring = Ring::new(Params::default());
    ring.run_years(20.7);
    let d = ring.diag();
    assert_eq!(d.len(), 9);
    assert!(d[8].2 > 200.0, "centre H2S {}", d[8].2);
}

#[test]
fn hydraulics_modern_is_unity() {
    use black_sea::config::Params;
    use black_sea::physics::hydraulic_factor;
    assert!((hydraulic_factor(&Params::default()) - 1.0).abs() < 1e-9);
    let deep = Params { sill_depth_m: 70.0, ..Params::default() };
    assert!(hydraulic_factor(&deep) > 2.5);
}

#[test]
fn paleo_relative_uncertain_identity_and_kz_ramp() {
    use black_sea::config::Uncertain;
    use black_sea::paleo::paleo_params;
    // Identity uncertain must reproduce paleo forcing exactly,
    // including the lake kz ramp.
    let lake = paleo_params(9500.0, false, 1.0);
    let id = Uncertain::default().apply_relative(lake);
    assert_eq!(id.kz_scale, lake.kz_scale);
    assert_eq!(id.nutrient, lake.nutrient);
    assert_eq!(id.martin_b, lake.martin_b);
    // Sampled kz scales the ramp, never replaces it.
    let mut u = Uncertain::default();
    u.kz_scale = 2.0;
    assert!((u.apply_relative(lake).kz_scale - 2.0 * lake.kz_scale).abs() < 1e-12);
    assert!(lake.kz_scale > 10.0, "lake kz ramp present");
}

#[test]
fn argo_mission_deterministic_and_profiles() {
    use black_sea::argo::{run_mission, ArgoConfig};
    let cfg = ArgoConfig { years: 1.0, ..ArgoConfig::default() };
    let a = run_mission(&cfg);
    let b = run_mission(&cfg);
    assert_eq!(a.cycles.len(), 36);
    assert_eq!(a.cycles.len(), b.cycles.len());
    for (x, y) in a.cycles.iter().zip(&b.cycles) {
        assert_eq!(x.lon, y.lon);
        assert_eq!(x.lat, y.lat);
        assert_eq!(x.profile.len(), y.profile.len());
    }
    // Central-basin deployment: profiles reach 1000 m, chemocline
    // estimate exists and is in the observed ballpark.
    let c0 = &a.cycles[0];
    assert!(c0.profile.last().unwrap()[0] >= 1000.0);
    assert!(c0.chemocline_est_m > 80.0 && c0.chemocline_est_m < 220.0,
        "chemocline est {}", c0.chemocline_est_m);
    assert!(a.distance_km > 0.0);
    assert!(a.rmse_o2_vs_observed.is_finite());
}

#[test]
fn scenario_roundtrip_json_and_query() {
    use black_sea::scenario::ScenarioState;
    let s = ScenarioState {
        name: "Варна 2050 & beyond".to_string(),
        nutrient: 1.85, warming: 1.5, seed: 7, years: 80.0,
        ..ScenarioState::default()
    }.clamped();
    let back = ScenarioState::from_json(&s.to_json()).unwrap();
    assert_eq!(s, back);
    let back_q = ScenarioState::from_query(&s.to_query());
    assert_eq!(s, back_q);
    // Clamping + unknown fields ignored.
    let wild = ScenarioState::from_json(
        "{\"format\":\"black-sea-scenario\",\"nutrient\":99,\"future\":1}")
        .unwrap();
    assert_eq!(wild.nutrient, 4.0);
    assert!(ScenarioState::from_json("{\"hello\":1}").is_err());
}

#[test]
fn report_contains_diag_and_scenario() {
    use black_sea::report::{report_html, report_markdown, run_report};
    use black_sea::scenario::ScenarioState;
    let s = ScenarioState { years: 20.0, ..ScenarioState::default() };
    let d = run_report(&s);
    let html = report_html(&d);
    assert!(html.contains("Chemocline depth"));
    assert!(html.contains("black-sea-scenario"));
    assert!(html.contains("<svg"));
    let md = report_markdown(&d);
    assert!(md.contains("| Chemocline depth |"));
    assert!(md.contains("history matching is opt-in only"));
}

/// Constant modern forcing must hold the modern redoxcline: a run's
/// result should not depend on how long it lasts.
#[test]
fn modern_redoxcline_holds_for_a_thousand_years() {
    let mut m = Model::new(Params::default());
    m.dt = 5.0 / 365.25;
    let mut last = 0.0;
    for until in [100.7, 300.7, 1000.7] {
        m.run_years(until - last);
        last = until;
        let d = Diagnostics::of(&m);
        assert!((135.0..=165.0).contains(&d.chemocline_m), "{until}: chemocline {}", d.chemocline_m);
        assert!((20.0..=34.0).contains(&d.suboxic_thickness_m), "{until}: suboxic {}", d.suboxic_thickness_m);
    }
    let po4 = m.basin.grid.interp(&m.basin.po4, 150.0);
    assert!((3.0..7.5).contains(&po4), "PO4 at 150 m {po4}");
}

/// The deep column must keep its observed vertical gradient instead of
/// drifting to a homogeneous state on century scales.
#[test]
fn deep_sea_stays_stratified_and_steady() {
    let mut m = Model::new(Params::default());
    m.dt = 5.0 / 365.25;
    m.run_years(100.7);
    let at = |m: &Model, f: &[f64], z: f64| m.basin.grid.interp(f, z);
    let h1 = at(&m, &m.basin.h2s, 1000.0);
    let s1 = *m.basin.sal.last().unwrap();
    m.run_years(200.0);
    let (h300, h2, hb) = (at(&m, &m.basin.h2s, 300.0),
        at(&m, &m.basin.h2s, 1000.0), *m.basin.h2s.last().unwrap());
    assert!(hb > h2 && h2 > h300, "H2S {h300} {h2} {hb}");
    assert!((h2 - h1).abs() < 40.0, "H2S at 1000 m drifts {h1} -> {h2}");
    assert!((m.basin.sal.last().unwrap() - s1).abs() < 0.15);
    assert!((22.0..22.6).contains(m.basin.sal.last().unwrap()));
}

/// Warmer winters form less cold intermediate water, so the basin loses
/// oxygen from below: it held 27 mol/m2 in 1955 and 15 in 2015, and the
/// oxygen limit rose faster than the sulfide onset (Capet et al. 2016;
/// Konovalov & Murray 2001).
#[test]
fn warm_winters_starve_the_oxycline() {
    use black_sea::physics::cold_water_formation;
    assert!((cold_water_formation(0.0) - 1.0).abs() < 1e-12);
    assert!(cold_water_formation(3.0) < 0.25 && cold_water_formation(-1.0) > 1.4);
    let run = |warming: f64| {
        let mut m = Model::new(Params { warming, ..Params::default() });
        m.run_years(60.7);
        (oxygen_stock(&m).0, Diagnostics::of(&m).chemocline_m)
    };
    let (now, mild, warm) = (run(0.0), run(1.0), run(3.0));
    // No measurement covers +3 C; the fit of D92 puts the chemocline at 111 m.
    assert!(now.0 > mild.0 + 0.5 && mild.0 > warm.0 + 0.5, "O2 {now:?} {mild:?} {warm:?}");
    assert!(now.0 - warm.0 < 12.0, "O2 {now:?} {warm:?}");
    assert!(now.1 > mild.1 && mild.1 > warm.1 && warm.1 > 80.0, "chemocline {now:?} {mild:?} {warm:?}");
}

/// Oxygen above the 20 umol/kg limit, mol/m2, and the depth of that limit
/// (the measures of Capet et al. 2016).
fn oxygen_stock(m: &Model) -> (f64, f64) {
    let b = &m.basin;
    let i = (1..b.grid.n()).find(|&i| b.o2[i] < 20.0).unwrap();
    let t = (b.o2[i - 1] - 20.0) / (b.o2[i - 1] - b.o2[i]);
    let stock: f64 = (0..i).map(|k| b.o2[k] * b.grid.dz[k]).sum();
    (stock * 1.015e-3, b.grid.z[i - 1] + t * (b.grid.z[i] - b.grid.z[i - 1]))
}

/// Measured oxygen above the 20 umol/kg limit (mol/m2) and the depth of that
/// limit (m), yearly means of the open basin. Generated using E.U. Copernicus
/// Marine Service Information, doi 10.48670/moi-00213 (Capet et al. 2016).
const OXYGEN_RECORD: [(i64, f64, f64); 53] = [
    (1955, 27.2, 138.0), (1956, 27.4, 138.0), (1957, 28.4, 151.0), (1958, 28.1, 139.0),
    (1959, 23.3, 123.0), (1961, 26.7, 139.0), (1962, 26.7, 138.0), (1963, 25.6, 124.0),
    (1964, 26.8, 136.0), (1965, 25.9, 131.0), (1966, 25.5, 130.0), (1967, 23.8, 130.0),
    (1968, 25.9, 124.0), (1969, 29.8, 146.0), (1970, 27.9, 150.0), (1972, 26.1, 141.0),
    (1973, 27.6, 134.0), (1974, 26.6, 136.0), (1975, 25.0, 127.0), (1976, 24.2, 114.0),
    (1977, 26.0, 125.0), (1978, 19.7, 102.0), (1979, 25.2, 125.0), (1980, 22.2, 108.0),
    (1981, 21.0, 113.0), (1982, 22.2, 111.0), (1983, 23.0, 106.0), (1984, 22.8, 118.0),
    (1985, 22.9, 105.0), (1986, 21.9, 103.0), (1987, 23.0, 102.0), (1988, 23.8, 112.0),
    (1989, 24.0, 115.0), (1990, 21.6, 107.0), (1991, 21.3, 103.0), (1993, 27.3, 122.0),
    (1994, 23.8, 118.0), (1995, 27.8, 127.0), (1996, 27.3, 132.0), (2001, 18.5, 105.0),
    (2003, 21.9, 100.0), (2005, 16.4, 100.0), (2010, 17.5, 86.0), (2012, 20.5, 101.0),
    (2013, 16.7, 91.0), (2014, 15.8, 91.0), (2015, 15.9, 83.0), (2016, 14.7, 73.0),
    (2017, 16.9, 83.0), (2018, 17.4, 92.0), (2019, 14.9, 86.0), (2020, 16.5, 98.0),
    (2021, 13.1, 84.0),
];

/// The model follows the yearly record: the level, the trend and the low
/// values since 2001 (D91). Single years scatter by 1-2 mol/m2 in the data.
/// The record holds yearly means, so the model gives yearly means too; its
/// Septembers, used up to v0.74, hold 0.8 mol/m2 less (D112).
#[test]
fn oxygen_follows_the_record_1955_to_2021() {
    use black_sea::config::TimelinePath;
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let rows: Vec<_> = OXYGEN_RECORD.iter().map(|&(year, stock, depth)| {
        let (mut s, mut z) = (0.0, 0.0);
        for month in 0..12 {
            m.run_until(year as f64 + (month as f64 + 0.5) / 12.0);
            let now = oxygen_stock(&m);
            s += now.0 / 12.0;
            z += now.1 / 12.0;
        }
        (year, s, stock, z - depth)
    }).collect();
    let n = rows.len() as f64;
    let rms = |f: &dyn Fn(&(i64, f64, f64, f64)) -> f64|
        (rows.iter().map(|r| f(r).powi(2)).sum::<f64>() / n).sqrt();
    let (stock, depth) = (rms(&|r| r.1 - r.2), rms(&|r| r.3));
    assert!(stock < 2.7 && depth < 13.0, "rms {stock} mol/m2, {depth} m");
    let mean = |from: i64, to: i64, f: &dyn Fn(&(i64, f64, f64, f64)) -> f64| {
        let v: Vec<f64> = rows.iter().filter(|r| (from..=to).contains(&r.0)).map(f).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    for (from, to) in [(1955, 1976), (1977, 1991), (1993, 1996), (2001, 2010), (2012, 2021)] {
        let miss = mean(from, to, &|r| r.1 - r.2);
        assert!(miss.abs() < 2.5, "{from}-{to}: off by {miss} mol/m2");
    }
    let loss = |f: &dyn Fn(&(i64, f64, f64, f64)) -> f64|
        1.0 - mean(2012, 2021, f) / mean(1955, 1964, f);
    let (model, data) = (loss(&|r| r.1), loss(&|r| r.2));
    assert!((model - data).abs() < 0.08, "loss {model} vs {data}");
}

/// Oxygen between the sunlit water and 50 m falls from spring to autumn as in the
/// floats. Up to v0.74 nothing used oxygen there: the model held 23 umol/kg too
/// much on average and lost 12 from spring to autumn, against 34 (D112).
#[test]
fn thermocline_loses_oxygen_over_the_summer() {
    use black_sea::{config::TimelinePath, observed::O2_BY_SEASON};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    m.run_until(2012.0);
    let mut model = [[0.0; 4]; O2_BY_SEASON.len()];
    for month in 0..96 {
        m.run_until(2012.0 + (month as f64 + 0.5) / 12.0);
        let season = (month % 12 + 1) / 3 % 4;
        for (row, (z, _)) in model.iter_mut().zip(O2_BY_SEASON) {
            row[season] += m.basin.grid.interp(&m.basin.o2, z) / 24.0;
        }
    }
    let n = O2_BY_SEASON.len() as f64;
    let (mut square, mut lost, mut seen_lost) = (0.0, 0.0, 0.0);
    for (row, (_, seen)) in model.iter().zip(&O2_BY_SEASON) {
        square += row.iter().zip(seen).map(|(v, s)| (v - s).powi(2)).sum::<f64>() / (4.0 * n);
        lost += (row[1] - row[3]) / n;
        seen_lost += (seen[1] - seen[3]) / n;
    }
    println!("rms {}, lost {lost} vs {seen_lost}", square.sqrt());
    assert!(square.sqrt() < 14.0, "rms {}: {model:?}", square.sqrt());
    assert!((lost - seen_lost).abs() < 15.0, "lost {lost} vs {seen_lost}");
}

/// Salinity must match the casts, also after the slow layers below 200 m have
/// had centuries to drift. (Up to v0.53 it was 1.5 too high at 100 m.)
#[test]
fn salinity_matches_the_casts() {
    let mut m = Model::new(Params::default());
    m.dt = 5.0 / 365.25;
    for _ in 0..2 {
        m.run_years(300.0);
        for row in black_sea::observed::OBSERVED.iter().filter(|r| r.0 >= 50.0 && r.0 <= 2000.0) {
            let s = m.basin.grid.interp(&m.basin.sal, row.0);
            let limit = if row.0 <= 80.0 { 0.4 } else { 0.2 }; // winter mixing reaches 60 m
            assert!((s - row.2).abs() < limit, "S at {} m: {s} vs {}", row.0, row.2);
        }
    }
}

/// Depth of sigma-t 16.2 in the deep basin, m: five-year means from the World
/// Ocean Database (docs/OBSERVED.md).
const SIGMA_16_2: [(i64, f64); 9] = [
    (1957, 164.0), (1962, 167.0), (1972, 165.0), (1977, 162.0), (1987, 148.0),
    (1992, 142.0), (2007, 140.0), (2017, 134.0), (2022, 127.0),
];

/// The density layers rise as measured and carry the sulfide with them. Its
/// boundary (3 umol/kg) stays near sigma-t 16.10-16.15, as cruises find.
#[test]
fn sulfide_rises_with_its_density_layer() {
    use black_sea::config::TimelinePath;
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    for (year, depth) in SIGMA_16_2 {
        m.run_until(year as f64 + 0.7);
        let b = &m.basin;
        let sigma = b.sigma();
        let first = |v: &[f64], limit: f64| {
            let i = (1..v.len()).find(|&i| b.grid.z[i] > 40.0 && v[i] > limit).unwrap();
            let t = (limit - v[i - 1]) / (v[i] - v[i - 1]);
            b.grid.z[i - 1] + t * (b.grid.z[i] - b.grid.z[i - 1])
        };
        let layer = first(&sigma, 16.2);
        assert!((layer - depth).abs() < 15.0, "{year}: sigma 16.2 at {layer} m vs {depth}");
        let at = b.grid.interp(&sigma, first(&b.h2s, 3.0));
        assert!((16.0..16.27).contains(&at), "{year}: sulfide starts at sigma {at}");
    }
}

/// Highest nitrate in the water column, umol/kg, and the allowed miss. For
/// 2017-2019 a float gives 5.7 and cruises at most 4 (docs/OBSERVED.md).
const NITRATE_MAXIMUM: [(i64, i64, f64, f64); 4] = [
    (1977, 1984, 7.3, 2.5), (1985, 1989, 5.4, 2.5), (1993, 1998, 5.3, 2.5),
    (2017, 2019, 4.85, 0.9),
];

/// The layer without oxygen or sulfide is as thick as measured, and nitrate,
/// which keeps the two apart, is neither piled up nor used up.
#[test]
fn suboxic_layer_and_nitrate_match_the_casts() {
    use black_sea::{config::TimelinePath, observed::SUBOXIC};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let years: Vec<_> = (1977..2025).map(|year| {
        m.run_until(year as f64 + 0.7);
        (year, Diagnostics::of(&m).suboxic_thickness_m,
         m.basin.no3.iter().cloned().fold(0.0, f64::max))
    }).collect();
    let mean = |from: i64, to: i64, f: &dyn Fn(&(i64, f64, f64)) -> f64| {
        let v: Vec<f64> = years.iter().filter(|r| (from..=to).contains(&r.0)).map(f).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    for (from, to, seen) in SUBOXIC {
        let layer = mean(from, to, &|r| r.1);
        assert!((layer - seen).abs() < 13.0, "{from}-{to}: {layer} m vs {seen}");
    }
    for (from, to, seen, limit) in NITRATE_MAXIMUM {
        let peak = mean(from, to, &|r| r.2);
        assert!((peak - seen).abs() < limit, "{from}-{to}: nitrate {peak} vs {seen}");
    }
}

/// The time step is a matter of accuracy, not of chemistry (D103). Up to v0.65
/// nitrate peaked at 8.1 umol/kg with steps of 2 days and at 6.5 with 5.
#[test]
fn nitrate_does_not_depend_on_the_time_step() {
    let run = |days: f64| {
        let mut m = Model::new(Params::default());
        m.dt = days / 365.25;
        m.run_years(60.7);
        (m.basin.no3.iter().cloned().fold(0.0, f64::max),
         m.basin.grid.interp(&m.basin.nh4, 200.0))
    };
    let (fine, coarse) = (run(2.0), run(5.0));
    assert!((fine.0 - coarse.0).abs() < 0.3, "nitrate {fine:?} {coarse:?}");
    assert!((fine.1 / coarse.1 - 1.0).abs() < 0.05, "ammonium {fine:?} {coarse:?}");
}

/// Depth of salinity 19.0, the top of the halocline, m (first of five years,
/// World Ocean Database, docs/OBSERVED.md).
const HALOCLINE_TOP: [(i64, f64); 14] = [
    (1955, 71.0), (1960, 72.0), (1965, 68.0), (1970, 77.0), (1975, 75.0),
    (1980, 77.0), (1985, 73.0), (1990, 70.0), (1995, 69.0), (2000, 73.0),
    (2005, 70.0), (2010, 66.0), (2015, 66.0), (2020, 56.0),
];

/// The oxygen-rich upper layers lie as deep as measured and hold the measured
/// oxygen. Up to v0.57 the water above the halocline was too fresh and too
/// thick: oxygen on sigma-t 14.7 was off by 51 umol/kg rms, now by 23 (D94).
#[test]
fn upper_layers_match_the_casts() {
    use black_sea::{config::TimelinePath, observed::O2_ON_LAYERS, physics::salinity_depth};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let mut years = Vec::new();
    for year in 1955..2025 {
        let (mut depth, mut o2) = (0.0, 0.0);
        for season in [0.2, 0.7] {
            m.run_until(year as f64 + season);
            let b = &m.basin;
            let sigma = b.sigma();
            let i = (1..sigma.len()).find(|&i| sigma[i] > 14.7).unwrap();
            let t = ((14.7 - sigma[i - 1]) / (sigma[i] - sigma[i - 1])).max(0.0);
            depth += 0.5 * salinity_depth(b, 19.0);
            o2 += 0.5 * (b.o2[i - 1] + t * (b.o2[i] - b.o2[i - 1]));
        }
        years.push((year, depth, o2));
    }
    let mean = |from: i64, to: i64, f: &dyn Fn(&(i64, f64, f64)) -> f64| {
        let v: Vec<f64> = years.iter().filter(|r| (from..=to).contains(&r.0)).map(f).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    for (from, seen) in HALOCLINE_TOP {
        let depth = mean(from, from + 4, &|r| r.1);
        assert!((depth - seen).abs() < 5.0, "{from}: salinity 19 at {depth} m vs {seen}");
    }
    let misses: Vec<f64> = O2_ON_LAYERS.iter()
        .map(|&(from, to, seen)| mean(from, to, &|r| r.2) - seen[0]).collect();
    let rms = (misses.iter().map(|x| x * x).sum::<f64>() / misses.len() as f64).sqrt();
    assert!(rms < 32.0, "oxygen on sigma-t 14.7 off by {rms}: {misses:?}");
}

/// Oxygen on the upper density layers rose after 2020 although the winters formed
/// almost no cold water: the surface had become saltier, so winter water was denser
/// than before (D115). On sigma-t 15.4 it rose only once respiration moved up with
/// the layers and salt reached deeper (D116). Measured +38, +26 and +11 umol/kg; v0.77 gives +6 and +3 on
/// the first two, v0.78 +2 on the third.
#[test]
fn oxygen_rises_after_2020_without_cold_winters() {
    use black_sea::{config::TimelinePath, observed::O2_ON_LAYERS};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let mut means = [[0.0; 3]; 2];
    for year in 2015..2025 {
        for season in [0.2, 0.7] {
            m.run_until(year as f64 + season);
            let (b, sigma) = (&m.basin, m.basin.sigma());
            for (k, layer) in [14.7, 15.0, 15.4].into_iter().enumerate() {
                let i = (1..sigma.len()).find(|&i| sigma[i] > layer).unwrap();
                let t = ((layer - sigma[i - 1]) / (sigma[i] - sigma[i - 1])).max(0.0);
                means[(year - 2015) / 5][k] += 0.1 * (b.o2[i - 1] + t * (b.o2[i] - b.o2[i - 1]));
            }
        }
    }
    let seen = O2_ON_LAYERS.last().unwrap().2;
    println!("{means:?}, measured {seen:?}");
    for (k, least) in [15.0, 10.0, 6.0].into_iter().enumerate() {
        let rise = means[1][k] - means[0][k];
        assert!(rise > least, "layer {k}: rise {rise}");
        assert!((means[1][k] - seen[k]).abs() < 28.0, "layer {k}: {} vs {}", means[1][k], seen[k]);
    }
}

/// Layers that have risen must stay up on their own. With mixing and the plume
/// at fixed depths they sank back, and holding them took twice the recorded
/// rise, which hauled sulfide up through them (D106; v0.68 needs 0.70 m/yr).
#[test]
fn risen_layers_do_not_need_a_false_upwelling() {
    use black_sea::{config::TimelinePath, physics::{rise_speed, salinity_depth}};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    m.run_until(2014.0);
    let (mut lift, mut steps) = (0.0, 0.0);
    while m.calendar_year() < 2018.0 {
        m.step();
        lift += rise_speed(salinity_depth(&m.basin, 20.5), m.params.halocline_m.unwrap());
        steps += 1.0;
    }
    assert!(lift / steps < 0.5, "lift {} m/yr", lift / steps);
}

/// Sulfide and ammonium below the suboxic layer, on density layers, against the
/// Knorr cruises of 1988, 2001 and 2003. Up to v0.70 the model started from a
/// composite with nearly three times the ammonium, and held 26 umol/kg at
/// sigma-t 16.5 where 13-15 are measured (D108).
#[test]
fn sulfide_and_ammonium_match_the_cruises() {
    use black_sea::{config::TimelinePath, observed::KNORR};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let mut model = Vec::new();
    for year in [1988.5, 2001.4, 2003.3] {
        m.run_until(year);
        let b = &m.basin;
        let sigma = b.sigma();
        model.push(KNORR.map(|row| {
            let i = (1..sigma.len()).find(|&i| sigma[i] > row.0).unwrap();
            let t = (row.0 - sigma[i - 1]) / (sigma[i] - sigma[i - 1]);
            let at = |f: &[f64]| f[i - 1] + t * (f[i] - f[i - 1]);
            (at(&b.h2s), at(&b.nh4))
        }));
    }
    for (k, (layer, h2s, nh4)) in KNORR.iter().enumerate() {
        for (cruise, seen) in h2s.iter().enumerate() {
            let v = model[cruise][k].0;
            assert!((v - seen).abs() < 4.0 + 0.2 * seen, "H2S at {layer}, cruise {cruise}: {v} vs {seen}");
        }
        for (cruise, seen) in nh4.iter().enumerate() {
            let v = model[cruise][k].1;
            assert!((v - seen).abs() < 3.0 + 0.2 * seen, "NH4 at {layer}, cruise {cruise}: {v} vs {seen}");
        }
    }
}

/// Phosphate on density layers against the same cruises: about 1 umol/kg down to
/// sigma-t 15.9, then a steep rise to a peak where the sulfide starts. Up to
/// v0.71 the oxides trapped almost none and the model held 4-5 above the
/// sulfide (D109).
#[test]
fn phosphate_matches_the_cruises() {
    use black_sea::{config::TimelinePath, observed::KNORR_PO4};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    for (cruise, year) in [1988.5, 2001.4, 2003.3].into_iter().enumerate() {
        m.run_until(year);
        let b = &m.basin;
        let sigma = b.sigma();
        for (layer, seen) in KNORR_PO4 {
            let i = (1..sigma.len()).find(|&i| sigma[i] > layer).unwrap();
            let t = (layer - sigma[i - 1]) / (sigma[i] - sigma[i - 1]);
            let v = b.po4[i - 1] + t * (b.po4[i] - b.po4[i - 1]);
            // On the steep rise 0.05 in sigma-t is worth 2 umol/kg.
            let limit = if (15.95..16.25).contains(&layer) { 2.5 } else { 1.4 };
            let seen = seen[cruise];
            assert!((v - seen).abs() < limit, "PO4 at {layer}, {year}: {v} vs {seen}");
        }
    }
}

/// Dissolved manganese on density layers: a maximum of about 8 umol/kg below the
/// sulfide onset and about 5 in the deep water. Up to v0.72 the bed fed the
/// bottom water, and the model held 9 there (D110).
#[test]
fn manganese_matches_the_casts() {
    use black_sea::{config::TimelinePath, observed::MN2_ON_LAYERS};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    for (cast, year) in [2002.5, 2015.7].into_iter().enumerate() {
        m.run_until(year);
        let b = &m.basin;
        let sigma = b.sigma();
        for (layer, first, second) in MN2_ON_LAYERS {
            let Some(seen) = [first, Some(second)][cast] else { continue };
            let i = (1..sigma.len()).find(|&i| sigma[i] > layer).unwrap();
            let t = (layer - sigma[i - 1]) / (sigma[i] - sigma[i - 1]);
            let v = b.mn2[i - 1] + t * (b.mn2[i] - b.mn2[i - 1]);
            // On the steep rise 0.05 in sigma-t is worth 1.5 umol/kg.
            let limit = if (15.95..16.35).contains(&layer) { 2.7 } else { 1.2 };
            assert!((v - seen).abs() < limit, "Mn at {layer}, {year}: {v} vs {seen}");
        }
    }
    for z in [1000.0, 1500.0, 2000.0] {
        let (v, seen) = (m.basin.grid.interp(&m.basin.mn2, z), black_sea::observed::at(z, 8));
        assert!((v - seen).abs() < 1.0, "Mn at {z} m: {v} vs {seen}");
    }
}

/// The deep phosphate store takes millennia to change. The measured budget
/// (Dijkstra et al. 2014) has it grow by less than 5% in 1,000 years at today's
/// river load; before the loads rose it should have been steady. Up to v0.73 it
/// grew by 8% (D111).
#[test]
fn deep_phosphate_store_follows_the_budget() {
    use black_sea::model::inventory;
    let growth = |nutrient: f64| {
        let mut m = Model::new(Params { nutrient, ..Params::default() });
        m.dt = 5.0 / 365.25;
        m.run_years(50.0);
        let start = inventory(&m.basin, &m.basin.po4);
        m.run_years(1000.0);
        inventory(&m.basin, &m.basin.po4) / start - 1.0
    };
    let (today, natural) = std::thread::scope(|s| {
        let today = s.spawn(|| growth(1.0));
        let natural = growth(0.45);
        (today.join().unwrap(), natural)
    });
    assert!((0.0..0.05).contains(&today), "today's load: {today}");
    assert!(natural.abs() < 0.015, "natural load: {natural}");
}

/// The density layers below the cold core warm and cool as in the casts, 1955-2024.
/// Up to v0.75 the eddies brought down oxygen but not the cold: sigma-t 15.4 was
/// 0.4 degC too warm in 1994, and stayed the same to 2001 instead of warming (D113).
/// v0.75 misses all five limits.
#[test]
fn density_layers_cool_and_warm_with_the_winters() {
    use black_sea::{config::TimelinePath, observed::{T_LAYERS, T_ON_LAYERS}};
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let mut years = Vec::new();
    for year in 1955..2025 {
        let mut mean = [0.0; T_LAYERS.len()];
        for season in 0..4 {
            m.run_until(year as f64 + (season as f64 + 0.5) / 4.0);
            let (b, sigma) = (&m.basin, m.basin.sigma());
            for (t, layer) in mean.iter_mut().zip(T_LAYERS) {
                let i = (1..sigma.len()).rev().find(|&i| sigma[i - 1] <= layer).unwrap();
                let part = (layer - sigma[i - 1]) / (sigma[i] - sigma[i - 1]);
                *t += 0.25 * (b.temp[i - 1] + part * (b.temp[i] - b.temp[i - 1]));
            }
        }
        years.push(mean);
    }
    for (k, (layer, limit)) in T_LAYERS.iter().zip([0.24, 0.24, 0.22, 0.18, 0.13]).enumerate() {
        let square: f64 = T_ON_LAYERS.iter().map(|(from, seen)| {
            let at = (from - 1955) as usize;
            let model = years[at..at + 5].iter().map(|y| y[k]).sum::<f64>() / 5.0;
            (model - seen[k]).powi(2)
        }).sum();
        let rms = (square / T_ON_LAYERS.len() as f64).sqrt();
        println!("sigma-t {layer}: rms {rms:.3}");
        assert!(rms < limit, "sigma-t {layer}: temperature off by {rms}");
    }
    // 2020-2024: up to v0.76 the winters were guessed after 2019 and these were 0.21-0.25 too cold (D114).
    for (k, layer) in T_LAYERS.iter().enumerate().take(2) {
        let model = years[2020 - 1955..].iter().map(|y| y[k]).sum::<f64>() / 5.0;
        let off = model - T_ON_LAYERS.last().unwrap().1[k];
        println!("sigma-t {layer}, 2020-2024: {off:+.2}");
        assert!(off.abs() < 0.15, "sigma-t {layer} in 2020-2024: off by {off}");
    }
    let warmed = years[2001 - 1955][2] - years[1994 - 1955][2];
    println!("1994-2001: {warmed:.2}");
    assert!((0.1..0.9).contains(&warmed), "1994 to 2001: {warmed}, measured 0.48");
}
