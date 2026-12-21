//! Local GUI: a single-executable web interface on the Rust core.
//!
//! `black-sea-gui.exe` (or `black-sea gui`) starts a tiny HTTP server
//! on 127.0.0.1 with the interface embedded in the binary and opens
//! it in the default browser. No installation, no network beyond
//! localhost, no external crates — the same offline guarantee as the
//! CLI. All computation happens in this process, in Rust; the page
//! is only sliders, canvases and tables.
//!
//! Why not a native Win32 window? This way the exact same GUI is
//! testable and identical on Windows/Linux/macOS, and the deliverable
//! stays one self-contained .exe. The server binds localhost only.

use crate::config::{Params, TimelinePath};
use crate::diagnostics::{wreck_integrity, Diagnostics};
use crate::ensemble::{band, run_ensemble, sensitivities, EnsembleMode, MemberResult};
use crate::history;
use crate::model::Model;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

const PAGE: &str = include_str!("gui.html");

pub fn serve(port: u16, open_browser: bool) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("cannot bind 127.0.0.1:{port}: {e}"))?;
    let actual = listener.local_addr().map_err(|e| e.to_string())?.port();
    let url = format!("http://127.0.0.1:{actual}/");
    println!("Black Sea Anoxic Simulator GUI: {url}");
    println!("(localhost only; close this window / Ctrl-C to stop)");
    if open_browser {
        open_url(&url);
    }
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                std::thread::spawn(move || {
                    let _ = handle(s);
                });
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    // Read headers, then body per Content-Length.
    let mut header_end = None;
    while header_end.is_none() {
        let n = stream.read(&mut chunk)?;
        if n == 0 { return Ok(()); }
        buf.extend_from_slice(&chunk[..n]);
        header_end = find(&buf, b"\r\n\r\n").map(|i| i + 4);
        if buf.len() > 1_000_000 { return Ok(()); }
    }
    let header_end = header_end.unwrap();
    let headers = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let content_length: usize = headers.lines()
        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")
            .and_then(|v| v.trim().parse().ok()))
        .unwrap_or(0);
    while buf.len() < header_end + content_length {
        let n = stream.read(&mut chunk)?;
        if n == 0 { break; }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = String::from_utf8_lossy(&buf[header_end..]).to_string();
    let first = headers.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));

    let (status, content_type, payload) = match (method, path) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", PAGE.to_string()),
        ("GET", "/api/health") => ("200 OK", "application/json",
                                   "{\"ok\":true}".to_string()),
        ("POST", "/api/run") => json(api_run(&body)),
        ("POST", "/api/compare") => json(api_compare(&body)),
        ("POST", "/api/ensemble") => json(api_ensemble(&body)),
        ("POST", "/api/history") => json(api_history(&body)),
        ("POST", "/api/paleo") => json(api_paleo(&body)),
        ("POST", "/api/section") => json(api_section(&body)),
        ("POST", "/api/grid2d") => json(api_grid2d(&body)),
        ("POST", "/api/ring") => json(api_ring(&body)),
        ("POST", "/api/assimilate") => json(api_assimilate(&body)),
        ("POST", "/api/enkf") => json(api_enkf(&body)),
        ("POST", "/api/wrecks") => json(api_wrecks(&body)),
        _ => ("404 Not Found", "text/plain", "not found".to_string()),
    };
    write!(stream,
           "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n\
            Content-Length: {}\r\nConnection: close\r\n\r\n{payload}",
           payload.len())?;
    stream.flush()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn json(result: Result<String, String>) -> (&'static str, &'static str, String) {
    match result {
        Ok(s) => ("200 OK", "application/json", s),
        Err(e) => ("400 Bad Request", "application/json",
                   format!("{{\"error\":{:?}}}", e)),
    }
}

// --- tiny JSON helpers (our own client is the only caller) ---

fn num(body: &str, key: &str, default: f64) -> f64 {
    let pat = format!("\"{key}\"");
    let Some(i) = body.find(&pat) else { return default };
    let rest = &body[i + pat.len()..];
    let Some(colon) = rest.find(':') else { return default };
    let rest = rest[colon + 1..].trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || "-+.eE".contains(c)))
        .unwrap_or(rest.len());
    rest[..end].parse().unwrap_or(default)
}

