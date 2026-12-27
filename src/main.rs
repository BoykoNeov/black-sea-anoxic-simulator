//! Command-line interface. Examples:
//!   black-sea run --scenario modern --years 100 --out profile.csv
//!   black-sea timeline --path recovery --out timeseries.csv
//!   black-sea compare
//!   black-sea validate

use black_sea::config::{Params, Scenario, TimelinePath, Uncertain};
use black_sea::ensemble::{band, deterministic, run_ensemble, run_samples,
                          sensitivities, EnsembleMode, MemberResult};
use black_sea::history;
use black_sea::diagnostics::{wreck_integrity, Diagnostics};
use black_sea::io;
use black_sea::model::Model;
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> &'static str {
    "Black Sea anoxic-sea simulator (offline, std-only Rust)\n\
     \n\
     USAGE:\n\
     \x20 black-sea run [--scenario NAME] [--years N] [--nutrient X] [--mixing X]\n\
     \x20               [--bosphorus X] [--warming X] [--rim X] [--mnemiopsis X]\n\
     \x20               [--variability X] [--seed S] [--out profile.csv]\n\
     \x20 black-sea timeline --path recovery|middle|fossil [--rim X] [--out series.csv]\n\
     \x20 black-sea compare [--rim X]\n\
     \x20 black-sea ensemble [--path recovery|middle|fossil | --scenario NAME]\n\
     \x20               [--members N] [--seed S] [--years N] [--rim X]\n\
     \x20               [--out members.csv] [--bands bands.csv]\n\
     \x20 black-sea history-match [--members N] [--seed S] [--waves 1|2]\n\
     \x20               [--cutoff I] [--out retained.csv]\n\
     \x20 black-sea paleo [--catastrophic] [--inflow X] [--out series.csv]\n\
     \x20 black-sea paleo-ensemble [--members N] [--seed S] [--catastrophic]\n\
     \x20 black-sea report [--scenario-file s.json] [overrides] [--name X]\n\
     \x20               [--format html|md] [--out report.html]\n\
     \x20 black-sea scenario [overrides] [--name X] [--out s.json]\n\
     \x20 black-sea argo [--lon X] [--lat Y] [--years N] [--seed S]\n\
     \x20               [--park M] [--profile-depth M] [--o2-drift X] [--no-noise]\n\
     \x20 black-sea observed   (model vs composite observed profile, RMSE)\n\
     \x20 black-sea section [--years N] [--nutrient X] [--rim X] [--out grid.csv]\n\
     \x20 black-sea section --year 2025 [--path recovery|middle|fossil] [--rim X] [--out grid.csv]\n\
     \x20 black-sea gui [--port N] [--no-open]   (local GUI in your browser)\n\
     \x20 black-sea validate\n\
     \n\
     Scenarios: modern | eutrophication | preindustrial | warming3 | open-strait | closed-strait"
}

struct Args(Vec<String>);
impl Args {
    fn get(&self, flag: &str) -> Option<String> {
        self.0.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
    }
    fn f64(&self, flag: &str) -> Option<f64> {
        self.get(flag).and_then(|v| v.parse().ok())
    }
}

fn apply_overrides(args: &Args, p: &mut Params) {
    if let Some(v) = args.f64("--nutrient") { p.nutrient = v; }
    if let Some(v) = args.f64("--mixing") { p.mixing = v; }
    if let Some(v) = args.f64("--bosphorus") { p.bosphorus = v; }
    if let Some(v) = args.f64("--warming") { p.warming = v; }
    if let Some(v) = args.f64("--rim") { p.rim = v; }
    if let Some(v) = args.f64("--mnemiopsis") { p.mnemiopsis = v.clamp(0.0, 1.0); }
    if let Some(v) = args.f64("--sill") { p.sill_depth_m = v.clamp(0.0, 200.0); }
    if let Some(v) = args.f64("--strait-width") { p.strait_width_m = v.clamp(0.0, 10000.0); }
}

fn september_shelf_o2(m: &mut Model) -> f64 {
    // Advance to September (frac 0.70) of the current year if needed.
    let frac = m.year.rem_euclid(1.0);
    let delta = if frac < 0.70 { 0.70 - frac } else { 1.70 - frac };
    m.run_years(delta);
    *m.shelf.o2.last().unwrap()
}

fn cmd_run(args: &Args) -> Result<(), String> {
    let scenario = match args.get("--scenario") {
        Some(name) => Scenario::from_name(&name)
            .ok_or_else(|| format!("unknown scenario '{name}'\n{}", Scenario::NAMES))?,
        None => Scenario::Modern,
    };
    let mut params = scenario.params();
    apply_overrides(args, &mut params);
    let years = args.f64("--years").unwrap_or(100.0);
    let mut m = Model::new(params);
    if let Some(v) = args.f64("--variability") {
        m.set_variability(v, args.f64("--seed").unwrap_or(42.0) as u64);
        // September sampling over the final 30 years: hypoxia as a
        // frequency, not a snapshot.
        let spin = (years - 30.0).max(0.0);
        m.run_years(spin);
        let (mut shelf_hyp, mut coast_hyp, mut n) = (0, 0, 0);
        let (mut shelf_sum, mut coast_sum) = (0.0, 0.0);
        for _ in 0..30 {
            let frac = m.year.rem_euclid(1.0);
            let delta = if frac < 0.70 { 0.70 - frac } else { 1.70 - frac };
            m.run_years(delta);
            let d = Diagnostics::of(&m);
            if d.shelf_bottom_o2 < 60.0 { shelf_hyp += 1; }
            if d.coast_bottom_o2 < 60.0 { coast_hyp += 1; }
            shelf_sum += d.shelf_bottom_o2;
            coast_sum += d.coast_bottom_o2;
            n += 1;
            m.run_years(0.30);
        }
        println!("Interannual variability (amplitude {v}, seed {}): last {n} Septembers",
                 args.f64("--seed").unwrap_or(42.0) as u64);
        println!("  NW shelf hypoxic {shelf_hyp}/{n} years, mean Sep O2 {:.0}",
                 shelf_sum / n as f64);
        println!("  Bulgarian coast hypoxic {coast_hyp}/{n} years, mean Sep O2 {:.0}",
                 coast_sum / n as f64);
    } else {
        m.run_years(years);
    }
    let sep = september_shelf_o2(&mut m);
    let d = Diagnostics::of(&m);
    d.print(&format!("Scenario after {years:.0} years (+ to September):"));
    println!("  shelf bottom O2 (Sep) {sep:.0} umol/kg");
    println!("  Greek wreck integrity (2000 m, 2425 yr) {:.0}%",
             100.0 * wreck_integrity(&m, 2000.0, 2425.0, false));
    println!("  Roman wreck integrity (210 m, 1925 yr)  {:.0}%",
             100.0 * wreck_integrity(&m, 210.0, 1925.0, false));
    if let Some(out) = args.get("--out") {
        io::write_profile_csv(&m, &PathBuf::from(&out)).map_err(|e| e.to_string())?;
        println!("Wrote {out}");
    }
    Ok(())
}

fn run_timeline(path: TimelinePath, rim: f64) -> (Vec<(f64, f64, f64, f64)>, Model) {
    let mut m = Model::timeline(path, rim);
    let mut rows = Vec::new();
    for yr in 1950..=2099 {
        m.run_until(yr as f64 + 0.70); // September sample
        let d = Diagnostics::of(&m);
        rows.push((yr as f64 + 0.70, d.chemocline_m, d.shelf_bottom_o2, d.bottom_h2s));
    }
    m.run_until(2100.0);
    (rows, m)
}

fn cmd_timeline(args: &Args) -> Result<(), String> {
    let path = args.get("--path")
        .and_then(|n| TimelinePath::from_name(&n))
        .ok_or("timeline needs --path recovery|middle|fossil")?;
    let rim = args.f64("--rim").unwrap_or(1.0);
    let (rows, mut m) = run_timeline(path, rim);
    for target in [1950.7, 1988.7, 2025.7, 2050.7, 2099.7] {
        if let Some(r) = rows.iter().min_by(|a, b| {
            (a.0 - target).abs().partial_cmp(&(b.0 - target).abs()).unwrap()
        }) {
            println!("{} Sep: chemocline {:.0} m, shelf bottom O2 {:.0} umol/kg, bottom H2S {:.0}",
                     r.0.floor() as i64, r.1, r.2, r.3);
        }
    }
    let sep = september_shelf_o2(&mut m);
    Diagnostics::of(&m).print(&format!("{} at 2100:", path.name()));
    println!("  shelf bottom O2 (Sep) {sep:.0} umol/kg");
    if let Some(out) = args.get("--out") {
        io::write_timeseries_csv(&rows, &PathBuf::from(&out)).map_err(|e| e.to_string())?;
        println!("Wrote {out}");
    }
    Ok(())
}

