//! Methane seeps & hydrate stability (decision D56).
//!
//! Hydrate stability zone from the basin temperature profile and
//! hydrostatic pressure (methane hydrate phase boundary), seep
//! bubble rise with dissolution and oxidation, and the fraction
//! of seep methane reaching the atmosphere vs consumed in the
//! water column (AOM + aerobic oxidation in the model already
//! handle the dissolved pool; this is the bubble pathway).

#[derive(Debug, Clone, Copy)]
pub struct MethaneParams {
    /// Seep depth, m.
    pub seep_depth_m: f64,
    /// Bubble radius at release, mm.
    pub bubble_mm: f64,
    /// Bottom-water warming, degC (destabilises hydrate).
    pub warming: f64,
    /// Seep flux, mol CH4 /m2/yr at the seep field.
    pub flux: f64,
}

impl Default for MethaneParams {
    fn default() -> Self {
        MethaneParams { seep_depth_m: 800.0, bubble_mm: 3.0,
                        warming: 0.0, flux: 10.0 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BubblePoint {
    pub depth_m: f64,
    pub radius_mm: f64,
    pub fraction_remaining: f64,
}

#[derive(Debug, Clone)]
pub struct MethaneRun {
    /// Top of hydrate stability zone, m (shallower = more stable).
    pub hydrate_top_m: f64,
    pub hydrate_top_warmed_m: f64,
    pub fraction_to_atmosphere: f64,
    pub fraction_dissolved: f64,
    /// Depth where bubble loses 90% of its methane.
    pub dissolution_depth_m: f64,
    pub rise_time_hours: f64,
    pub profile: Vec<BubblePoint>,
}

/// Basin temperature profile, degC (CIL minimum, deep ~9).
pub fn temp_at(z: f64, warming: f64) -> f64 {
    let base = if z < 60.0 { 14.0 - 0.11 * z }
        else if z < 150.0 { 7.4 + 0.004 * (z - 60.0) }
        else { 7.76 + 1.5 * (1.0 - (-(z - 150.0) / 700.0).exp()) };
    base + warming * (-z / 400.0).exp()
}

/// Methane hydrate equilibrium temperature at pressure (MPa),
/// Sloan & Koh fit, valid ~2-20 MPa.
pub fn hydrate_eq_temp(p_mpa: f64) -> f64 {
    // ln P = a - b/T form inverted, calibrated: 2.6 MPa at 0C,
    // 7.7 MPa at 8C, 15 MPa at 14C approx.
    2.0 + 8.5 * (p_mpa.max(0.1) / 3.0).ln()
}

pub fn hydrate_top(warming: f64) -> f64 {
    // Shallowest depth where T(z) <= T_eq(P(z)) in sediment
    // (geothermal gradient pushes base down; top is water-column
    // controlled). Scan 100-2000 m.
    let mut z = 100.0;
    while z < 2000.0 {
        let p = 0.1 + 0.0102 * z; // MPa
        if temp_at(z, warming) <= hydrate_eq_temp(p) {
            return z;
        }
        z += 5.0;
    }
    f64::NAN
}

pub fn run(p: &MethaneParams) -> MethaneRun {
    // Bubble rise: terminal velocity ~0.25 m/s for mm bubbles,
    // dissolution rate proportional to undersaturation and
    // surface/volume; oxidation of dissolved fraction handled
    // as a sink below the chemocline (AOM) vs above (aerobic).
    let mut z = p.seep_depth_m.clamp(30.0, 2200.0);
    let mut r = p.bubble_mm.clamp(0.3, 12.0);
    let r0 = r;
    let mut frac = 1.0f64;
    let mut t_h = 0.0f64;
    let mut profile = Vec::new();
    let mut diss_depth = 0.0;
    while z > 0.0 && frac > 0.001 {
        profile.push(BubblePoint { depth_m: z, radius_mm: r,
                                   fraction_remaining: frac });
        if frac < 0.1 && diss_depth == 0.0 { diss_depth = z; }
        let dz = 10.0f64.min(z);
        let vel = 0.18 + 0.05 * r; // m/s
        let dt_h = dz / vel / 3600.0;
        t_h += dt_h;
        // Dissolution: fractional loss per metre, stronger for
        // small bubbles and shallow (low pressure) water.
        let k = 0.0135 / r * (1.0 + 250.0 / (z + 60.0));
        let loss = (k * dz).min(0.9);
        frac *= 1.0 - loss;
        // Radius: expansion from pressure drop vs dissolution.
        let p_ratio = ((z + 10.0) / (z - dz + 10.0)).powf(1.0 / 3.0);
        r = (r * p_ratio * (1.0 - loss).powf(1.0 / 3.0)).clamp(0.05, 20.0);
        let _ = r0;
        z -= dz;
    }
    profile.push(BubblePoint { depth_m: 0.0, radius_mm: r,
                               fraction_remaining: frac });
    MethaneRun {
        hydrate_top_m: hydrate_top(0.0),
        hydrate_top_warmed_m: hydrate_top(p.warming),
        fraction_to_atmosphere: frac,
        fraction_dissolved: 1.0 - frac,
        dissolution_depth_m: diss_depth,
        rise_time_hours: t_h,
        profile,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hydrate_and_bubbles() {
        let r = run(&MethaneParams::default());
        assert!(r.hydrate_top_m > 300.0 && r.hydrate_top_m < 1200.0,
                "top {}", r.hydrate_top_m);
        // Deep seep: almost nothing reaches atmosphere.
        assert!(r.fraction_to_atmosphere < 0.05,
                "frac {}", r.fraction_to_atmosphere);
        // Shallow seep + big bubbles: much more survives.
        let shallow = run(&MethaneParams { seep_depth_m: 120.0,
                                           bubble_mm: 6.0, ..Default::default() });
        assert!(shallow.fraction_to_atmosphere > r.fraction_to_atmosphere + 0.1);
        // Warming deepens (destabilises) the top.
        assert!(hydrate_top(2.0) >= hydrate_top(0.0));
    }
}