fn text(body: &str, key: &str, default: &str) -> String {
    let pat = format!("\"{key}\"");
    let Some(i) = body.find(&pat) else { return default.to_string() };
    let rest = &body[i + pat.len()..];
    let Some(q1) = rest.find('"') else { return default.to_string() };
    let rest = &rest[q1 + 1..];
    let Some(q2) = rest.find('"') else { return default.to_string() };
    rest[..q2].to_string()
}

fn arr(values: &[f64], prec: usize) -> String {
    let parts: Vec<String> = values.iter().map(|v| format!("{v:.prec$}")).collect();
    format!("[{}]", parts.join(","))
}

fn diag_json(d: &Diagnostics) -> String {
    format!(
        "{{\"year\":{:.1},\"chemocline\":{:.1},\"suboxic\":{:.1},\"fish\":{:.1},\
         \"anoxic_pct\":{:.1},\"bottom_h2s\":{:.1},\"o2_100\":{:.1},\"o2_150\":{:.2},\
         \"h2s_200\":{:.1},\"cil_temp\":{:.2},\"cil_depth\":{:.0},\
         \"shelf_o2\":{:.1},\"surface_temp\":{:.1},\"deep_temp\":{:.2},\"deep_sal\":{:.2},\"surface_ph\":{:.2},\"deep_ph\":{:.2},\"surface_pco2\":{:.0},\"omega_arag\":{:.2},\"deep_dic\":{:.0},\"deep_alk\":{:.0},\"deep_mn2\":{:.1},\"mno2_peak\":{:.3},\"mno2_depth\":{:.0},\"deep_fe2\":{:.2},\"coast_o2\":{:.1},\"anchovy\":{:.2}}}",
        d.calendar_year, d.chemocline_m, d.suboxic_thickness_m, d.fish_habitat_m,
        100.0 * d.anoxic_volume_fraction, d.bottom_h2s, d.o2_at_100m, d.o2_at_150m,
        d.h2s_at_200m, d.cil_core_temp, d.cil_core_depth_m, d.shelf_bottom_o2,
        d.surface_temp, d.deep_temp, d.deep_sal, d.surface_ph, d.deep_ph,
        d.surface_pco2, d.omega_arag_surface, d.deep_dic, d.deep_alk,
        d.deep_mn2, d.mno2_peak, d.mno2_peak_depth, d.deep_fe2,
        d.coast_bottom_o2, d.anchovy_index)
}

fn api_run(body: &str) -> Result<String, String> {
    let params = Params {
        nutrient: num(body, "nutrient", 1.0).clamp(0.0, 4.0),
        mixing: num(body, "mixing", 1.0).clamp(0.1, 3.0),
        bosphorus: num(body, "bosphorus", 1.0).clamp(0.0, 4.0),
        warming: num(body, "warming", 0.0).clamp(-2.0, 6.0),
        rim: num(body, "rim", 1.0).clamp(0.0, 4.0),
        ..Params::default()
    };
    let years = num(body, "years", 60.0).clamp(1.0, 400.0);
    let mut m = Model::new(params);
    m.run_years(years);
    let frac = m.year.rem_euclid(1.0);
    let delta = if frac < 0.70 { 0.70 - frac } else { 1.70 - frac };
    m.run_years(delta); // September diagnostics
    let d = Diagnostics::of(&m);
    let b = &m.basin;
    Ok(format!(
        "{{\"diag\":{},\"roman_wreck\":{:.1},\"greek_wreck\":{:.1},\
         \"profile\":{{\"z\":{},\"temp\":{},\"sal\":{},\"o2\":{},\"h2s\":{},\"no3\":{},\"nh4\":{}}},\
         \"shelf\":{{\"z\":{},\"o2\":{},\"temp\":{}}},\"observed\":{{\"z\":{},\"o2\":{},\"h2s\":{}}}}}",
        diag_json(&d),
        100.0 * wreck_integrity(&m, 210.0, 1925.0, false),
        100.0 * wreck_integrity(&m, 2000.0, 2425.0, false),
        arr(&b.grid.z, 1), arr(&b.temp, 2), arr(&b.sal, 2),
        arr(&b.o2, 1), arr(&b.h2s, 1), arr(&b.no3, 2), arr(&b.nh4, 1),
        arr(&m.shelf.grid.z, 0), arr(&m.shelf.o2, 1), arr(&m.shelf.temp, 2),
        arr(&crate::observed::OBSERVED.iter().map(|r| r.0).collect::<Vec<_>>(), 0),
        arr(&crate::observed::OBSERVED.iter().map(|r| r.3).collect::<Vec<_>>(), 0),
        arr(&crate::observed::OBSERVED.iter().map(|r| r.4).collect::<Vec<_>>(), 0)))
}

