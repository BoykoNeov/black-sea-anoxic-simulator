//! Ventilation age tracers (decision D55).
//!
//! Passive CFC-12 / SF6-like tracers diffusing into the basin
//! from a time-varying atmospheric history, on the basin grid
//! with a Kz profile shaped like the model's (strong surface,
//! minimum at the pycnocline, weak deep). Apparent age from the
//! concentration ratio to the modern atmosphere. A validation
//! axis the biogeochemistry was never tuned against: published
//! Black Sea deep-water ages are centuries, CIL water ~years.

#[derive(Debug, Clone, Copy)]
pub struct AgeParams {
    pub kz_scale: f64,
    pub years: f64, // integration from 1940
}

impl Default for AgeParams {
    fn default() -> Self { AgeParams { kz_scale: 1.0, years: 85.0 } }
}

#[derive(Debug, Clone, Copy)]
pub struct AgeLayer {
    pub depth_m: f64,
    pub cfc12: f64,   // fraction of modern atmospheric equilibrium
    pub sf6: f64,
    pub age_cfc_years: f64,
    pub age_sf6_years: f64,
}

#[derive(Debug, Clone)]
pub struct AgeRun {
    pub layers: Vec<AgeLayer>,
    pub age_100m: f64,
    pub age_500m: f64,
    pub age_1500m: f64,
    /// Depth where CFC fraction falls below 1% (penetration).
    pub cfc_penetration_m: f64,
}

/// Atmospheric history, fraction of 2025 value.
/// CFC-12 from its northern-hemisphere mixing ratio (ppt): 7 in 1950,
/// 114 in 1970, 477 in 1990, peak 544 in 2003, 483 in 2025.
/// SF6: near-linear growth since the 1980s (Bullister 2015).
fn atm_cfc(year: f64) -> f64 {
    let pts = [(1940.0, 0.0), (1950.0, 0.014), (1960.0, 0.062),
               (1970.0, 0.236), (1980.0, 0.611), (1990.0, 0.988),
               (2003.0, 1.126), (2025.0, 1.0)];
    interp(&pts, year)
}
fn atm_sf6(year: f64) -> f64 {
    let pts = [(1955.0, 0.0), (1970.0, 0.004), (1980.0, 0.07),
               (1990.0, 0.23), (2005.0, 0.47), (2015.0, 0.72), (2025.0, 1.0)];
    interp(&pts, year)
}
fn interp(pts: &[(f64, f64)], x: f64) -> f64 {
    if x <= pts[0].0 { return pts[0].1; }
    for w in pts.windows(2) {
        if x <= w[1].0 {
            return w[0].1 + (x - w[0].0) / (w[1].0 - w[0].0) * (w[1].1 - w[0].1);
        }
    }
    pts[pts.len() - 1].1
}

fn kz(z: f64, scale: f64) -> f64 {
    // m2/yr: surface mixed ~3000, pycnocline min ~30 at 120 m,
    // deep ~120. (1e-5 m2/s = 315 m2/yr.)
    let base = 90.0 + 2900.0 * (-(z / 55.0).powi(2)).exp()
        - 55.0 * (-((z - 130.0) / 70.0).powi(2)).exp();
    base.max(18.0) * scale
}

