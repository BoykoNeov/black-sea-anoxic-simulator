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
        Diagnostics::of(m).print(&format!("after {y} yr"));
    }
}