fn timeline_series(path: TimelinePath, rim: f64) -> (Vec<(f64, f64, f64, f64)>, Model) {
    let mut m = Model::timeline(path, rim);
    let mut rows = Vec::new();
    for yr in 1950..=2099 {
        m.run_until(yr as f64 + 0.70);
        let d = Diagnostics::of(&m);
        rows.push((yr as f64, d.chemocline_m, d.shelf_bottom_o2, d.bottom_h2s));
    }
    (rows, m)
}

fn api_compare(body: &str) -> Result<String, String> {
    let rim = num(body, "rim", 1.0).clamp(0.0, 4.0);
    let mut out = String::from("{\"paths\":[");
    for (i, path) in TimelinePath::ALL.iter().enumerate() {
        let (rows, m) = timeline_series(*path, rim);
        let d = Diagnostics::of(&m);
        if i > 0 { out.push(','); }
        out.push_str(&format!(
            "{{\"name\":{:?},\"diag\":{},\"roman_wreck\":{:.1},\
             \"years\":{},\"chemocline\":{},\"shelf_o2\":{},\"bottom_h2s\":{}}}",
            path.name(), diag_json(&d),
            100.0 * wreck_integrity(&m, 210.0, 1925.0, false),
            arr(&rows.iter().map(|r| r.0).collect::<Vec<_>>(), 0),
            arr(&rows.iter().map(|r| r.1).collect::<Vec<_>>(), 1),
            arr(&rows.iter().map(|r| r.2).collect::<Vec<_>>(), 1),
            arr(&rows.iter().map(|r| r.3).collect::<Vec<_>>(), 1)));
    }
    out.push_str("]}");
    Ok(out)
}

fn bands_json(results: &[MemberResult]) -> String {
    // Yearly p10/p50/p90 for shelf O2 and chemocline.
    let mut years = Vec::new();
    let (mut o10, mut o50, mut o90) = (Vec::new(), Vec::new(), Vec::new());
    let (mut c10, mut c50, mut c90) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..results[0].series.len() {
        years.push(results[0].series[k].0.floor());
        let (a, b, c) = band(&results.iter().map(|m| m.series[k].2).collect::<Vec<_>>());
        o10.push(a); o50.push(b); o90.push(c);
        let (a, b, c) = band(&results.iter().map(|m| m.series[k].1).collect::<Vec<_>>());
        c10.push(a); c50.push(b); c90.push(c);
    }
    format!("{{\"years\":{},\"shelf_o2\":{{\"p10\":{},\"p50\":{},\"p90\":{}}},\
             \"chemocline\":{{\"p10\":{},\"p50\":{},\"p90\":{}}}}}",
            arr(&years, 0), arr(&o10, 1), arr(&o50, 1), arr(&o90, 1),
            arr(&c10, 1), arr(&c50, 1), arr(&c90, 1))
}

