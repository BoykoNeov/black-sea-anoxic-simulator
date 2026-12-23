//! Calibration printout: model profile vs the observed composite
//! after several spin-up lengths, plus seasonal shelf oxygen.
//! cargo run --release --example calibrate -- [years ...]
use black_sea::{observed::OBSERVED, Diagnostics, Model, Params};

fn main() {
    let spans: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let spans = if spans.is_empty() { vec![60.0, 300.0, 1000.0] } else { spans };
    let runs: Vec<Model> = std::thread::scope(|s| {
        let hs: Vec<_> = spans.iter().map(|&y| s.spawn(move || {
            let mut m = Model::new(Params::default());
            if y > 200.0 { m.dt = 5.0 / 365.25; }
            m.run_years(y + 0.70);
            m
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (y, m) in spans.iter().zip(&runs) {
        let b = &m.basin;
        println!("\n== {y} yr: depth | T obs/mod | S | O2 | H2S | NO3 | NH4 | PO4 | Mn2 | sigma");
        for o in OBSERVED {
            let v = |f: &[f64]| b.grid.interp(f, o.0);
            println!("{:6.0} | {:5.1} {:5.1} | {:5.2} {:5.2} | {:4.0} {:4.0} | {:4.0} {:4.0} | {:4.1} {:4.1} | {:4.0} {:4.0} | {:4.1} {:4.1} | {:4.1} {:4.1} | {:.3}",
                o.0, o.1, v(&b.temp), o.2, v(&b.sal), o.3, v(&b.o2), o.4, v(&b.h2s),
                o.5, v(&b.no3), o.6, v(&b.nh4), o.7, v(&b.po4), o.8, v(&b.mn2),
                black_sea::eos::sigma_theta(v(&b.temp), v(&b.sal)));
        }
        // Misfit in units of the composite's +/-20% (plus a floor).
        for (k, name, get, floor) in [
            (1, "T", &b.temp, 0.5), (2, "S", &b.sal, 0.3), (3, "O2", &b.o2, 15.0),
            (4, "H2S", &b.h2s, 10.0), (5, "NO3", &b.no3, 1.0), (6, "NH4", &b.nh4, 3.0),
            (7, "PO4", &b.po4, 0.3), (8, "Mn", &b.mn2, 0.5)] {
            let e: f64 = OBSERVED.iter().map(|o| {
                let v = black_sea::observed::field(o, k);
                let tol = floor + if k > 2 { 0.2 * v } else { 0.0 };
                ((b.grid.interp(get, o.0) - v) / tol).powi(2)
            }).sum::<f64>() / OBSERVED.len() as f64;
            print!("{name} {:.2}  ", e.sqrt());
        }
        let mut a = Model::new(m.params);
        (a.basin, a.shelf, a.coast) = (m.basin.clone(), m.shelf.clone(), m.coast.clone());
        (a.coastal, a.year) = (m.coastal.clone(), m.year);
        let (mut e, mut k) = (0.0, 0.0);
        while a.year < m.year + 1.0 { a.step(); e += a.export_basin; k += 1.0; }
        println!("| export {:.1} gC/m2/yr", e / k * 12e-3);
        let d = Diagnostics::of(m);
        println!("#D {} {} {} {} {} {}", d.shelf_bottom_o2, d.coast_bottom_o2, d.chemocline_m, d.suboxic_thickness_m, d.deep_alk, d.deep_dic);
        Diagnostics::of(m).print(&format!("after {y} yr"));
    }
}
