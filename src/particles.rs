//! Pollutant/microplastic particle tracking (D64, redone in D75).
//!
//! Lagrangian particles released off the Danube, Varna or the Bosphorus
//! drift with a prescribed cyclonic Rim Current (~20 cm/s along the
//! slope, a few cm/s inside), a southward shelf drift along the western
//! coast and eddy dispersion. They stay inside the real coastline and
//! can strand where they touch it.
use crate::ensemble::Rng;

#[derive(Debug, Clone, Copy)]
pub struct ParticleParams {
    /// 0 = Danube, 1 = Varna, 2 = Bosphorus.
    pub source: i32,
    pub n: usize,
    pub years: f64,
    pub seed: u64,
    /// Chance of stranding on each daily contact with the shore.
    pub beaching: f64,
    /// Rim Current speed multiplier.
    pub rim: f64,
}

impl Default for ParticleParams {
    fn default() -> Self {
        ParticleParams { source: 0, n: 400, years: 3.0, seed: 42, beaching: 0.02, rim: 1.0 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ParticleEnd {
    pub lon: f64,
    pub lat: f64,
    pub beached: bool,
    /// Left the sea through the Bosphorus.
    pub exited: bool,
    /// Time adrift, years.
    pub age_years: f64,
}

#[derive(Debug, Clone)]
pub struct ParticleRun {
    pub ends: Vec<ParticleEnd>,
    pub beached_frac: f64,
    pub mean_lon: f64,
    pub mean_lat: f64,
    /// Stranded or afloat along the Bulgarian coast at the end.
    pub frac_bulgarian_coast: f64,
    pub frac_bosphorus_exit: f64,
}

/// Simplified Black Sea coastline, lon/lat (same as the web map).
pub const COAST: &[(f64, f64)] = &[
    (28.98, 41.23), (28.60, 41.35), (28.02, 41.60), (27.85, 42.00),
    (27.55, 42.18), (27.47, 42.50), (27.90, 42.70), (27.88, 43.05),
    (27.92, 43.21), (28.25, 43.30), (28.58, 43.36), (28.65, 43.85),
    (29.00, 44.35), (29.25, 44.90), (29.65, 45.15), (29.75, 45.45),
    (29.55, 45.65), (29.15, 45.85), (29.70, 46.05), (30.15, 46.25),
    (30.72, 46.48), (31.50, 46.62), (32.05, 46.35), (32.35, 46.15),
    (32.15, 45.95), (32.45, 45.55), (32.90, 45.15), (33.35, 44.75),
    (33.52, 44.62), (33.90, 44.42), (34.17, 44.49), (34.90, 44.62),
    (35.38, 45.03), (36.05, 45.15), (36.65, 45.25), (37.05, 45.05),
    (37.32, 44.89), (37.77, 44.72), (38.55, 44.55), (39.07, 44.10),
    (39.72, 43.58), (40.45, 43.25), (41.02, 43.00), (41.35, 42.60),
    (41.65, 42.15), (41.64, 41.65), (41.42, 41.41), (40.52, 41.03),
    (39.72, 41.00), (38.40, 40.95), (37.20, 41.05), (36.33, 41.29),
    (35.90, 41.65), (35.15, 42.03), (34.55, 41.95), (33.77, 41.98),
    (32.90, 41.65), (31.79, 41.45), (30.90, 41.28), (30.05, 41.22),
    (29.15, 41.23), (29.05, 41.02), (28.95, 41.02),
];

/// Is a point inside the coastline? (even-odd rule)
pub fn in_sea(lon: f64, lat: f64) -> bool {
    let mut inside = false;
    for (i, &(x1, y1)) in COAST.iter().enumerate() {
        let (x0, y0) = COAST[if i == 0 { COAST.len() - 1 } else { i - 1 }];
        if (y1 > lat) != (y0 > lat)
            && lon < (x0 - x1) * (lat - y1) / (y0 - y1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// Surface current, m/s (east, north).
pub fn current(lon: f64, lat: f64, rim: f64) -> (f64, f64) {
    // Elliptical gyre fitted to the abyssal plain; r = 1 is the slope.
    let (dx, dy) = ((lon - 34.6) / 5.6, (lat - 43.1) / 1.45);
    let r = (dx * dx + dy * dy).sqrt().max(1e-6);
    let speed = rim * (0.04 * r.min(1.0) + 0.18 * (-((r - 1.0) / 0.28).powi(2)).exp());
    // Tangent to the ellipse, anticlockwise, in metres.
    let (tx, ty) = (-dy / r * 5.6 * 80.0, dx / r * 1.45 * 111.0);
    let len = (tx * tx + ty * ty).sqrt().max(1e-6);
    let (mut u, mut v) = (speed * tx / len, speed * ty / len);
    // Danube plume water hugs the western shelf southward.
    if lon < 30.8 && lat > 42.0 {
        u -= 0.01;
        v -= 0.06;
    }
    (u, v)
}

pub fn run(p: &ParticleParams) -> ParticleRun {
    const DAY_KM: f64 = 86.4; // m/s -> km/day
    // Eddy diffusivity ~400 m2/s: random step per day, km per axis.
    let spread = (2.0f64 * 400.0 * 86400.0).sqrt() / 1000.0 * 3f64.sqrt();
    let mut rng = Rng::new(p.seed);
    let (sx, sy) = match p.source { 1 => (28.15, 43.15), 2 => (29.15, 41.4), _ => (29.95, 45.05) };
    let days = (p.years * 365.25).round() as usize;
    let mut ends = Vec::with_capacity(p.n);
    for _ in 0..p.n {
        let (mut x, mut y) = (sx, sy);
        for _ in 0..20 {
            let (a, b) = (sx + (rng.unit() - 0.5) * 0.4, sy + (rng.unit() - 0.5) * 0.3);
            if in_sea(a, b) { (x, y) = (a, b); break; }
        }
        let (mut beached, mut exited, mut age) = (false, false, p.years);
        for day in 0..days {
            let (u, v) = current(x, y, p.rim);
            let km_e = u * DAY_KM + (2.0 * rng.unit() - 1.0) * spread;
            let km_n = v * DAY_KM + (2.0 * rng.unit() - 1.0) * spread;
            let (nx, ny) = (x + km_e / (111.3 * y.to_radians().cos()), y + km_n / 111.0);
            // The strait's upper layer draws surface water out.
            if (nx - 29.1).abs() < 0.12 && ny < 41.36 && rng.unit() < 0.5 {
                (exited, age) = (true, day as f64 / 365.25);
                break;
            }
            if in_sea(nx, ny) {
                (x, y) = (nx, ny);
            } else if rng.unit() < p.beaching {
                (beached, age) = (true, day as f64 / 365.25);
                break;
            } // else it is washed back and tries again tomorrow
        }
        ends.push(ParticleEnd { lon: x, lat: y, beached, exited, age_years: age });
    }
    let n = ends.len().max(1) as f64;
    let share = |f: &dyn Fn(&ParticleEnd) -> bool| ends.iter().filter(|e| f(e)).count() as f64 / n;
    ParticleRun {
        beached_frac: share(&|e| e.beached),
        frac_bulgarian_coast: share(&|e| !e.exited && e.lon < 28.7 && (42.0..=43.75).contains(&e.lat)),
        frac_bosphorus_exit: share(&|e| e.exited),
        mean_lon: ends.iter().map(|e| e.lon).sum::<f64>() / n,
        mean_lat: ends.iter().map(|e| e.lat).sum::<f64>() / n,
        ends,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_stay_in_sea() {
        for source in 0..3 {
            let r = run(&ParticleParams { source, n: 100, ..Default::default() });
            assert!(r.ends.iter().all(|e| in_sea(e.lon, e.lat)));
        }
        assert!(in_sea(34.0, 43.0) && !in_sea(34.2, 45.3) && !in_sea(27.0, 43.0));
    }

    #[test]
    fn gyre_is_cyclonic() {
        assert!(current(34.6, 44.5, 1.0).0 < -0.1, "north side flows west");
        assert!(current(34.6, 41.7, 1.0).0 > 0.1, "south side flows east");
    }
}
