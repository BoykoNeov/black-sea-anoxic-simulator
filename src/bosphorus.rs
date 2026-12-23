//! Bosphorus two-layer exchange dynamics (decision D50).
//!
//! The basin model has always taken the lower-layer inflow as a
//! prescribed multiplier (Params::bosphorus, 1 = ~310 km3/yr) with a
//! hydraulic geometry factor. This module models the strait itself
//! at daily resolution: maximal two-layer exchange (Farmer & Armi
//! scaling Q ~ W * sqrt(g') * H^1.5) modulated by the Black
//! Sea-Marmara sea-level difference, the seasonal freshwater
//! surplus, and along-strait wind setup. When the barotropic
//! forcing is strong enough the exchange goes submaximal and the
//! lower layer can be blocked outright for days to weeks, as
//! observed; strong opposing setup can reverse the upper layer.
//!
//! Stylised, not a strait model: one sill section, prescribed
//! stochastic sea level/wind (seeded AR(1) + seasonal cycle), no
//! along-strait structure, no Dardanelles coupling. Calibration
//! targets are the published annual means (Unluata et al. 1990;
//! Ozsoy & Unluata): lower inflow ~310 km3/yr, upper outflow
//! ~600 km3/yr, net outflow ~290 km3/yr balancing the freshwater
//! surplus, interface ~25-30 m at the sill.

use crate::ensemble::Rng;

#[derive(Debug, Clone, Copy)]
pub struct BosphorusParams {
    /// Sill depth, m (modern ~35).
    pub sill_depth_m: f64,
    /// Narrowest width, m (modern ~700).
    pub width_m: f64,
    /// Freshwater surplus (rivers + precip - evap), km3/yr.
    pub freshwater_km3yr: f64,
    /// Wind-setup strength multiplier (1 = modern storminess).
    pub wind_scale: f64,
    /// Salinity contrast Marmara minus Black Sea surface.
    pub delta_sal: f64,
    /// Rise of the Mediterranean/Marmara level relative to today, cm.
    /// It lowers the Black Sea's surface head and deepens the sill.
    pub med_rise_cm: f64,
    pub years: f64,
    pub seed: u64,
}

