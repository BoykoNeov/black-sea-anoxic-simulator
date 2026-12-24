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
    assert!((14.0..=40.0).contains(&d.suboxic_thickness_m), "suboxic {}", d.suboxic_thickness_m);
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
    for dim in 0..9 {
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
    let members = vec![det, bad];
    assert_eq!(history::retained_indices(&members, 3.0), vec![0]);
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
    assert!((5.0..9.0).contains(&po4), "mean PO4 {po4}");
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
    // No tracer explosions anywhere.
    for node in &sec.nodes {
        assert!(node.col.sal.iter().all(|&v| (0.0..40.0).contains(&v)));
        assert!(node.col.o2.iter().all(|&v| v < 700.0));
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
        assert!((16.0..=36.0).contains(&d.suboxic_thickness_m), "{until}: suboxic {}", d.suboxic_thickness_m);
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
    assert!(now.0 > mild.0 + 0.5 && mild.0 > warm.0 + 0.5, "O2 {now:?} {mild:?} {warm:?}");
    assert!(now.0 - warm.0 < 12.0, "O2 {now:?} {warm:?}");
    assert!(now.1 > mild.1 && mild.1 > warm.1 && warm.1 > 85.0, "chemocline {now:?} {mild:?} {warm:?}");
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

/// The oxygen record: 27 mol/m2 down to 140 m in 1955, 15 down to 90 m in
/// 2015, with a pause around 1993 when cold winters hid the higher oxygen
/// use. The model gets the course and about two thirds of the loss.
#[test]
fn oxygen_declines_from_1955_to_2015() {
    use black_sea::config::TimelinePath;
    let mut m = Model::timeline(TimelinePath::Middle, 1.0);
    let mut at = |year: f64| { m.run_until(year + 0.7); oxygen_stock(&m) };
    let (y1955, y1980, y1993, y2015) = (at(1955.0), at(1980.0), at(1993.0), at(2015.0));
    assert!((25.0..31.0).contains(&y1955.0) && (130.0..150.0).contains(&y1955.1), "1955 {y1955:?}");
    assert!(y1980.0 < y1955.0 - 2.0, "1980 {y1980:?}");
    assert!(y1993.0 > y1980.0 + 1.0, "1993 {y1993:?}");
    assert!(y2015.0 < 0.75 * y1955.0 && y2015.1 < y1955.1 - 20.0, "2015 {y2015:?}");
}