fn table_json(results: &[MemberResult], retained: Option<&[usize]>) -> String {
    let pick = |f: &dyn Fn(&MemberResult) -> f64| -> Vec<f64> {
        match retained {
            Some(ix) => ix.iter().map(|&i| f(&results[i])).collect(),
            None => results.iter().map(f).collect(),
        }
    };
    let row = |label: &str, vals: Vec<f64>| {
        let (p10, p50, p90) = band(&vals);
        format!("{{\"label\":{:?},\"p10\":{p10:.1},\"p50\":{p50:.1},\"p90\":{p90:.1}}}", label)
    };
    let rows = [
        row("Shelf bottom O2 Sep 2099 (umol/kg)", pick(&|m| m.diag.shelf_bottom_o2)),
        row("Chemocline 2099 (m)", pick(&|m| m.diag.chemocline_m)),
        row("Fish habitat depth (m)", pick(&|m| m.diag.fish_habitat_m)),
        row("Bottom H2S (umol/kg)", pick(&|m| m.diag.bottom_h2s)),
        row("Anoxic volume (%)", pick(&|m| 100.0 * m.diag.anoxic_volume_fraction)),
        row("Roman wreck integrity (%)", pick(&|m| 100.0 * m.roman_wreck)),
    ];
    let shelf = pick(&|m| m.diag.shelf_bottom_o2);
    let hypoxic = 100.0 * shelf.iter().filter(|&&o| o < 60.0).count() as f64
        / shelf.len() as f64;
    format!("{{\"rows\":[{}],\"hypoxic_pct\":{hypoxic:.0}}}", rows.join(","))
}

fn api_ensemble(body: &str) -> Result<String, String> {
    let path = TimelinePath::from_name(&text(body, "path", "middle"))
        .ok_or("unknown path")?;
    let members = (num(body, "members", 24.0) as usize).clamp(8, 64);
    let seed = num(body, "seed", 42.0) as u64;
    let rim = num(body, "rim", 1.0).clamp(0.0, 4.0);
    let results = run_ensemble(EnsembleMode::Timeline { path, rim, variability: 0.0 }, members, seed);
    let sens = |f: &dyn Fn(&MemberResult) -> f64| -> String {
        let items: Vec<String> = sensitivities(&results, f).iter()
            .map(|(name, rho)| format!("{{\"name\":{:?},\"rho\":{rho:.2}}}", name))
            .collect();
        format!("[{}]", items.join(","))
    };
    Ok(format!(
        "{{\"path\":{:?},\"members\":{members},\"bands\":{},\"table\":{},\
         \"sens_shelf\":{},\"sens_chemocline\":{}}}",
        path.name(), bands_json(&results), table_json(&results, None),
        sens(&|m| m.diag.shelf_bottom_o2), sens(&|m| m.diag.chemocline_m)))
}

fn api_history(body: &str) -> Result<String, String> {
    let members = (num(body, "members", 48.0) as usize).clamp(16, 64);
    let seed = num(body, "seed", 42.0) as u64;
    let cutoff = num(body, "cutoff", 3.0).clamp(1.5, 5.0);
    let rim = num(body, "rim", 1.0).clamp(0.0, 4.0);
    let paths: Vec<(TimelinePath, Vec<MemberResult>)> = TimelinePath::ALL.iter()
        .map(|&path| (path, run_ensemble(
            EnsembleMode::Timeline { path, rim, variability: 0.0 }, members, seed)))
        .collect();
    let retained = history::retained_indices(&paths[1].1, cutoff);
    if retained.is_empty() {
        return Err("no members retained at this cutoff".into());
    }
    let anchors: Vec<String> = history::ANCHORS.iter().map(|a| {
        let bad = paths[1].1.iter()
            .filter(|m| a.implausibility(m).map(|i| i >= cutoff).unwrap_or(false))
            .count();
        format!("{{\"name\":{:?},\"observed\":{:.1},\"sigma\":{:.1},\"rejected\":{bad}}}",
                a.name, a.observed, a.sigma())
    }).collect();
    let constraints: Vec<String> =
        history::parameter_constraints(&paths[1].1, &retained).iter()
            .map(|(name, plo, phi, rlo, rhi, rmed)| format!(
                "{{\"name\":{:?},\"prior\":[{plo:.2},{phi:.2}],\
                 \"retained\":[{rlo:.2},{rhi:.2}],\"median\":{rmed:.2}}}", name))
            .collect();
    let path_json: Vec<String> = paths.iter().map(|(path, results)| format!(
        "{{\"name\":{:?},\"all\":{},\"retained\":{}}}",
        path.name(), table_json(results, None),
        table_json(results, Some(&retained)))).collect();
    Ok(format!(
        "{{\"members\":{members},\"retained\":{},\"cutoff\":{cutoff},\
         \"anchors\":[{}],\"constraints\":[{}],\"paths\":[{}]}}",
        retained.len(), anchors.join(","), constraints.join(","),
        path_json.join(",")))
}