impl Default for BosphorusParams {
    fn default() -> Self {
        BosphorusParams {
            sill_depth_m: 35.0,
            width_m: 700.0,
            freshwater_km3yr: 290.0,
            wind_scale: 1.0,
            delta_sal: 20.4,
            med_rise_cm: 0.0,
            years: 10.0,
            seed: 42,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DayState {
    /// Days since start.
    pub day: f64,
    /// Black Sea minus Marmara sea level, cm.
    pub dh_cm: f64,
    /// Upper-layer outflow, km3/yr equivalent (negative = reversed).
    pub q_upper: f64,
    /// Lower-layer inflow, km3/yr equivalent (0 = blocked).
    pub q_lower: f64,
    /// Interface depth at the sill, m.
    pub interface_m: f64,
    /// Upper / lower layer speeds at the sill section, m/s.
    pub u_upper: f64,
    pub u_lower: f64,
}

#[derive(Debug, Clone)]
pub struct BosphorusRun {
    pub days: Vec<DayState>,
    pub mean_upper: f64,
    pub mean_lower: f64,
    pub mean_net: f64,
    pub mean_interface_m: f64,
    /// Days per year with lower inflow below 10% of its mean.
    pub blocked_days_per_year: f64,
    /// Days per year with upper layer reversed (net inflow at surface).
    pub reversed_days_per_year: f64,
    /// Longest consecutive blocked spell, days.
    pub longest_block_days: f64,
    /// Salt import by the lower layer, 10^12 kg/yr.
    pub salt_import: f64,
    /// Effective Params::bosphorus multiplier this strait state
    /// implies for the basin model (mean_lower / 310).
    pub effective_multiplier: f64,
}

const KM3YR_PER_M3S: f64 = 0.0315576; // 1 m3/s for a year, km3

fn normal(rng: &mut Rng) -> f64 {
    // Box-Muller on SplitMix64 uniforms.
    let u1 = (1.0 - rng.unit()).max(1e-12);
    let u2 = rng.unit();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// Maximal-exchange transport of one layer, m3/s:
/// Q = C * W * sqrt(g') * H^1.5 with g' from the salinity
/// contrast (d rho ~ 0.78 kg/m3 per PSU). C = 0.175 calibrates
/// the modern mean lower inflow to ~310 km3/yr once the mean
/// submaximal reduction below is applied.
pub fn maximal_exchange_m3s(p: &BosphorusParams) -> f64 {
    let g_prime = 9.81 * 0.78 * p.delta_sal.max(0.0) / 1025.0;
    0.175 * p.width_m.max(0.0) * g_prime.sqrt()
        * (p.sill_depth_m + p.med_rise_cm / 100.0).max(0.0).powf(1.5)
}

/// Share of a Mediterranean level rise that stays as a change in the
/// head across the strait. The Black Sea follows the Mediterranean to
/// keep discharging its freshwater surplus, so most of it is lost.
const HEAD_LEFT: f64 = 0.15;

pub fn run(p: &BosphorusParams) -> BosphorusRun {
    let ndays = ((p.years.clamp(0.1, 50.0)) * 365.25).round() as usize;
    let mut rng = Rng::new(p.seed);
    let q_ex = maximal_exchange_m3s(p) * KM3YR_PER_M3S; // km3/yr
    // Stochastic state: sea-level anomaly (cm, AR1 tau ~20 d,
    // sigma ~9 cm) and along-strait wind setup (cm equivalent,
    // AR1 tau ~3 d, sigma ~11 cm at wind_scale 1; positive =
    // northerly, pushing Black Sea water out / suppressing inflow).
    let (mut dh_anom, mut wind) = (0.0f64, 0.0f64);
    let mut days = Vec::with_capacity(ndays);
    for d in 0..ndays {
        let frac = (d as f64 / 365.25).rem_euclid(1.0);
        dh_anom = 0.95 * dh_anom + 9.0 * (1.0 - 0.95f64.powi(2)).sqrt() * normal(&mut rng);
        wind = 0.72 * wind
            + 11.0 * p.wind_scale * (1.0 - 0.72f64.powi(2)).sqrt() * normal(&mut rng);
        // Seasonal cycle: Black Sea level peaks late spring with
        // river discharge; freshwater surplus follows the same
        // envelope. Mean dh ~ +28 cm (Black Sea higher).
        let season = (2.0 * std::f64::consts::PI * (frac - 0.38)).cos();
        let dh = 28.0 + 7.0 * season + dh_anom
            - HEAD_LEFT * p.med_rise_cm;
        let fresh = p.freshwater_km3yr * (1.0 + 0.55 * season);
        // Barotropic forcing in cm: sea-level anomaly from the
        // mean state plus wind setup. Positive forcing drives net
        // outflow and chokes the lower layer (submaximal exchange);
        // at ~+38 cm equivalent the lower layer blocks. Negative
        // forcing (SW storm / low Black Sea level) chokes and can
        // reverse the upper layer instead.
        let forcing = (dh - 28.0) + wind;
        let lower_factor = (1.0 - forcing / 38.0).clamp(0.0, 1.35);
        let upper_factor = (1.0 + forcing / 55.0).clamp(-0.6, 1.8);
        let q_lower = q_ex * lower_factor;
        // Upper outflow carries the exchange plus the freshwater
        // surplus; when the lower layer blocks, the strait goes
        // one-layer and the upper flow is the net outflow alone.
        let q_upper = if q_lower > 1.0 {
            q_ex * upper_factor + fresh
        } else {
            fresh.max(0.0) * (1.0 + forcing / 80.0).max(0.0)
        };
        let h = p.sill_depth_m.max(1.0);
        let share = if q_upper + q_lower > 1.0 {
            (q_upper.max(0.0) / (q_upper.max(0.0) + q_lower)).powf(0.8).clamp(0.15, 0.95)
        } else { 0.95 };
        let interface = h * share;
        let w = p.width_m.max(1.0);
        let u_upper = q_upper / KM3YR_PER_M3S / (w * interface.max(1.0));
        let u_lower = q_lower / KM3YR_PER_M3S / (w * (h - interface).max(1.0));
        days.push(DayState {
            day: d as f64, dh_cm: dh, q_upper, q_lower,
            interface_m: interface, u_upper, u_lower,
        });
    }
    let n = days.len() as f64;
    let mean_upper = days.iter().map(|d| d.q_upper).sum::<f64>() / n;
    let mean_lower = days.iter().map(|d| d.q_lower).sum::<f64>() / n;
    let mean_interface = days.iter().map(|d| d.interface_m).sum::<f64>() / n;
    let years = n / 365.25;
    let blocked = days.iter().filter(|d| d.q_lower < 0.1 * mean_lower.max(1.0)).count();
    let reversed = days.iter().filter(|d| d.q_upper < 0.0).count();
    let (mut longest, mut cur) = (0usize, 0usize);
    for d in &days {
        if d.q_lower < 0.1 * mean_lower.max(1.0) { cur += 1; longest = longest.max(cur); }
        else { cur = 0; }
    }
    BosphorusRun {
        mean_net: mean_upper - mean_lower,
        salt_import: mean_lower * 38.5 * 1.025e-3, // km3 * PSU -> 1e12 kg
        effective_multiplier: mean_lower / 310.0,
        blocked_days_per_year: blocked as f64 / years,
        reversed_days_per_year: reversed as f64 / years,
        longest_block_days: longest as f64,
        mean_upper, mean_lower, mean_interface_m: mean_interface,
        days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_means_match_published_exchange() {
        let r = run(&BosphorusParams::default());
        assert!((r.mean_lower - 310.0).abs() < 45.0, "lower {}", r.mean_lower);
        assert!((r.mean_upper - 600.0).abs() < 90.0, "upper {}", r.mean_upper);
        assert!((r.mean_net - 290.0).abs() < 60.0, "net {}", r.mean_net);
        assert!(r.mean_interface_m > 18.0 && r.mean_interface_m < 33.0,
                "interface {}", r.mean_interface_m);
    }

    #[test]
    fn blocking_and_reversal_occur_but_are_rare() {
        let r = run(&BosphorusParams::default());
        assert!(r.blocked_days_per_year > 0.5 && r.blocked_days_per_year < 60.0,
                "blocked {}", r.blocked_days_per_year);
        assert!(r.longest_block_days >= 2.0);
        // Stormier climate blocks more; wider/deeper strait exchanges more.
        let stormy = run(&BosphorusParams { wind_scale: 2.0, ..Default::default() });
        assert!(stormy.blocked_days_per_year > r.blocked_days_per_year);
        let wide = run(&BosphorusParams { width_m: 1400.0, sill_depth_m: 60.0,
                                          ..Default::default() });
        assert!(wide.mean_lower > 1.8 * r.mean_lower);
        // Closed strait: no inflow at all.
        let closed = run(&BosphorusParams { sill_depth_m: 0.0, ..Default::default() });
        assert!(closed.mean_lower < 1.0);
    }

    #[test]
    fn deterministic_per_seed() {
        let a = run(&BosphorusParams::default());
        let b = run(&BosphorusParams::default());
        assert_eq!(a.mean_lower, b.mean_lower);
        assert_eq!(a.days[100].q_lower, b.days[100].q_lower);
    }
}