fn cmd_compare(args: &Args) -> Result<(), String> {
    let rim = args.f64("--rim").unwrap_or(1.0);
    println!("Comparing 1950-2100 futures (Rim Current {rim:.2}x)...");
    let mut results = Vec::new();
    for path in TimelinePath::ALL {
        let (rows, m) = run_timeline(path, rim);
        let at = |yr: f64| rows.iter()
            .min_by(|a, b| (a.0 - yr).abs().partial_cmp(&(b.0 - yr).abs()).unwrap())
            .copied().unwrap();
        let d = Diagnostics::of(&m);
        results.push((path, at(2050.7), at(2099.7), d,
                      wreck_integrity(&m, 210.0, 1925.0, false)));
    }
    println!("\n{:<28}{:>14}{:>14}{:>20}", "", "Recovery", "Middle road", "Fossil & fertiliser");
    let row = |label: &str, vals: Vec<String>| {
        println!("{label:<28}{:>14}{:>14}{:>20}", vals[0], vals[1], vals[2]);
    };
    row("Shelf O2 Sep 2050 (umol/kg)", results.iter().map(|r| format!("{:.0}", r.1.2)).collect());
    row("Shelf O2 Sep 2099 (umol/kg)", results.iter().map(|r| format!("{:.0}", r.2.2)).collect());
    row("Chemocline 2099 (m)", results.iter().map(|r| format!("{:.0}", r.2.1)).collect());
    row("Fish habitat 2100 (m)", results.iter().map(|r| format!("0-{:.0}", r.3.fish_habitat_m)).collect());
    row("Bottom H2S 2099 (umol/kg)", results.iter().map(|r| format!("{:.0}", r.2.3)).collect());
    row("Roman wreck integrity", results.iter().map(|r| format!("{:.0}%", 100.0 * r.4)).collect());
    row("Surface pH 2100", results.iter().map(|r| format!("{:.2}", r.3.surface_ph)).collect());
    row("Surface pCO2 2100 (uatm)", results.iter().map(|r| format!("{:.0}", r.3.surface_pco2)).collect());
    row("Deep Mn2+ 2100 (umol/kg)", results.iter().map(|r| format!("{:.1}", r.3.deep_mn2)).collect());
    Ok(())
}

fn cmd_ensemble(args: &Args) -> Result<(), String> {
    let members = args.f64("--members").unwrap_or(64.0) as usize;
    if members < 8 { return Err("ensemble needs --members >= 8".into()); }
    let seed = args.f64("--seed").unwrap_or(42.0) as u64;
    let mode = if let Some(name) = args.get("--scenario") {
        let scenario = Scenario::from_name(&name)
            .ok_or_else(|| format!("unknown scenario '{name}'\n{}", Scenario::NAMES))?;
        EnsembleMode::Scenario { scenario, years: args.f64("--years").unwrap_or(100.0) }
    } else {
        let path = args.get("--path")
            .and_then(|n| TimelinePath::from_name(&n))
            .unwrap_or(TimelinePath::Middle);
        EnsembleMode::Timeline { path, rim: args.f64("--rim").unwrap_or(1.0),
            variability: args.f64("--variability").unwrap_or(0.0) }
    };
    let label = match mode {
        EnsembleMode::Scenario { scenario, years } =>
            format!("scenario {scenario:?}, {years:.0} years"),
        EnsembleMode::Timeline { path, .. } =>
            format!("{} timeline 1950-2099 (September)", path.name()),
    };
    println!("Ensemble: {members} members, seed {seed}, {label}");
    println!("Latin hypercube over {} uncertain parameters (see docs/PHYSICS.md).", Uncertain::N);
    let t0 = std::time::Instant::now();
    let results = run_ensemble(mode, members, seed);
    let det = deterministic(mode);
    println!("Ran {} members + deterministic reference in {:.1} s.\n",
             results.len(), t0.elapsed().as_secs_f64());

    let get = |f: &dyn Fn(&MemberResult) -> f64| -> Vec<f64> {
        results.iter().map(f).collect()
    };
    println!("{:<30}{:>9}{:>9}{:>9}{:>13}", "output (final September)", "p10", "median", "p90", "deterministic");
    let row = |label: &str, vals: Vec<f64>, det_v: f64, fmt: &dyn Fn(f64) -> String| {
        let (p10, p50, p90) = band(&vals);
        println!("{label:<30}{:>9}{:>9}{:>9}{:>13}", fmt(p10), fmt(p50), fmt(p90), fmt(det_v));
    };
    let f0 = |v: f64| format!("{v:.0}");
    row("shelf bottom O2 (umol/kg)", get(&|m| m.diag.shelf_bottom_o2), det.diag.shelf_bottom_o2, &f0);
    row("chemocline (m)", get(&|m| m.diag.chemocline_m), det.diag.chemocline_m, &f0);
    if let Some(change) = det.chemocline_change() {
        row("chemocline change, 2025-2099", get(&|m| m.chemocline_change().unwrap_or(0.0)),
            change, &|v| format!("{v:+.0}"));
    }
    row("fish habitat depth (m)", get(&|m| m.diag.fish_habitat_m), det.diag.fish_habitat_m, &f0);
    row("bottom H2S (umol/kg)", get(&|m| m.diag.bottom_h2s), det.diag.bottom_h2s, &f0);
    row("anoxic volume (%)", get(&|m| 100.0 * m.diag.anoxic_volume_fraction),
        100.0 * det.diag.anoxic_volume_fraction, &f0);
    row("CIL core temp (C)", get(&|m| m.diag.cil_core_temp), det.diag.cil_core_temp,
        &|v| format!("{v:.1}"));
    row("Roman wreck integrity (%)", get(&|m| 100.0 * m.roman_wreck),
        100.0 * det.roman_wreck, &f0);
    let hypoxic = results.iter().filter(|m| m.diag.shelf_bottom_o2 < 60.0).count();
    println!("\nMembers with hypoxic shelf bottom (O2 < 60): {hypoxic}/{} ({:.0}%)",
             results.len(), 100.0 * hypoxic as f64 / results.len() as f64);

    let mut rankings = vec![
        ("shelf bottom O2", sensitivities(&results, |m| m.diag.shelf_bottom_o2)),
        ("chemocline depth", sensitivities(&results, |m| m.diag.chemocline_m)),
    ];
    if det.diag_2025.is_some() {
        rankings.push(("chemocline change 2025-2099",
                       sensitivities(&results, |m| m.chemocline_change().unwrap_or(0.0))));
    }
    for (title, sens) in rankings {
        println!("\nSensitivity of {title} (Spearman rho, sorted):");
        for (name, rho) in sens {
            let bar_len = (rho.abs() * 30.0).round() as usize;
            let bar = "#".repeat(bar_len);
            println!("  {name:<20} {rho:+.2} {bar}");
        }
    }

    if let Some(out) = args.get("--out") {
        let mut csv = String::from("member,");
        csv.push_str(&Uncertain::RANGES.iter().map(|r| r.0).collect::<Vec<_>>().join(","));
        csv.push_str(",shelf_o2_sep,chemocline_m,fish_habitat_m,bottom_h2s,anoxic_pct,cil_temp,roman_wreck_pct,chemocline_change_m\n");
        for (i, m) in results.iter().enumerate() {
            csv.push_str(&format!("{i}"));
            for v in m.uncertain.values() { csv.push_str(&format!(",{v:.5}")); }
            csv.push_str(&format!(",{:.2},{:.2},{:.2},{:.2},{:.2},{:.3},{:.2},{}\n",
                m.diag.shelf_bottom_o2, m.diag.chemocline_m, m.diag.fish_habitat_m,
                m.diag.bottom_h2s, 100.0 * m.diag.anoxic_volume_fraction,
                m.diag.cil_core_temp, 100.0 * m.roman_wreck,
                m.chemocline_change().map_or(String::new(), |v| format!("{v:.2}"))));
        }
        std::fs::write(&out, csv).map_err(|e| e.to_string())?;
        println!("\nWrote {out}");
    }
    if let Some(out) = args.get("--bands") {
        if results[0].series.is_empty() {
            return Err("--bands needs timeline mode (no --scenario)".into());
        }
        let mut csv = String::from(
            "year,shelf_o2_p10,shelf_o2_p50,shelf_o2_p90,chemocline_p10,chemocline_p50,chemocline_p90,bottom_h2s_p10,bottom_h2s_p50,bottom_h2s_p90\n");
        for (k, point) in results[0].series.iter().enumerate() {
            let col = |j: usize| -> Vec<f64> {
                results.iter().map(|m| match j { 1 => m.series[k].1, 2 => m.series[k].2, _ => m.series[k].3 }).collect()
            };
            let (o10, o50, o90) = band(&col(2));
            let (c10, c50, c90) = band(&col(1));
            let (h10, h50, h90) = band(&col(3));
            csv.push_str(&format!("{:.1},{o10:.2},{o50:.2},{o90:.2},{c10:.2},{c50:.2},{c90:.2},{h10:.2},{h50:.2},{h90:.2}\n", point.0));
        }
        std::fs::write(&out, csv).map_err(|e| e.to_string())?;
        println!("Wrote {out}");
    }
    Ok(())
}

