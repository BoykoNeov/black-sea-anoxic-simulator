//! Sea-level & strait feedback (D63, corrected in D75): how a higher or
//! lower Mediterranean changes the Bosphorus exchange. A rise deepens
//! the sill and takes away part of the Black Sea's surface head, so the
//! salty lower-layer inflow grows and is blocked less often.
use crate::bosphorus::{run as bos_run, BosphorusParams};

#[derive(Debug, Clone, Copy)]
pub struct SeaLevelPoint {
    /// Mediterranean level relative to today, cm.
    pub delta_h_cm: f64,
    pub upper_km3: f64,
    pub lower_km3: f64,
    pub blocked_days: f64,
    /// Lower inflow relative to today's.
    pub multiplier: f64,
}

pub fn run() -> Vec<SeaLevelPoint> {
    let at = |dh: f64| bos_run(&BosphorusParams { med_rise_cm: dh, ..Default::default() });
    let today = at(0.0).mean_lower;
    [-30.0, -15.0, 0.0, 15.0, 30.0, 50.0, 100.0].iter().map(|&dh| {
        let r = at(dh);
        SeaLevelPoint {
            delta_h_cm: dh, upper_km3: r.mean_upper, lower_km3: r.mean_lower,
            blocked_days: r.blocked_days_per_year, multiplier: r.mean_lower / today,
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn rise_strengthens_inflow() {
        let r = super::run();
        assert!(r.windows(2).all(|w| w[1].lower_km3 > w[0].lower_km3));
        assert!(r.windows(2).all(|w| w[1].blocked_days <= w[0].blocked_days));
    }
}
