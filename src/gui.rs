//! Local GUI: a single-executable web interface on the Rust core.
//!
//! `black-sea-gui.exe` (or `black-sea gui`) starts a tiny HTTP server
//! on 127.0.0.1 with the interface embedded in the binary and opens
//! it in the default browser. No installation, no network beyond
//! localhost, no external crates — the same offline guarantee as the
//! CLI. `/` is the complete page of `web/`, which runs this core as
//! WebAssembly in the browser. `/tools` holds what only the native
//! build does, on all cores: large ensembles, history matching,
//! nudging and the ensemble Kalman filter.
//!
//! Why not a native Win32 window? This way the exact same GUI is
//! testable and identical on Windows/Linux/macOS, and the deliverable
//! stays one self-contained .exe. The server binds localhost only.

use crate::config::TimelinePath;
use crate::ensemble::{band, run_ensemble, sensitivities, EnsembleMode, MemberResult};
use crate::history;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

/// The complete simulator page (WebAssembly build of this same core).
const PAGE: &str = include_str!("../web/index.html");
/// Tools that need many cores: large ensembles and observation methods.
const TOOLS: &str = include_str!("gui.html");
const STYLE: &str = include_str!("../web/src/style.css");
const CHARTS: &str = include_str!("../web/src/charts.js");
const HTML: &str = "text/html; charset=utf-8";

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
        ("GET", "/") => ("200 OK", HTML, PAGE.to_string()),
        ("GET", "/tools") => ("200 OK", HTML, TOOLS.to_string()),
        ("GET", "/style.css") => ("200 OK", "text/css; charset=utf-8", STYLE.to_string()),
        ("GET", "/charts.js") => ("200 OK", "text/javascript; charset=utf-8", CHARTS.to_string()),
        ("GET", "/api/health") => ("200 OK", "application/json",
                                   "{\"ok\":true}".to_string()),
        ("POST", "/api/ensemble") => json(api_ensemble(&body)),
        ("POST", "/api/history") => json(api_history(&body)),
        ("POST", "/api/assimilate") => json(api_assimilate(&body)),
        ("POST", "/api/enkf") => json(api_enkf(&body)),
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
        row("Shelf bottom O₂, µmol/kg", pick(&|m| m.diag.shelf_bottom_o2)),
        row("Chemocline, m", pick(&|m| m.diag.chemocline_m)),
        row("Chemocline in 2025, m",
            pick(&|m| m.diag_2025.map_or(f64::NAN, |d| d.chemocline_m))),
        row("Chemocline change since 2025, m (− is shallower)",
            pick(&|m| m.chemocline_change().unwrap_or(f64::NAN))),
        row("Fish habitat down to, m", pick(&|m| m.diag.fish_habitat_m)),
        row("Bottom H₂S, µmol/kg", pick(&|m| m.diag.bottom_h2s)),
        row("Water without oxygen, %", pick(&|m| 100.0 * m.diag.anoxic_volume_fraction)),
        row("Roman wreck at 210 m, wood left, %", pick(&|m| 100.0 * m.roman_wreck)),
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
    let members = (num(body, "members", 96.0) as usize).clamp(16, 192);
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
        format!("{{\"name\":{:?},\"observed\":{:.p$},\"sigma\":{:.p$},\"rejected\":{bad}}}",
                a.name, a.observed, a.sigma(), p = a.decimals())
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
        "{{\"members\":{members},\"retained\":{},\"few\":{},\"cutoff\":{cutoff},\
         \"anchors\":[{}],\"constraints\":[{}],\"paths\":[{}]}}",
        retained.len(), retained.len() < history::FEW_RETAINED, anchors.join(","), constraints.join(","),
        path_json.join(",")))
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