fn cmd_history_match(args: &Args) -> Result<(), String> {
    let members = args.f64("--members").unwrap_or(64.0) as usize;
    if members < 16 { return Err("history-match needs --members >= 16".into()); }
    let seed = args.f64("--seed").unwrap_or(42.0) as u64;
    let waves = args.f64("--waves").unwrap_or(1.0) as usize;
    let cutoff = args.f64("--cutoff").unwrap_or(3.0);
    let rim = args.f64("--rim").unwrap_or(1.0);
    println!("History matching: {members} members/wave, seed {seed}, cutoff I < {cutoff}");
    println!("Anchors (Sep 1988/2025 and the casts of 1955-2024, shared history):");
    for a in history::ANCHORS {
        println!("  {:<38} observed {:>7.p$}  sigma {:.p$} (obs {:.p$} + discrepancy {:.p$})",
                 a.name, a.observed, a.sigma(), a.sigma_obs, a.sigma_discrepancy,
                 p = a.decimals());
    }
    let t0 = std::time::Instant::now();
    // Wave 1: prior ensemble on all three paths (same members).
    let mut paths: Vec<(TimelinePath, Vec<MemberResult>)> = TimelinePath::ALL.iter()
        .map(|&path| (path, run_ensemble(
            EnsembleMode::Timeline { path, rim, variability: 0.0 }, members, seed)))
        .collect();
    // Score on the Middle path; history to 2025 is path-independent.
    let mut retained = history::retained_indices(&paths[1].1, cutoff);
    println!("\nWave 1: retained {}/{} members ({:.0}%)",
             retained.len(), members, 100.0 * retained.len() as f64 / members as f64);
    // Which anchors do the rejecting?
    for a in history::ANCHORS {
        let bad = paths[1].1.iter()
            .filter(|m| a.implausibility(m).map(|i| i >= cutoff).unwrap_or(false))
            .count();
        if bad > 0 { println!("  rejected by {:<38} {bad} members", a.name); }
    }
    if waves >= 2 && !retained.is_empty() {
        let samples = history::refocus_samples(&paths[1].1, &retained, members, seed + 1);
        let mut retained2 = Vec::new();
        for (pi, (path, results)) in paths.iter_mut().enumerate() {
            let wave2 = run_samples(EnsembleMode::Timeline { path: *path, rim, variability: 0.0 },
                                    samples.clone());
            if pi == 1 {
                retained2 = history::retained_indices(&wave2, cutoff)
                    .into_iter().map(|i| i + members).collect();
            }
            results.extend(wave2);
        }
        println!("Wave 2 (refocused): retained {}/{} new members",
                 retained2.len(), members);
        retained.extend(retained2);
    }
    println!("Total retained: {} of {} simulated members ({:.1} s)",
             retained.len(), paths[1].1.len(), t0.elapsed().as_secs_f64());
    if retained.is_empty() {
        return Err("no members retained: anchors/cutoff too strict for this model".into());
    }
    if retained.len() < history::FEW_RETAINED {
        println!("Few members are left: the retained bands below are rough. Use more --members or --waves 2.");
    }
    println!("\nWhat the observations teach (prior range -> retained range, median):");
    for (name, plo, phi, rlo, rhi, rmed) in
        history::parameter_constraints(&paths[1].1, &retained) {
        println!("  {name:<20} [{plo:.2}, {phi:.2}] -> [{rlo:.2}, {rhi:.2}]  median {rmed:.2}");
    }
    println!("\nSeptember 2099: all members vs history-matched (retained)");
    for (path, results) in &paths {
        let pick = |idx: Option<&Vec<usize>>, f: &dyn Fn(&MemberResult) -> f64| -> Vec<f64> {
            match idx {
                Some(ix) => ix.iter().map(|&i| f(&results[i])).collect(),
                None => results.iter().map(f).collect(),
            }
        };
        let fmt_band = |vals: Vec<f64>| {
            let (p10, p50, p90) = band(&vals);
            format!("{p50:.0} [{p10:.0}-{p90:.0}]")
        };
        let hyp = |idx: Option<&Vec<usize>>| {
            let v = pick(idx, &|m| m.diag.shelf_bottom_o2);
            100.0 * v.iter().filter(|&&o| o < 60.0).count() as f64 / v.len() as f64
        };
        println!("{}:", path.name());
        println!("  shelf O2   all {:>16}   retained {:>16}   hypoxic {:.0}% -> {:.0}%",
                 fmt_band(pick(None, &|m| m.diag.shelf_bottom_o2)),
                 fmt_band(pick(Some(&retained), &|m| m.diag.shelf_bottom_o2)),
                 hyp(None), hyp(Some(&retained)));
        println!("  chemocline all {:>16}   retained {:>16}",
                 fmt_band(pick(None, &|m| m.diag.chemocline_m)),
                 fmt_band(pick(Some(&retained), &|m| m.diag.chemocline_m)));
        let today = |m: &MemberResult| m.diag_2025.map_or(f64::NAN, |d| d.chemocline_m);
        let change = |m: &MemberResult| m.chemocline_change().unwrap_or(f64::NAN);
        println!("    in 2025  all {:>16}   retained {:>16}",
                 fmt_band(pick(None, &today)), fmt_band(pick(Some(&retained), &today)));
        println!("    change   all {:>16}   retained {:>16}",
                 fmt_band(pick(None, &change)), fmt_band(pick(Some(&retained), &change)));
        println!("  bottom H2S all {:>16}   retained {:>16}",
                 fmt_band(pick(None, &|m| m.diag.bottom_h2s)),
                 fmt_band(pick(Some(&retained), &|m| m.diag.bottom_h2s)));
    }
    if let Some(out) = args.get("--out") {
        let mut csv = String::from("member,path,retained,max_implausibility,");
        csv.push_str(&Uncertain::RANGES.iter().map(|r| r.0).collect::<Vec<_>>().join(","));
        csv.push_str(",shelf_o2_2099,chemocline_2099,bottom_h2s_2099\n");
        for (path, results) in &paths {
            for (i, m) in results.iter().enumerate() {
                csv.push_str(&format!("{i},{},{},{:.3}", path.name(),
                    retained.contains(&i) as u8, history::max_implausibility(m)));
                for v in m.uncertain.values() { csv.push_str(&format!(",{v:.5}")); }
                csv.push_str(&format!(",{:.2},{:.2},{:.2}\n",
                    m.diag.shelf_bottom_o2, m.diag.chemocline_m, m.diag.bottom_h2s));
            }
        }
        std::fs::write(&out, csv).map_err(|e| e.to_string())?;
        println!("\nWrote {out}");
    }
    Ok(())
}

