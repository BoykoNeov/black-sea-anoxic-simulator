//! Seawater properties: EOS-80 density (UNESCO), Brunt-Vaisala
//! frequency, and Garcia & Gordon (1992) oxygen solubility.

/// Potential density anomaly sigma-theta (kg/m3), EOS-80 polynomial
/// (Millero & Poisson 1981) at atmospheric pressure.
/// T in degC, S in PSU. Accurate to ~0.01 kg/m3 in our range.
pub fn sigma_theta(t: f64, s: f64) -> f64 {
    let rhow = 999.842594 + 6.793952e-2 * t - 9.095290e-3 * t * t
        + 1.001685e-4 * t.powi(3) - 1.120083e-6 * t.powi(4) + 6.536336e-9 * t.powi(5);
    let a = 8.24493e-1 - 4.0899e-3 * t + 7.6438e-5 * t * t - 8.2467e-7 * t.powi(3)
        + 5.3875e-9 * t.powi(4);
    let b = -5.72466e-3 + 1.0227e-4 * t - 1.6546e-6 * t * t;
    let c = 4.8314e-4;
    rhow + a * s + b * s * s.sqrt() + c * s * s - 1000.0
}

/// Brunt-Vaisala frequency squared N2 (1/s2) at cell interfaces,
/// from the density gradient. Positive = stable.
pub fn n2_interfaces(z: &[f64], sigma: &[f64]) -> Vec<f64> {
    let n = z.len();
    let mut out = vec![0.0; n + 1];
    for i in 1..n {
        let drho_dz = (sigma[i] - sigma[i - 1]) / (z[i] - z[i - 1]); // kg/m4, z down
        out[i] = 9.81 / 1015.0 * drho_dz;
    }
    out[0] = out[1];
    out[n] = out[n - 1];
    out
}

/// Oxygen solubility (umol/kg) at saturation, Garcia & Gordon (1992)
/// combined fit, moist air at 1 atm. T in degC, S in PSU.
pub fn o2_saturation_umol_kg(t: f64, s: f64) -> f64 {
    let ts = ((298.15 - t) / (273.15 + t)).ln();
    let a = [5.80818, 3.20684, 4.11890, 4.93845, 1.01567, 1.41575];
    let b = [-7.01211e-3, -7.25958e-3, -7.93334e-3, -5.54491e-3];
    let c0 = -1.32412e-7;
    let mut ln_c = a[0] + a[1] * ts + a[2] * ts.powi(2) + a[3] * ts.powi(3)
        + a[4] * ts.powi(4) + a[5] * ts.powi(5);
    ln_c += s * (b[0] + b[1] * ts + b[2] * ts.powi(2) + b[3] * ts.powi(3)) + c0 * s * s;
    ln_c.exp()
}

/// Schmidt number for O2 in seawater (Wanninkhof 2014 polynomial).
pub fn schmidt_o2(t: f64) -> f64 {
    1920.4 - 135.6 * t + 5.2122 * t * t - 0.10939 * t.powi(3) + 0.00093777 * t.powi(4)
}

/// Air-sea gas-transfer (piston) velocity for O2, m/day.
/// Wanninkhof (2014): k = 0.251 u^2 (Sc/660)^-0.5 cm/h, u in m/s.
pub fn piston_velocity_m_day(wind_m_s: f64, t: f64) -> f64 {
    let k_cm_h = 0.251 * wind_m_s * wind_m_s * (schmidt_o2(t) / 660.0).powf(-0.5);
    k_cm_h * 0.24 // cm/h -> m/day
}
