//! Double-clickable GUI executable: starts the local interface on
//! 127.0.0.1 and opens it in the default browser. Fully offline.
//! Flags: --port N (default: pick a free port), --no-open.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port = args.windows(2)
        .find(|w| w[0] == "--port")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(0);
    let open = !args.iter().any(|a| a == "--no-open");
    if let Err(e) = black_sea::gui::serve(port, open) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