fn api_paleo(body: &str) -> Result<String, String> {
    let catastrophic = num(body, "catastrophic", 0.0) > 0.5;
    let inflow = num(body, "inflow", 1.0).clamp(0.2, 3.0);
    let (samples, m, onset) = crate::paleo::run_paleo(catastrophic, inflow);
    let col = |f: fn(&crate::paleo::PaleoSample) -> f64| {
        arr(&samples.iter().map(f).collect::<Vec<_>>(), 2)
    };
    Ok(format!(
        "{{\"onset_bp\":{},\"diag\":{},\"bp\":{},\"surface_sal\":{},\
         \"deep_sal\":{},\"chemocline\":{},\"bottom_h2s\":{},\
         \"anoxic_pct\":{},\"burial\":{},\"surface_ph\":{}}}",
        onset.map(|v| format!("{v:.0}")).unwrap_or_else(|| "null".into()),
        diag_json(&Diagnostics::of(&m)),
        col(|s| s.bp), col(|s| s.surface_sal), col(|s| s.deep_sal),
        col(|s| s.chemocline_m), col(|s| s.bottom_h2s),
        col(|s| s.anoxic_pct), col(|s| s.burial_index),
        col(|s| s.surface_ph)))
}


fn api_section(body: &str) -> Result<String, String> {
    let params = Params {
        nutrient: num(body, "nutrient", 1.0).clamp(0.0, 4.0),
        rim: num(body, "rim", 1.0).clamp(0.0, 4.0),
        warming: num(body, "warming", 0.0).clamp(-2.0, 6.0),
        ..Params::default()
    };
    let years = num(body, "years", 60.0).clamp(1.0, 300.0);
    let mut sec = crate::section::Section::new(params);
    sec.run_years(years);
    let frac = sec.year.rem_euclid(1.0);
    sec.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let diag = sec.node_diag();
    let nodes: Vec<String> = sec.nodes.iter().zip(&diag).map(|(node, d)| {
        format!("{{\"name\":{:?},\"depth\":{:.0},\"width\":{:.0},\
                 \"chemocline\":{:.0},\"bottom_o2\":{:.0},\"bottom_h2s\":{:.0},\
                 \"z\":{},\"o2\":{},\"h2s\":{}}}",
                node.name, node.depth_m, node.width_km, d.0, d.1, d.2,
                arr(&node.col.grid.z, 0), arr(&node.col.o2, 0),
                arr(&node.col.h2s, 0))
    }).collect();
    Ok(format!("{{\"nodes\":[{}]}}", nodes.join(",")))
}


fn api_grid2d(body: &str) -> Result<String, String> {
    use crate::grid2d::{Grid2d, DEPTHS, NX, NY};
    let params = Params {
        nutrient: num(body, "nutrient", 1.0).clamp(0.0, 4.0),
        rim: num(body, "rim", 1.0).clamp(0.0, 4.0),
        ..Params::default()
    };
    let years = num(body, "years", 40.0).clamp(1.0, 200.0);
    let mut g = Grid2d::new(params);
    g.run_years(years);
    let frac = g.year.rem_euclid(1.0);
    g.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let diag = g.cell_diag();
    let cells: Vec<String> = diag.iter().enumerate().map(|(k, d)| {
        let (x, y) = (k % NX, k / NX);
        format!("{{\"depth\":{:.0},\"chemocline\":{:.0},\"o2\":{:.0},\"h2s\":{:.0}}}",
                DEPTHS[y][x],
                if d.0.is_nan() { -1.0 } else { d.0 },
                if d.1.is_nan() { -1.0 } else { d.1 },
                if d.2.is_nan() { -1.0 } else { d.2 })
    }).collect();
    let _ = NY;
    Ok(format!("{{\"nx\":{NX},\"ny\":{NY},\"hypoxic_km2\":{:.0},\"cells\":[{}]}}",
               g.hypoxic_area_km2(), cells.join(",")))
}