fn cmd_validate() -> Result<(), String> {
    use black_sea::diagnostics::largest_uniform_layer;
    println!("Validation against observed anchors (300-year modern spin-up)...");
    let mut m = Model::new(Params::default());
    m.run_years(300.0);
    let sep = september_shelf_o2(&mut m);
    let d = Diagnostics::of(&m);
    d.print("Modern steady state:");
    println!("  shelf bottom O2 (Sep) {sep:.0} umol/kg");
    let checks = [
        ("chemocline 120-210 m", (120.0..=210.0).contains(&d.chemocline_m)),
        ("suboxic layer 20-40 m", (20.0..=40.0).contains(&d.suboxic_thickness_m)),
        ("O2 at 150 m < 15 umol/kg", d.o2_at_150m < 15.0),
        ("bottom H2S 300-450 umol/kg", (300.0..=450.0).contains(&d.bottom_h2s)),
        ("deep T 8.5-9.5 C", (8.5..=9.5).contains(&d.deep_temp)),
        ("deep S 21.8-22.8", (21.8..=22.8).contains(&d.deep_sal)),
        ("anoxic volume > 80%", d.anoxic_volume_fraction > 0.80),
        ("Sep shelf O2 20-160 umol/kg", (20.0..=160.0).contains(&sep)),
        ("surface pH 7.9-8.5", (7.9..=8.5).contains(&d.surface_ph)),
        ("deep pH 7.3-7.95 (in-situ)", (7.3..=7.95).contains(&d.deep_ph)),
        ("deep DIC 3600-4400 umol/kg", (3600.0..=4400.0).contains(&d.deep_dic)),
        ("deep alkalinity 3900-4700 umol/kg", (3900.0..=4700.0).contains(&d.deep_alk)),
        ("deep Mn2+ 2-14 umol/kg", (2.0..=14.0).contains(&d.deep_mn2)),
        ("MnO2 peak at redoxcline 50-220 m",
         (50.0..=220.0).contains(&d.mno2_peak_depth) && d.mno2_peak > 0.005),
        ("MnO2 peak < 0.15 umol/kg", d.mno2_peak < 0.15),
        ("no uniform layer at 300-1500 m", largest_uniform_layer(&m.basin, 300.0, 1500.0) < 60.0),
    ];
    let mut ok = true;
    for (name, pass) in checks {
        println!("  [{}] {name}", if pass { "PASS" } else { "FAIL" });
        ok &= pass;
    }
    if ok { Ok(()) } else { Err("validation anchors not met".into()) }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let args = Args(argv.clone());
    let result = match argv.first().map(|s| s.as_str()) {
        Some("run") => cmd_run(&args),
        Some("timeline") => cmd_timeline(&args),
        Some("compare") => cmd_compare(&args),
        Some("ensemble") => cmd_ensemble(&args),
        Some("history-match") => cmd_history_match(&args),
        Some("gui") => {
            let port = args.f64("--port").unwrap_or(0.0) as u16;
            let open = !args.0.iter().any(|a| a == "--no-open");
            black_sea::gui::serve(port, open)
        }
        Some("validate") => cmd_validate(),
        Some("paleo") => cmd_paleo(&args),
        Some("observed") => cmd_observed(),
        Some("section") => cmd_section(&args),
        Some("grid2d") => cmd_grid2d(&args),
        Some("ring") => cmd_ring(&args),
        Some("assimilate") => cmd_assimilate(&args),
        Some("enkf") => cmd_enkf(&args),
        Some("wrecks") => cmd_wrecks(&args),
        Some("places") => cmd_places(&args),
        Some("story") => cmd_story(),
        Some("game") => cmd_game(),
        Some("argo") => cmd_argo(&args),
        Some("bosphorus") => cmd_bosphorus(&args),
        Some("foodweb") => cmd_foodweb(&args),
        Some("core") => cmd_core(&args),
        Some("events") => cmd_events(&args),
        Some("hysteresis") => cmd_hysteresis(&args),
        Some("age") => cmd_age(&args),
        Some("methane") => cmd_methane(&args),
        Some("floodtest") => cmd_floodtest(&args),
        Some("plume") => cmd_plume(&args),
        Some("alkalinity") => cmd_alkalinity(&args),
        Some("azov") => cmd_azov(&args),
        Some("o2budget") => cmd_o2budget(&args),
        Some("noctiluca") => cmd_noctiluca(&args),
        Some("sealevel") => cmd_sealevel(&args),
        Some("particles") => cmd_particles(&args),
        Some("coldevent") => cmd_coldevent(&args),
        Some("sensitivity") => cmd_sensitivity(&args),
        Some("fisheries") => cmd_fisheries(&args),
        Some("carbon") => cmd_carbon(&args),
        Some("varna") => cmd_varna(&args),
        Some("paleo-ensemble") => cmd_paleo_ensemble(&args),
        Some("report") => cmd_report(&args),
        Some("scenario") => cmd_scenario(&args),
        Some("emulator") => cmd_emulator(&args),
        _ => {
            println!("{}", usage());
            return ExitCode::SUCCESS;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}


fn cmd_paleo(args: &Args) -> Result<(), String> {
    let catastrophic = args.0.iter().any(|a| a == "--catastrophic");
    let inflow = args.f64("--inflow").unwrap_or(1.0);
    println!("Holocene reconnection, 10,000 BP -> present ({})...",
             if catastrophic { "catastrophic flood" } else { "gradual spillover" });
    let t0 = std::time::Instant::now();
    let (samples, m, onset) = black_sea::paleo::run_paleo(catastrophic, inflow);
    println!("  ({:.1} s)", t0.elapsed().as_secs_f64());
    println!("\n{:>7} {:>7} {:>7} {:>9} {:>8} {:>7} {:>8}",
             "BP", "surf S", "deep S", "chemocl", "bot H2S", "anoxic", "burial");
    for s in samples.iter().filter(|s| ((s.bp + 1.0) as i64) % 1000 == 0 || s.bp < 100.0) {
        println!("{:>7.0} {:>7.1} {:>7.1} {:>8.0}m {:>8.0} {:>6.0}% {:>8.2}",
                 s.bp, s.surface_sal, s.deep_sal, s.chemocline_m,
                 s.bottom_h2s, s.anoxic_pct, s.burial_index);
    }
    match onset {
        Some(bp) => println!("\nAnoxia onset (sustained): ~{bp:.0} BP  [observed ~7,500-7,800 BP]"),
        None => println!("\nAnoxia never establishes under this forcing."),
    }
    let d = Diagnostics::of(&m);
    d.print("Present day (end of paleo run):");
    if let Some(out) = args.get("--out") {
        let mut csv = String::from(
            "bp,surface_sal,deep_sal,chemocline_m,bottom_h2s,anoxic_pct,deep_o2,burial_index,surface_ph,deep_mn2\n");
        for s in &samples {
            csv.push_str(&format!("{:.0},{:.2},{:.2},{:.0},{:.1},{:.1},{:.1},{:.3},{:.2},{:.2}\n",
                s.bp, s.surface_sal, s.deep_sal, s.chemocline_m, s.bottom_h2s,
                s.anoxic_pct, s.deep_o2, s.burial_index, s.surface_ph, s.deep_mn2));
        }
        std::fs::write(&out, csv).map_err(|e| e.to_string())?;
        println!("Wrote {out}");
    }
    Ok(())
}


fn cmd_observed() -> Result<(), String> {
    use black_sea::observed::{rmse, FIELDS, OBSERVED};
    println!("300-year modern spin-up vs composite observed profile");
    println!("(digitised from published Knorr/Yakushev values; docs/OBSERVED.md)\n");
    let mut m = Model::new(Params::default());
    m.run_years(300.0);
    let frac = m.year.rem_euclid(1.0);
    m.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let b = &m.basin;
    let fields: [(&[f64], usize); 8] = [
        (&b.temp, 1), (&b.sal, 2), (&b.o2, 3), (&b.h2s, 4),
        (&b.no3, 5), (&b.nh4, 6), (&b.po4, 7), (&b.mn2, 8),
    ];
    for (v, idx) in fields {
        println!("  RMSE {:<5} {:>8.2}", FIELDS[idx], rmse(&b.grid.z, v, idx));
    }
    println!("\n{:>7} {:>14} {:>14} {:>14} {:>14}", "depth",
             "O2 mod/obs", "H2S mod/obs", "T mod/obs", "S mod/obs");
    for row in OBSERVED.iter().filter(|r| r.0 <= 300.0) {
        let z = row.0;
        println!("{:>6.0}m {:>6.0}/{:<7.0} {:>6.0}/{:<7.0} {:>5.1}/{:<8.1} {:>5.1}/{:<8.1}",
                 z, b.grid.interp(&b.o2, z), row.3,
                 b.grid.interp(&b.h2s, z), row.4,
                 b.grid.interp(&b.temp, z), row.1,
                 b.grid.interp(&b.sal, z), row.2);
    }
    Ok(())
}


fn cmd_section(args: &Args) -> Result<(), String> {
    let mut params = Params::default();
    apply_overrides(args, &mut params);
    use black_sea::section::{Section, HISTORY_FROM};
    let t0 = std::time::Instant::now();
    let (sec, when) = if let Some(year) = args.f64("--year") {
        let year = year.floor();
        if !(HISTORY_FROM..2100.0).contains(&year) {
            return Err(format!("--year must be from {HISTORY_FROM:.0} to 2099"));
        }
        if args.get("--years").is_some() || args.get("--nutrient").is_some() {
            return Err("--year follows the real history; it takes no --years or --nutrient".into());
        }
        let name = args.get("--path").unwrap_or("middle".into());
        let path = TimelinePath::from_name(&name).ok_or("--path must be recovery|middle|fossil")?;
        let mut sec = Section::timeline(path, params.rim);
        sec.run_until(year + 0.70);
        (sec, format!("in September {year:.0}"))
    } else {
        let years = args.f64("--years").unwrap_or(60.0);
        let mut sec = Section::new(params);
        sec.run_years(years);
        let frac = sec.year.rem_euclid(1.0);
        sec.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
        (sec, format!("after {years:.0} years (Sep)"))
    };
    println!("x-z section NW shelf -> Bosphorus {when} ({:.1} s)\n",
             t0.elapsed().as_secs_f64());
    println!("{:<18} {:>7} {:>10} {:>10} {:>10} {:>8} {:>9}",
             "node", "depth", "chemocl", "bot O2", "bot H2S", "surf S", "NO3 peak");
    for (i, (node, d)) in sec.nodes.iter().zip(sec.node_diag()).enumerate() {
        println!("{:<18} {:>6.0}m {:>9.0}m {:>10.0} {:>10.0} {:>8.1} {:>9.1}",
                 node.name, node.depth_m, d.0, d.1, d.2, d.3, sec.nitrate_peak(i));
    }
    if let Some(out) = args.get("--out") {
        let mut csv = String::from("node,depth_m,temp,sal,o2,h2s,no3,nh4,mn2,dic,alk\n");
        for node in &sec.nodes {
            let c = &node.col;
            for i in 0..c.grid.n() {
                csv.push_str(&format!("{},{:.0},{:.2},{:.2},{:.1},{:.1},{:.2},{:.1},{:.2},{:.0},{:.0}\n",
                    node.name, c.grid.z[i], c.temp[i], c.sal[i], c.o2[i],
                    c.h2s[i], c.no3[i], c.nh4[i], c.mn2[i], c.dic[i], c.alk[i]));
            }
        }
        std::fs::write(&out, csv).map_err(|e| e.to_string())?;
        println!("\nWrote {out}");
    }
    Ok(())
}


fn cmd_grid2d(args: &Args) -> Result<(), String> {
    use black_sea::grid2d::{Grid2d, NX, NY};
    let mut params = Params::default();
    apply_overrides(args, &mut params);
    let years = args.f64("--years").unwrap_or(40.0);
    let mut g = Grid2d::new(params);
    let t0 = std::time::Instant::now();
    g.run_years(years);
    let frac = g.year.rem_euclid(1.0);
    g.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    println!("Lat-lon grid {NX}x{NY} after {years:.0} years (Sep, {:.1} s)\n",
             t0.elapsed().as_secs_f64());
    println!("Bottom O2 (umol/kg), rows N->S, '.' = land:");
    let diag = g.cell_diag();
    for y in 0..NY {
        let mut row = String::new();
        for x in 0..NX {
            let d = diag[y * NX + x];
            if d.1.is_nan() { row.push_str("    ."); }
            else { row.push_str(&format!("{:>5.0}", d.1)); }
        }
        println!("{row}");
    }
    println!("\nChemocline depth (m):");
    for y in 0..NY {
        let mut row = String::new();
        for x in 0..NX {
            let d = diag[y * NX + x];
            if d.0.is_nan() { row.push_str("    ."); }
            else { row.push_str(&format!("{:>5.0}", d.0)); }
        }
        println!("{row}");
    }
    println!("\nHypoxic shelf area: {:.0} km2  [observed dead zone: 3,500 km2 (1973), 30,000 km2 (1978), ~40,000 km2 peak (1990)]",
             g.hypoxic_area_km2());
    Ok(())
}


fn cmd_ring(args: &Args) -> Result<(), String> {
    let mut params = Params::default();
    apply_overrides(args, &mut params);
    let years = args.f64("--years").unwrap_or(60.0);
    let mut ring = black_sea::ring::Ring::new(params);
    ring.run_years(years);
    let frac = ring.year.rem_euclid(1.0);
    ring.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    println!("Ring of coastal columns after {years:.0} years (Sep)\n");
    println!("{:<18} {:>10} {:>10}", "node", "bot O2", "bot H2S");
    for (name, o2, h2s) in ring.diag() {
        println!("{name:<18} {o2:>10.0} {h2s:>10.0}");
    }
    Ok(())
}


fn cmd_assimilate(args: &Args) -> Result<(), String> {
    let years = args.f64("--years").unwrap_or(60.0);
    let tau = args.f64("--tau-days").unwrap_or(30.0);
    let r = black_sea::assimilation::run_assimilation(years, tau);
    println!("Data assimilation (nudging, tau={tau:.0} d, {years:.0} yr)\n");
    println!("{:<8} {:>10} {:>12}", "field", "free RMSE", "assim RMSE");
    for ((name, free), (_, assim)) in r.free_rmse.iter().zip(&r.assim_rmse) {
        println!("{name:<8} {free:>10.2} {assim:>12.2}");
    }
    println!("\nMean |O2 nudging increment|: {:.1} umol/kg/yr (model-bias diagnostic)",
             r.mean_o2_increment);
    Ok(())
}


fn cmd_enkf(args: &Args) -> Result<(), String> {
    let members = args.f64("--members").unwrap_or(24.0) as usize;
    let years = args.f64("--years").unwrap_or(20.0);
    let seed = args.f64("--seed").unwrap_or(42.0) as u64;
    let r = black_sea::enkf::run_enkf(members, years, seed);
    println!("Ensemble Kalman filter ({} members, {years:.0} yr, yearly cycles)\n", r.members);
    println!("O2 RMSE:  free {:.1} -> EnKF mean {:.1} umol/kg", r.free_rmse_o2, r.enkf_rmse_o2);
    println!("Sal RMSE: free {:.2} -> EnKF mean {:.2}", r.free_rmse_sal, r.enkf_rmse_sal);
    println!("Ensemble O2 spread: {:.1} -> {:.1} umol/kg (last cycle)",
             r.spread_o2_before, r.spread_o2_after);
    Ok(())
}

fn cmd_wrecks(args: &Args) -> Result<(), String> {
    let mut params = Params::default();
    apply_overrides(args, &mut params);
    let years = args.f64("--years").unwrap_or(60.0);
    let mut m = Model::new(params);
    m.run_years(years);
    println!("Shipwreck preservation after {:.0} yr spin-up", years);
    println!("{:<34} {:>6} {:>6} {:>5} {:>5} {:>6} {:>6}  verdict",
             "wreck", "depth", "age", "O2", "H2S", "wood%", "iron%");
    for w in black_sea::wrecks::evaluate(&m.basin) {
        println!("{:<34} {:>5.0}m {:>5.0}y {:>5.0} {:>5.0} {:>5.0}% {:>5.0}%  {} ({})",
                 w.name, w.depth_m, w.age_years, w.o2, w.h2s,
                 100.0 * w.wood, 100.0 * w.iron, w.verdict, w.era);
    }
    println!("\nWood survival, 1,500-yr wreck vs depth:");
    for (z, f) in black_sea::wrecks::wood_profile(&m.basin, 1500.0) {
        if z <= 400.0 {
            println!("  {:>5.0} m  {:>5.1}%  {}", z, 100.0 * f,
                     "#".repeat((f * 40.0) as usize));
        }
    }
    Ok(())
}

fn cmd_emulator(args: &Args) -> Result<(), String> {
    let n = args.f64("--members").unwrap_or(64.0) as usize;
    let years = args.f64("--years").unwrap_or(60.0);
    let t0 = std::time::Instant::now();
    let emu = black_sea::emulator::train(n, years, 42);
    println!("Emulator trained on {} runs ({:.1} s), quadratic ridge surrogate",
             emu.n_train, t0.elapsed().as_secs_f64());
    for (i, name) in black_sea::emulator::OUTPUTS.iter().enumerate() {
        println!("  {:<14} leave-one-out R2 {:.3}  RMSE {:.3}", name, emu.r2[i], emu.rmse[i]);
    }
    // Check against full model at modern + eutrophication points.
    for (label, x) in [("modern", [1.0, 1.0, 1.0, 0.0, 1.0]),
                       ("eutrophication", [2.3, 1.0, 1.0, 0.0, 1.0]),
                       ("warming3", [1.0, 1.0, 1.0, 3.0, 1.0])] {
        let (pred, inside) = emu.predict(&x);
        println!("  {}: chemocline {:.0} m, shelf O2 {:.0}, coast O2 {:.0}, bottom H2S {:.0}, pH {:.2}{}",
                 label, pred[0], pred[1], pred[2], pred[3], pred[4],
                 if inside { "" } else { " [EXTRAPOLATION]" });
    }
    if let Some(out) = args.get("--out") {
        let mut json = String::from("{\"coef\":[");
        for (i, c) in emu.coef.iter().enumerate() {
            if i > 0 { json.push(','); }
            json.push('[');
            json.push_str(&c.iter().map(|v| format!("{v:.6}"))
                .collect::<Vec<_>>().join(","));
            json.push(']');
        }
        json.push_str("],\"r2\":[");
        json.push_str(&emu.r2.iter().map(|v| format!("{v:.3}"))
            .collect::<Vec<_>>().join(","));
        json.push_str("]}");
        std::fs::write(&out, json).map_err(|e| e.to_string())?;
        println!("Wrote {out}");
    }
    Ok(())
}

fn cmd_places(args: &Args) -> Result<(), String> {
    let mut params = Params::default();
    apply_overrides(args, &mut params);
    for (i, pl) in black_sea::places::PLACES.iter().enumerate() {
        let r = black_sea::places::evaluate(i, &params);
        println!("{:22} {:.1}N {:.1}E depth {:5.0} m  O2@depth {:6.1}  H2S@depth {:6.1}  bottom O2 {:6.1}  chemocline {:.0} m",
            pl.name, pl.lat, pl.lon, pl.depth_m, r.o2_at_depth,
            r.h2s_at_depth, r.bottom_o2, r.chemocline_m);
    }
    Ok(())
}

fn cmd_story() -> Result<(), String> {
    for (i, c) in black_sea::story::CHAPTERS.iter().enumerate() {
        println!("{}. {} ({}) [panel: {}]\n   {}", i + 1, c.title, c.era, c.panel, c.text);
    }
    Ok(())
}

fn cmd_game() -> Result<(), String> {
    let mut g = black_sea::game::Game::new(42);
    while g.year < 2100 {
        let r = g.turn(3.0, 3.0, 2.0, 2.0);
        println!("{} shelf O2 {:.0} coast {:.0} chemocline {:.0} m anchovy {:.2} score {:.0} budget {:.0} | {}",
            r.year, r.shelf_o2, r.coast_o2, r.chemocline_m, r.anchovy, r.score, r.budget, r.event);
    }
    Ok(())
}


fn cmd_bosphorus(args: &Args) -> Result<(), String> {
    let mut p = black_sea::bosphorus::BosphorusParams::default();
    if let Some(v) = args.f64("--sill") { p.sill_depth_m = v.clamp(0.0, 200.0); }
    if let Some(v) = args.f64("--width") { p.width_m = v.clamp(0.0, 10000.0); }
    if let Some(v) = args.f64("--freshwater") { p.freshwater_km3yr = v.clamp(-200.0, 1200.0); }
    if let Some(v) = args.f64("--wind") { p.wind_scale = v.clamp(0.0, 4.0); }
    if let Some(v) = args.f64("--delta-sal") { p.delta_sal = v.clamp(0.0, 40.0); }
    if let Some(v) = args.f64("--years") { p.years = v.clamp(0.1, 50.0); }
    if let Some(v) = args.f64("--seed") { p.seed = v as u64; }
    let r = black_sea::bosphorus::run(&p);
    println!("Bosphorus two-layer exchange: sill {:.0} m, width {:.0} m, freshwater {:.0} km3/yr, wind x{:.2}, {:.0} yr daily, seed {}",
        p.sill_depth_m, p.width_m, p.freshwater_km3yr, p.wind_scale, p.years, p.seed);
    println!("  upper outflow  {:6.0} km3/yr   (published ~600)", r.mean_upper);
    println!("  lower inflow   {:6.0} km3/yr   (published ~310)", r.mean_lower);
    println!("  net outflow    {:6.0} km3/yr   (freshwater surplus {:.0})", r.mean_net, p.freshwater_km3yr);
    println!("  interface      {:6.1} m at sill (published ~25-30)", r.mean_interface_m);
    println!("  salt import    {:6.2} x10^12 kg/yr", r.salt_import);
    println!("  lower blocked  {:6.1} days/yr, longest spell {:.0} days", r.blocked_days_per_year, r.longest_block_days);
    println!("  upper reversed {:6.1} days/yr", r.reversed_days_per_year);
    println!("  effective basin-model bosphorus multiplier: {:.3}", r.effective_multiplier);
    println!("\n{:>6} {:>7} {:>9} {:>9} {:>9} {:>7} {:>7}",
        "day", "dh cm", "Q upper", "Q lower", "iface m", "u up", "u low");
    for d in r.days.iter().step_by(30) {
        println!("{:>6.0} {:>7.1} {:>9.0} {:>9.0} {:>9.1} {:>7.2} {:>7.2}",
            d.day, d.dh_cm, d.q_upper, d.q_lower, d.interface_m, d.u_upper, d.u_lower);
    }
    println!("(stylised maximal-exchange + barotropic blocking; seeded sea level/wind, D50)");
    Ok(())
}

fn cmd_foodweb(args: &Args) -> Result<(), String> {
    let mut p = black_sea::foodweb::FoodwebParams::default();
    if let Some(v) = args.f64("--fishing") { p.fishing = v.clamp(0.0, 3.0); }
    if let Some(v) = args.f64("--invasion") { p.invasion_year = v; }
    if let Some(v) = args.f64("--beroe") { p.beroe_year = v; }
    if let Some(v) = args.f64("--nutrient") { p.nutrient_scale = v.clamp(0.0, 3.0); }
    if let Some(v) = args.f64("--warming") { p.warming = v.clamp(-2.0, 6.0); }
    if let Some(v) = args.f64("--end") { p.end_year = v.clamp(1960.0, 2100.0); }
    let r = black_sea::foodweb::run(&p);
    println!("Food web {:.0}-{:.0}: fishing x{:.2}, Mnemiopsis {}, Beroe {}",
        p.start_year, p.end_year, p.fishing,
        if p.invasion_year > 0.0 { format!("{:.0}", p.invasion_year) } else { "never".into() },
        if p.beroe_year > 0.0 { format!("{:.0}", p.beroe_year) } else { "never".into() });
    println!("  anchovy peak {:.2} -> trough {:.2} (crash ratio {:.2})",
        r.anchovy_peak, r.anchovy_trough, r.crash_ratio);
    println!("  Mnemiopsis peak {:.2} in {:.0}", r.mnemiopsis_peak, r.mnemiopsis_peak_year);
    println!("  recent (last 10 yr): anchovy {:.2}, Mnemiopsis {:.2}, effective index {:.2}",
        r.anchovy_recent, r.mnemiopsis_recent, r.effective_mnemiopsis);
    println!("\n{:>6} {:>6} {:>8} {:>11} {:>6} {:>6}",
        "year", "zoo", "anchovy", "mnemiopsis", "beroe", "catch");
    for y in r.years.iter().step_by(5) {
        println!("{:>6.0} {:>6.2} {:>8.2} {:>11.2} {:>6.2} {:>6.2}",
            y.year, y.zoo, y.anchovy, y.mnemiopsis, y.beroe, y.catch);
    }
    println!("(normalised biomasses, teaching model not a stock assessment, D51)");
    Ok(())
}

fn cmd_core(args: &Args) -> Result<(), String> {
    let mut p = black_sea::sedcore::CoreParams::default();
    if args.0.iter().any(|a| a == "--catastrophic") { p.catastrophic = true; }
    if let Some(v) = args.f64("--sed-rate") { p.sed_rate_cm_kyr = v.clamp(2.0, 80.0); }
    if let Some(v) = args.f64("--bioturbation") { p.bioturbation_cm = v.clamp(0.0, 30.0); }
    if let Some(v) = args.f64("--compaction") { p.compaction_m = v.clamp(0.2, 10.0); }
    let t0 = std::time::Instant::now();
    let r = black_sea::sedcore::run(&p);
    println!("Sediment core ({} reconnection, sed {:.0} cm/kyr, bioturbation {:.0} cm, {:.1} s paleo run)",
        if p.catastrophic { "catastrophic" } else { "gradual" },
        p.sed_rate_cm_kyr, p.bioturbation_cm, t0.elapsed().as_secs_f64());
    println!("  core length {:.0} cm for 10,000 yr", r.length_cm);
    println!("  Unit II (sapropel) onset {:.0} BP at {:.0} cm", r.unit2_onset_bp, r.unit2_onset_cm);
    println!("  Unit I (coccolith) base  {:.0} BP at {:.0} cm", r.unit1_base_bp, r.unit1_base_cm);
    println!("  TOC max {:.1}% vs modern {:.1}%", r.toc_max_pct, r.toc_modern_pct);
    println!("  boundary smear ~{:.0} yr", r.boundary_smear_years);
    println!("\n{:>7} {:>7} {:>8} {:>6} {:>7} {:>7} {:>6} {:>5}",
        "depth", "age BP", "14C BP", "TOC%", "CaCO3%", "pyrite%", "lam", "unit");
    for l in r.layers.iter().step_by(10) {
        println!("{:>6.0}c {:>7.0} {:>8.0} {:>6.1} {:>7.1} {:>7.2} {:>6.2} {:>5.0}",
            l.depth_cm, l.age_bp, l.age_14c_bp, l.toc_pct, l.caco3_pct,
            l.pyrite_pct, l.lamination, l.unit);
    }
    println!("(stylised proxy transfer functions, D52)");
    Ok(())
}

fn cmd_events(args: &Args) -> Result<(), String> {
    let mut p = black_sea::events::EventParams::default();
    if let Some(v) = args.f64("--rate") { p.rate_per_year = v.clamp(0.0, 30.0); }
    if let Some(v) = args.f64("--intensity") { p.intensity = v.clamp(0.0, 3.0); }
    if let Some(v) = args.f64("--years") { p.years = v.clamp(1.0, 40.0); }
    if let Some(v) = args.f64("--seed") { p.seed = v as u64; }
    apply_overrides(args, &mut p.params);
    let t0 = std::time::Instant::now();
    let r = black_sea::events::run(&p);
    println!("Storm/cold-air events: {:.0}/yr x{:.2} intensity, {:.0} yr after {:.0} yr spin-up, seed {} ({:.1} s)",
        p.rate_per_year, p.intensity, p.years, p.spinup_years, p.seed, t0.elapsed().as_secs_f64());
    println!("  realised {:.1} events/yr, mean {:.0} cold degree-days each",
        r.events_per_year, r.mean_degree_days);
    println!("  September mean deltas (events - baseline):");
    println!("    chemocline {:+.1} m, shelf O2 {:+.0}, CIL temp {:+.2} C, O2@100m {:+.0} umol/kg",
        r.d_chemocline_m, r.d_shelf_o2, r.d_cil_temp, r.d_o2_100m);
    println!("  coldest winter surface temp {:.1} C", r.min_surface_temp);
    println!("\n{:>5} {:>22} {:>22}", "year", "baseline chem/shelf/CIL", "events chem/shelf/CIL");
    for (b, e) in r.baseline.iter().zip(r.with_events.iter()) {
        println!("{:>5.0} {:>7.0}m {:>5.0} {:>6.2}C {:>7.0}m {:>5.0} {:>6.2}C",
            b.year, b.chemocline_m, b.shelf_o2, b.cil_temp,
            e.chemocline_m, e.shelf_o2, e.cil_temp);
    }
    println!("(stylised Poisson outbreaks, seeded, D53)");
    Ok(())
}

fn cmd_hysteresis(args: &Args) -> Result<(), String> {
    let mut p = black_sea::hysteresis::HysteresisParams::default();
    if args.0.iter().any(|a| a == "--warming") {
        p.driver = black_sea::hysteresis::Driver::Warming;
        p.low = -1.0; p.high = 4.0;
    }
    if let Some(v) = args.f64("--low") { p.low = v; }
    if let Some(v) = args.f64("--high") { p.high = v; }
    if let Some(v) = args.f64("--steps") { p.steps = (v as usize).clamp(3, 31); }
    if let Some(v) = args.f64("--hold") { p.hold_years = v.clamp(1.0, 30.0); }
    let t0 = std::time::Instant::now();
    let r = black_sea::hysteresis::run(&p);
    println!("Hysteresis ramp {:?} {:.2} -> {:.2} -> {:.2}, {} steps x {:.0} yr holds ({:.1} s)",
        p.driver, p.low, p.high, p.low, p.steps, p.hold_years, t0.elapsed().as_secs_f64());
    println!("  loop width: shelf O2 {:.0} umol/kg, chemocline {:.1} m (mean |up-down|)",
        r.loop_shelf_o2, r.loop_chemocline_m);
    println!("  shelf hypoxia (60) crossing: up at {:.2}, down at {:.2}",
        r.hypoxia_forcing_up, r.hypoxia_forcing_down);
    println!("\n{:>8} {:>20} {:>20}", "forcing", "up chem/shelf/coast", "down chem/shelf/coast");
    for (i, u) in r.up.iter().enumerate() {
        let d = &r.down[r.down.len() - 1 - i];
        println!("{:>8.2} {:>6.0}m {:>5.0} {:>5.0} {:>7.0}m {:>5.0} {:>5.0}",
            u.forcing, u.chemocline_m, u.shelf_o2, u.coast_o2,
            d.chemocline_m, d.shelf_o2, d.coast_o2);
    }
    println!("(quasi-static ramp; loop width depends on hold time, D54)");
    Ok(())
}

fn cmd_age(args: &Args) -> Result<(), String> {
    let mut p = black_sea::agetracer::AgeParams::default();
    if let Some(v) = args.f64("--kz") { p.kz_scale = v.clamp(0.1, 10.0); }
    let r = black_sea::agetracer::run(&p);
    println!("Ventilation age tracers (Kz x{:.2}): CFC-12 apparent age", p.kz_scale);
    println!("  100 m: {:.0} yr, 500 m: {:.0} yr, 1500 m: {:.0} yr", r.age_100m, r.age_500m, r.age_1500m);
    println!("  CFC penetration (>1% modern): {:.0} m", r.cfc_penetration_m);
    for l in r.layers.iter().step_by(8) {
        println!("  {:>6.0} m  CFC {:.3}  SF6 {:.3}  ageCFC {:>5.0} yr  ageSF6 {:>5.0} yr",
            l.depth_m, l.cfc12, l.sf6, l.age_cfc_years, l.age_sf6_years);
    }
    println!("(passive diffusion tracer, stylised Kz, D55)");
    Ok(())
}

fn cmd_methane(args: &Args) -> Result<(), String> {
    let mut p = black_sea::methane::MethaneParams::default();
    if let Some(v) = args.f64("--depth") { p.seep_depth_m = v.clamp(30.0, 2200.0); }
    if let Some(v) = args.f64("--bubble") { p.bubble_mm = v.clamp(0.3, 12.0); }
    if let Some(v) = args.f64("--warming") { p.warming = v.clamp(-2.0, 6.0); }
    let r = black_sea::methane::run(&p);
    println!("Methane seep at {:.0} m, bubble {:.1} mm, warming {:+.1} C", p.seep_depth_m, p.bubble_mm, p.warming);
    println!("  hydrate stability top: {:.0} m (warmed: {:.0} m)", r.hydrate_top_m, r.hydrate_top_warmed_m);
    println!("  fraction to atmosphere: {:.3}, dissolved: {:.3}", r.fraction_to_atmosphere, r.fraction_dissolved);
    println!("  90% dissolved by {:.0} m, rise time {:.1} h", r.dissolution_depth_m, r.rise_time_hours);
    println!("(bubble dissolution model, D56)");
    Ok(())
}

fn cmd_floodtest(args: &Args) -> Result<(), String> {
    let bio = args.f64("--bioturbation").unwrap_or(4.0).clamp(0.0, 30.0);
    let t0 = std::time::Instant::now();
    let r = black_sea::floodtest::run(bio);
    println!("Flood discrimination test (bioturbation {:.0} cm, {:.1} s)", bio, t0.elapsed().as_secs_f64());
    println!("  Unit II onset: gradual {:.0} BP, catastrophic {:.0} BP (delta {:+.0})",
        r.gradual.unit2_onset_bp, r.catastrophic.unit2_onset_bp, r.d_unit2_onset_bp);
    println!("  TOC max: gradual {:.1}%, catastrophic {:.1}%", r.gradual.toc_max_pct, r.catastrophic.toc_max_pct);
    println!("  TOC transition width: gradual {:.0} cm, catastrophic {:.0} cm",
        r.toc_width_gradual_cm, r.toc_width_catastrophic_cm);
    println!("  14C reservoir jump across boundary: gradual {:+.0} yr, catastrophic {:+.0} yr",
        r.c14_jump_gradual, r.c14_jump_catastrophic);
    println!("(two paleo runs through sediment core, D57)");
    Ok(())
}

fn cmd_plume(args: &Args) -> Result<(), String> {
    let mut p = black_sea::plume::PlumeParams::default();
    if let Some(v) = args.f64("--nutrient") { p.nutrient = v.clamp(0.0, 4.0); }
    if let Some(v) = args.f64("--pulse") { p.pulse = v.clamp(0.0, 2.0); }
    if let Some(v) = args.f64("--years") { p.years = v.clamp(1.0, 20.0); }
    let t0 = std::time::Instant::now();
    let r = black_sea::plume::run(&p);
    println!("Danube plume dead zone: nutrient x{:.2}, pulse {:.2}, {:.0} yr ({:.1} s)",
        p.nutrient, p.pulse, p.years, t0.elapsed().as_secs_f64());
    println!("  peak hypoxic area {:.0} km2 in month {:.0}, mean {:.0}, months/yr >10k km2: {:.1}",
        r.peak_km2, r.peak_month, r.mean_km2, r.months_above_10k);
    for m in r.months.iter().step_by(3) {
        println!("  yr {:.1} month {:>2.0}  hypoxic {:>7.0} km2  nutrient {:.2}",
            m.t_years, m.month, m.hypoxic_km2, m.nutrient_now);
    }
    println!("(grid seasonal pulse, D58; observed peak ~40,000 km2 c.1990)");
    Ok(())
}

fn cmd_alkalinity(args: &Args) -> Result<(), String> {
    let mut p = black_sea::alkalinity::AlkParams::default();
    if let Some(v) = args.f64("--dose") { p.dose = v.clamp(0.0, 300.0); }
    if let Some(v) = args.f64("--years") { p.years = v.clamp(5.0, 80.0); }
    if let Some(v) = args.f64("--co2") { p.co2_ppm = v.clamp(280.0, 1200.0); }
    let r = black_sea::alkalinity::run(&p);
    println!("Alkalinity enhancement: dose {:.0} umol/kg/yr, {:.0} yr, CO2 {:.0} ppm", p.dose, p.years, p.co2_ppm);
    println!("  final deltas vs baseline: pH {:+.3}, omega {:+.2}, surface pCO2 {:+.0} uatm",
        r.d_ph, r.d_omega, r.d_pco2);
    println!("  uptake efficiency: {:.2} mol CO2/mol alkalinity", r.efficiency);
    for (b, d) in r.baseline.iter().zip(r.dosed.iter()).step_by(5) {
        println!("  yr {:>4.0}  pH {:.2}->{:.2}  omega {:.2}->{:.2}  chem {:.0}->{:.0} m  shelf {:.0}->{:.0}",
            b.year, b.surface_ph, d.surface_ph, b.omega, d.omega,
            b.chemocline_m, d.chemocline_m, b.shelf_o2, d.shelf_o2);
    }
    println!("(surface dosing in full model, D59)");
    Ok(())
}

fn cmd_azov(args:&Args)->Result<(),String>{
 let mut p=black_sea::azov::AzovParams::default();
 if let Some(v)=args.f64("--don"){p.don_km3=v.clamp(0.0,80.0);}
 if let Some(v)=args.f64("--warming"){p.warming=v.clamp(-2.0,6.0);}
 let r=black_sea::azov::run(&p);
 println!("Azov/Kerch: Don {:.0} km3/yr warming {:+.1}: mean salinity {:.1}, ice frac {:.2}, net Kerch out {:.0} km3/yr, summer T {:.0} C (D60)",
  p.don_km3,p.warming,r.mean_salinity,r.mean_ice_frac,r.net_kerch_km3_yr,r.summer_temp);
 Ok(())}
fn print_terms(t: &black_sea::model::Budget) {
    println!("  air-sea {:+.2}  plume {:+.2}  lateral {:+.2}  mixing {:+.2}  biology {:+.2}  (mol/m2/yr)",
        t.air_sea, t.plume, t.lateral, t.mixing, t.biology);
}
fn cmd_o2budget(_args: &Args) -> Result<(), String> {
    let r = black_sea::o2budget::run(60.0);
    println!("O2 budget, basin column (60 yr spin-up, then 1 yr): {:.2} -> {:.2} mol/m2, change {:+.3}",
        r.inventory_start, r.inventory_end, r.delta);
    print_terms(&r.terms);
    println!("  closure residual {:+.1e} mol/m2; chemocline {:.0} m, shelf O2 {:.0}",
        r.closure_residual, r.chemocline_m, r.shelf_o2);
    Ok(())
}
fn cmd_noctiluca(args:&Args)->Result<(),String>{
 let mut p=black_sea::noctiluca::NoctParams::default();
 if let Some(v)=args.f64("--nutrient"){p.nutrient=v.clamp(0.0,4.0);}
 if let Some(v)=args.f64("--warming"){p.warming=v.clamp(-2.0,6.0);}
 let r=black_sea::noctiluca::run(&p);
 println!("Noctiluca: nutrient x{:.2} warming {:+.1}: mean {:.2}, bloom years {:.0}%, mean Mnemiopsis {:.2} (D62)",
  p.nutrient,p.warming,r.mean_noctiluca,r.bloom_years_frac*100.0,r.mean_mnemiopsis);
 Ok(())}
fn cmd_sealevel(_args:&Args)->Result<(),String>{
 println!("Sea-level/strait feedback (D63):");
 for pt in black_sea::sealevel::run(){
  println!("  dh {:+.0} cm: upper {:.0} lower {:.0} km3/yr blocked {:.1} d/yr mult {:.3}",
   pt.delta_h_cm,pt.upper_km3,pt.lower_km3,pt.blocked_days,pt.multiplier);}
 Ok(())}
fn cmd_particles(args:&Args)->Result<(),String>{
 let mut p=black_sea::particles::ParticleParams::default();
 if let Some(v)=args.f64("--source"){p.source=v as i32;}
 if let Some(v)=args.f64("--years"){p.years=v.clamp(0.5,10.0);}
 let r=black_sea::particles::run(&p);
 println!("Particles source {} {:.0}yr: beached {:.0}%, mean {:.1}E {:.1}N, BG coast {:.0}%, Bosphorus exit {:.0}% (D64)",
  p.source,p.years,r.beached_frac*100.0,r.mean_lon,r.mean_lat,r.frac_bulgarian_coast*100.0,r.frac_bosphorus_exit*100.0);
 Ok(())}
fn cmd_coldevent(args:&Args)->Result<(),String>{
 let mut p=black_sea::coldevent::ColdParams::default();
 if let Some(v)=args.f64("--severity"){p.severity=v.clamp(0.0,3.0);}
 if let Some(v)=args.f64("--freshwater"){p.freshwater=v.clamp(0.3,3.0);}
 let r=black_sea::coldevent::run(&p);
 println!("Cold event severity x{:.1} freshwater x{:.1}: chemocline {:.0}->{:.0} m, min CIL {:.2} C, score {:.0}/500 (D65)",
  p.severity,p.freshwater,r.baseline_chemocline,r.final_chemocline,r.min_cil_temp,r.score);
 for y in &r.years{println!("  yr {:.0} chem {:.0}m shelf {:.0} CIL {:.2}",y.year,y.chemocline_m,y.shelf_o2,y.cil_temp);}
 Ok(())}

fn cmd_sensitivity(_args:&Args)->Result<(),String>{
 println!("Sensitivity tornado (60yr, Sep, D67):");
 for r in black_sea::sensitivity::run(){
  println!("  {:<16} dChem {:+.1} m  dShelfO2 {:+.0}  dH2S {:+.0}",r.name,r.d_chemocline,r.d_shelf_o2,r.d_h2s);}
 Ok(())}
fn cmd_fisheries(args:&Args)->Result<(),String>{
 let mut p=black_sea::fisheries::FishParams::default();
 if let Some(v)=args.f64("--quota"){p.quota=v.clamp(0.0,1.5);}
 if let Some(v)=args.f64("--control"){p.mnemiopsis_control=v.clamp(0.0,1.0);}
 let r=black_sea::fisheries::run(&p);
 println!("Fisheries quota {:.2} control {:.1}: catch {:.1}, final anchovy {:.2}, min {:.2}, score {:.0}/600 (D68)",
  p.quota,p.mnemiopsis_control,r.total_catch,r.final_anchovy,r.min_anchovy,r.score);
 Ok(())}
fn cmd_carbon(_args: &Args) -> Result<(), String> {
    let r = black_sea::carbonbudget::run();
    println!("DIC budget, basin column (60 yr spin-up, then 1 yr): {:.1} -> {:.1} mol/m2, change {:+.3}",
        r.dic_start, r.dic_end, r.delta);
    print_terms(&r.terms);
    println!("  carbon export {:.2} mol/m2/yr; Sep pH {:.2}, pCO2 {:.0} uatm, omega {:.2}",
        r.export, r.surface_ph, r.surface_pco2, r.omega);
    Ok(())
}
fn cmd_varna(args:&Args)->Result<(),String>{
 let mut p=black_sea::varna::VarnaParams::default();
 if let Some(v)=args.f64("--wastewater"){p.wastewater=v.clamp(0.0,4.0);}
 if let Some(v)=args.f64("--canal"){p.canal=v.clamp(0.0,4.0);}
 let r=black_sea::varna::run(&p);
 println!("Varna Lake wastewater x{:.1} canal x{:.1}: min bottom O2 {:.0}, mean DIN {:.0}, anoxic months {:.0}% (D70)",
  p.wastewater,p.canal,r.min_bottom_o2,r.mean_din,r.anoxic_months_frac*100.0);
 Ok(())}

fn cmd_argo(args: &Args) -> Result<(), String> {
    let mut cfg = black_sea::argo::ArgoConfig::default();
    if let Some(v) = args.f64("--lon") { cfg.lon = v; }
    if let Some(v) = args.f64("--lat") { cfg.lat = v; }
    if let Some(v) = args.f64("--years") { cfg.years = v.clamp(0.1, 10.0); }
    if let Some(v) = args.f64("--seed") { cfg.seed = v as u64; }
    if let Some(v) = args.f64("--park") { cfg.park_depth_m = v; }
    if let Some(v) = args.f64("--profile-depth") { cfg.profile_depth_m = v; }
    if let Some(v) = args.f64("--o2-drift") { cfg.o2_drift_per_year = v; }
    if args.0.iter().any(|a| a == "--no-noise") { cfg.sensor_noise = false; }
    apply_overrides(args, &mut cfg.params);
    println!("Virtual BGC-Argo float: deploy {:.1}E {:.1}N, park {:.0} m, profile to {:.0} m, {:.0}-day cycles, {:.1} yr",
        cfg.lon, cfg.lat, cfg.park_depth_m, cfg.profile_depth_m,
        cfg.cycle_days, cfg.years);
    let t0 = std::time::Instant::now();
    let mission = black_sea::argo::run_mission(&cfg);
    println!("  ({} cycles, {:.0} km drifted, {:.1} s)",
        mission.cycles.len(), mission.distance_km, t0.elapsed().as_secs_f64());
    println!("\n{:>6} {:>15} {:>7} {:>9} {:>9} {:>8} {:>8}",
        "day", "lon/lat", "bottom", "chem est", "chem true", "O2@100", "NO3 max");
    for c in mission.cycles.iter().step_by(6) {
        println!("{:>6.0} {:>6.2}E/{:>5.2}N {:>6.0}m {:>8.0}m {:>8.0}m {:>8.0} {:>8.1}",
            c.day, c.lon, c.lat, c.bottom_depth_m, c.chemocline_est_m,
            c.chemocline_true_m, c.o2_100m, c.nitrate_max);
    }
    println!("\nReported profile vs composite observed (basin cycles):");
    println!("  RMSE O2 {:.1} umol/kg, T {:.2} C, S {:.2}",
        mission.rmse_o2_vs_observed, mission.rmse_temp_vs_observed,
        mission.rmse_sal_vs_observed);
    println!("(prescribed gyre drift + 3-column sampling; sensor noise/drift are stated assumptions)");
    Ok(())
}

fn cmd_paleo_ensemble(args: &Args) -> Result<(), String> {
    let catastrophic = args.0.iter().any(|a| a == "--catastrophic");
    let members = args.f64("--members").unwrap_or(16.0) as usize;
    let seed = args.f64("--seed").unwrap_or(42.0) as u64;
    println!("Paleo ensemble: {} members, seed {}, {} (unconstrained; history matching NOT applied)",
        members, seed, if catastrophic { "catastrophic" } else { "gradual" });
    let t0 = std::time::Instant::now();
    let results = black_sea::paleo::run_paleo_ensemble(catastrophic, members, seed);
    println!("  ({:.1} s)", t0.elapsed().as_secs_f64());
    use black_sea::paleo::{paleo_band, paleo_sensitivities};
    let fmt = |label: &str, b: (f64, f64, f64), unit: &str| {
        println!("  {:<28} p10 {:>8.1}  median {:>8.1}  p90 {:>8.1} {}",
            label, b.0, b.1, b.2, unit);
    };
    let onset_n = results.iter().filter(|m| m.onset_bp.is_some()).count();
    println!("  anoxia established in {}/{} members", onset_n, results.len());
    fmt("anoxia onset", paleo_band(&results, |m| m.onset_bp), "BP [obs ~7,500-7,800]");
    fmt("present chemocline", paleo_band(&results, |m| Some(m.present_chemocline_m)), "m");
    fmt("present bottom H2S", paleo_band(&results, |m| Some(m.present_bottom_h2s)), "umol/kg");
    fmt("burial maximum", paleo_band(&results, |m| Some(m.burial_max)), "index");
    fmt("burial max timing", paleo_band(&results, |m| Some(m.burial_max_bp)), "BP");
    for (label, f) in [("onset", 0), ("burial max", 1)] {
        let sens = if f == 0 {
            paleo_sensitivities(&results, |m| m.onset_bp)
        } else {
            paleo_sensitivities(&results, |m| Some(m.burial_max))
        };
        print!("  sensitivity ({label}):");
        for (name, rho) in sens.iter().take(4) {
            print!(" {name} {rho:+.2}");
        }
        println!();
    }
    println!("(judgement parameter ranges; bands are parameter uncertainty only)");
    Ok(())
}


fn scenario_from_args(args: &Args) -> Result<black_sea::scenario::ScenarioState, String> {
    let mut s = match args.get("--scenario-file") {
        Some(path) => {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {path}: {e}"))?;
            black_sea::scenario::ScenarioState::from_json(&text)?
        }
        None => black_sea::scenario::ScenarioState::default(),
    };
    if let Some(v) = args.get("--name") { s.name = v; }
    if let Some(v) = args.f64("--nutrient") { s.nutrient = v; }
    if let Some(v) = args.f64("--mixing") { s.mixing = v; }
    if let Some(v) = args.f64("--bosphorus") { s.bosphorus = v; }
    if let Some(v) = args.f64("--warming") { s.warming = v; }
    if let Some(v) = args.f64("--rim") { s.rim = v; }
    if let Some(v) = args.f64("--co2") { s.co2_ppm = v; }
    if let Some(v) = args.f64("--mnemiopsis") { s.mnemiopsis = v; }
    if let Some(v) = args.f64("--variability") { s.variability = v; }
    if let Some(v) = args.f64("--seed") { s.seed = v as u64; }
    if let Some(v) = args.f64("--years") { s.years = v; }
    Ok(s.clamped())
}

fn cmd_scenario(args: &Args) -> Result<(), String> {
    let s = scenario_from_args(args)?;
    match args.get("--out") {
        Some(out) => {
            std::fs::write(&out, s.to_json()).map_err(|e| e.to_string())?;
            println!("Wrote {out}");
            println!("Shareable query: {}", s.to_query());
        }
        None => print!("{}", s.to_json()),
    }
    Ok(())
}

fn cmd_report(args: &Args) -> Result<(), String> {
    let s = scenario_from_args(args)?;
    let format = args.get("--format").unwrap_or_else(|| "html".to_string());
    println!("Report: {} ({:.0} yr spin-up)...", s.name, s.years);
    let data = black_sea::report::run_report(&s);
    let text = if format == "md" || format == "markdown" {
        black_sea::report::report_markdown(&data)
    } else {
        black_sea::report::report_html(&data)
    };
    let out = args.get("--out").unwrap_or_else(|| {
        if format == "md" { "black-sea-report.md".to_string() }
        else { "black-sea-report.html".to_string() }
    });
    std::fs::write(&out, &text).map_err(|e| e.to_string())?;
    println!("Wrote {out} ({} bytes)", text.len());
    println!("  chemocline {:.0} m, shelf Sep O2 {:.0}, coast O2 {:.0}, bottom H2S {:.0} umol/kg",
        data.diag.chemocline_m, data.diag.shelf_bottom_o2,
        data.diag.coast_bottom_o2, data.diag.bottom_h2s);
    println!("  shareable query: {}", s.to_query());
    Ok(())
}