pub fn run(p: &AgeParams) -> AgeRun {
    // Basin-like grid: 5 m to 200 m, stretching below.
    let mut z = vec![2.5];
    while *z.last().unwrap() < 2150.0 {
        let dz = if *z.last().unwrap() < 200.0 { 5.0 }
            else if *z.last().unwrap() < 600.0 { 20.0 } else { 50.0 };
        z.push(z.last().unwrap() + dz);
    }
    let n = z.len();
    let dz: Vec<f64> = (0..n).map(|i| {
        if i == 0 { z[1] - z[0] } else if i == n - 1 { z[i] - z[i - 1] }
        else { 0.5 * (z[i + 1] - z[i - 1]) }
    }).collect();
    let (mut cfc, mut sf6) = (vec![0.0; n], vec![0.0; n]);
    // Implicit diffusion, monthly steps, Thomas algorithm.
    let dt = 1.0 / 12.0;
    let start = 2025.0 - p.years;
    let steps = (p.years / dt).round() as usize;
    // Build constant tridiagonal coefficients.
    let (mut a, mut b, mut c) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    for i in 0..n {
        let k_up = if i == 0 { 0.0 } else {
            kz(0.5 * (z[i] + z[i - 1]), p.kz_scale) / ((z[i] - z[i - 1]) * dz[i])
        };
        let k_dn = if i == n - 1 { 0.0 } else {
            kz(0.5 * (z[i] + z[i + 1]), p.kz_scale) / ((z[i + 1] - z[i]) * dz[i])
        };
        a[i] = -dt * k_up;
        c[i] = -dt * k_dn;
        b[i] = 1.0 + dt * (k_up + k_dn);
    }
    let solve = |x: &mut Vec<f64>, surf: f64| {
        let (mut cp, mut dp) = (vec![0.0; n], vec![0.0; n]);
        let mut rhs = x.clone();
        rhs[0] = surf;
        // Dirichlet surface row.
        cp[0] = 0.0; dp[0] = surf;
        for i in 1..n {
            let m = b[i] - a[i] * cp[i - 1];
            cp[i] = c[i] / m;
            dp[i] = (rhs[i] - a[i] * dp[i - 1]) / m;
        }
        x[n - 1] = dp[n - 1];
        for i in (0..n - 1).rev() {
            x[i] = dp[i] - cp[i] * x[i + 1];
        }
        x[0] = surf;
    };
    for s in 0..steps {
        let year = start + s as f64 * dt;
        solve(&mut cfc, atm_cfc(year));
        solve(&mut sf6, atm_sf6(year));
    }
    // Apparent age: invert atmospheric history (rising limb).
    let age_of = |frac: f64, hist: fn(f64) -> f64| -> f64 {
        if frac <= 0.001 { return 999.0; }
        if hist(2025.0) - frac < 0.01 { return 0.0; }
        // CFC-12 has declined since 2003: invert its rising limb only.
        let mut lo = 1940.0;
        let mut hi = if hist(2003.0) > 1.0 { 2003.0 } else { 2025.0 };
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if hist(mid) < frac { lo = mid; } else { hi = mid; }
        }
        (2025.0 - 0.5 * (lo + hi)).clamp(0.0, 999.0)
    };
    let layers: Vec<AgeLayer> = (0..n).map(|i| AgeLayer {
        depth_m: z[i], cfc12: cfc[i], sf6: sf6[i],
        age_cfc_years: age_of(cfc[i], atm_cfc),
        age_sf6_years: age_of(sf6[i], atm_sf6),
    }).collect();
    let at = |depth: f64| layers.iter()
        .min_by(|x, y| (x.depth_m - depth).abs()
            .partial_cmp(&(y.depth_m - depth).abs()).unwrap())
        .map(|l| l.age_cfc_years).unwrap_or(999.0);
    let pen = layers.iter().filter(|l| l.cfc12 > 0.01)
        .map(|l| l.depth_m).fold(0.0f64, f64::max);
    AgeRun {
        age_100m: at(100.0), age_500m: at(500.0), age_1500m: at(1500.0),
        cfc_penetration_m: pen, layers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_increase_with_depth() {
        let r = run(&AgeParams::default());
        assert!(r.age_100m < r.age_500m, "{} {}", r.age_100m, r.age_500m);
        assert!(r.age_500m <= r.age_1500m);
        assert!(r.cfc_penetration_m > 100.0 && r.cfc_penetration_m < 1500.0,
                "pen {}", r.cfc_penetration_m);
        // More mixing = younger deep water.
        let fast = run(&AgeParams { kz_scale: 3.0, ..Default::default() });
        assert!(fast.cfc_penetration_m >= r.cfc_penetration_m);
    }
}