fn api_ring(body: &str) -> Result<String, String> {
    let params = Params {
        nutrient: num(body, "nutrient", 1.0).clamp(0.0, 4.0),
        rim: num(body, "rim", 1.0).clamp(0.0, 4.0),
        ..Params::default()
    };
    let years = num(body, "years", 60.0).clamp(1.0, 300.0);
    let mut ring = crate::ring::Ring::new(params);
    ring.run_years(years);
    let frac = ring.year.rem_euclid(1.0);
    ring.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    let nodes: Vec<String> = ring.diag().iter().map(|(name, o2, h2s)| {
        format!("{{\"name\":{name:?},\"o2\":{o2:.0},\"h2s\":{h2s:.0}}}")
    }).collect();
    Ok(format!("{{\"nodes\":[{}]}}", nodes.join(",")))
}

fn api_assimilate(body: &str) -> Result<String, String> {
    let years = num(body, "years", 60.0).clamp(1.0, 300.0);
    let tau = num(body, "tau_days", 30.0).clamp(1.0, 3650.0);
    let r = crate::assimilation::run_assimilation(years, tau);
    let rows: Vec<String> = r.free_rmse.iter().zip(&r.assim_rmse)
        .map(|((name, free), (_, assim))| {
            format!("{{\"field\":{name:?},\"free\":{free:.2},\"assim\":{assim:.2}}}")
        }).collect();
    Ok(format!("{{\"rows\":[{}],\"increment\":{:.1}}}",
               rows.join(","), r.mean_o2_increment))
}


fn api_enkf(body: &str) -> Result<String, String> {
    let members = num(body, "members", 24.0).clamp(8.0, 48.0) as usize;
    let years = num(body, "years", 20.0).clamp(1.0, 60.0);
    let r = crate::enkf::run_enkf(members, years, 42);
    Ok(format!("{{\"members\":{},\"free_o2\":{:.1},\"enkf_o2\":{:.1},\
                \"free_sal\":{:.2},\"enkf_sal\":{:.2},\
                \"spread_before\":{:.1},\"spread_after\":{:.1}}}",
               r.members, r.free_rmse_o2, r.enkf_rmse_o2,
               r.free_rmse_sal, r.enkf_rmse_sal,
               r.spread_o2_before, r.spread_o2_after))
}

fn api_wrecks(body: &str) -> Result<String, String> {
    let years = num(body, "years", 60.0).clamp(1.0, 300.0);
    let mut m = crate::model::Model::new(crate::config::Params {
        nutrient: num(body, "nutrient", 1.0),
        mixing: num(body, "mixing", 1.0),
        bosphorus: num(body, "bosphorus", 1.0),
        warming: num(body, "warming", 0.0),
        rim: num(body, "rim", 1.0),
        ..Default::default()
    });
    m.run_years(years);
    let rows: Vec<String> = crate::wrecks::evaluate(&m.basin).iter()
        .map(|w| format!(
            "{{\"name\":\"{}\",\"depth\":{:.0},\"age\":{:.0},\"era\":\"{}\",\"o2\":{:.0},\"h2s\":{:.0},\"wood\":{:.3},\"iron\":{:.3},\"verdict\":\"{}\"}}",
            w.name, w.depth_m, w.age_years, w.era, w.o2, w.h2s,
            w.wood, w.iron, w.verdict))
        .collect();
    let prof: Vec<String> = crate::wrecks::wood_profile(&m.basin, 1500.0)
        .iter().filter(|(z, _)| *z <= 400.0)
        .map(|(z, f)| format!("[{z:.0},{f:.3}]")).collect();
    Ok(format!("{{\"wrecks\":[{}],\"profile\":[{}]}}",
               rows.join(","), prof.join(",")))
}
