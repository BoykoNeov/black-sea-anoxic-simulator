//! Carbonate system: pH, pCO2 and aragonite saturation from DIC and
//! total alkalinity, including the sulfide and ammonium contributions
//! to alkalinity that matter in anoxic Black Sea water
//! (Hiscock & Millero 2006).
//!
//! Constants: K1/K2 Mehrbach et al. refit by Dickson & Millero
//! (1987); KB Dickson (1990); Kw Millero (1995); K0 Weiss (1974);
//! H2S Millero et al. (1988); total boron from salinity (Lee et al.
//! 2010). The NH4 acid constant is a temperature-adjusted
//! approximation. Pressure effects are neglected throughout.
//!
//! pH here is in-situ pH on an approximately total scale. Literature
//! Black Sea pH is often reported at 25 C on the seawater scale,
//! which reads ~0.2 lower than in-situ cold deep water; validation
//! anchors account for that.

#[derive(Debug, Clone, Copy)]
pub struct Carbonate {
    pub ph: f64,
    pub pco2_uatm: f64,
    pub omega_aragonite: f64,
    pub co3_umol_kg: f64,
    /// d(pCO2)/d(DIC) at constant alkalinity, uatm per umol/kg.
    pub dpco2_ddic: f64,
}

struct Consts { k1: f64, k2: f64, kb: f64, kw: f64, k0: f64, kh2s: f64, knh4: f64 }

fn consts(t: f64, s: f64) -> Consts {
    let tk = t + 273.15;
    let sq = s.sqrt();
    let pk1 = 3670.7 / tk - 62.008 + 9.7944 * tk.ln() - 0.0118 * s + 0.000116 * s * s;
    let pk2 = 1394.7 / tk + 4.777 - 0.0184 * s + 0.000118 * s * s;
    let ln_kb = (-8966.9 - 2890.53 * sq - 77.942 * s + 1.728 * s * sq - 0.0996 * s * s) / tk
        + (148.0248 + 137.1942 * sq + 1.62142 * s)
        + (-24.4344 - 25.085 * sq - 0.2474 * s) * tk.ln()
        + 0.053105 * sq * tk;
    let ln_kw = 148.9652 - 13847.26 / tk - 23.6521 * tk.ln()
        + (118.67 / tk - 5.977 + 1.0495 * tk.ln()) * sq - 0.01615 * s;
    let ln_k0 = -60.2409 + 93.4517 * (100.0 / tk) + 23.3585 * (tk / 100.0).ln()
        + s * (0.023517 - 0.023656 * (tk / 100.0) + 0.0047036 * (tk / 100.0).powi(2));
    Consts {
        k1: exp10(-pk1),
        k2: exp10(-pk2),
        kb: ln_kb.exp(),
        kw: ln_kw.exp(),
        k0: ln_k0.exp(),
        kh2s: (225.838 - 13275.3 / tk - 34.6435 * tk.ln()
               + 0.3449 * sq - 0.0274 * s).exp(),
        knh4: exp10(-(9.25 - 0.03 * (t - 25.0))),
    }
}

fn exp10(x: f64) -> f64 { (x * std::f64::consts::LN_10).exp() }

/// Solve the carbonate system. DIC/TA/H2S/NH4 in umol/kg, T degC, S PSU.
pub fn solve(dic: f64, ta: f64, t: f64, s: f64, h2s: f64, nh4: f64) -> Carbonate {
    let (dic, ta, h2s, nh4) = (dic * 1e-6, ta * 1e-6, h2s * 1e-6, nh4 * 1e-6);
    let c = consts(t, s);
    let bt = 0.0004326 * s / 35.0; // total boron, mol/kg
    // Alkalinity residual and its derivative d(alk)/d(ln h).
    let k12 = c.k1 * c.k2;
    let f = |h: f64| -> (f64, f64) {
        let d = 1.0 / (h * h + c.k1 * h + k12);
        let (hco3, co3) = (dic * c.k1 * h * d, dic * k12 * d);
        let co2 = dic * h * h * d;
        let weak = |total: f64, k: f64| {
            let base = total * k / (k + h);
            (base, -base * h / (k + h))
        };
        let (b, db) = weak(bt, c.kb);
        let (hs, dhs) = weak(h2s, c.kh2s);
        let (nh3, dnh3) = weak(nh4, c.knh4);
        let oh = c.kw / h;
        (hco3 + 2.0 * co3 + b + hs + nh3 + oh - h - ta,
         -(hco3 * co2 + hco3 * co3 + 4.0 * co2 * co3) / dic.max(1e-12)
             + db + dhs + dnh3 - oh - h)
    };
    // Newton in ln[H+], safeguarded by a pH 5-10 bracket (the residual
    // decreases monotonically with H+): ~4 iterations instead of 28
    // bisections, converged to 1e-9 in ln h.
    let (mut lo, mut hi) = (1e-10f64.ln(), 1e-5f64.ln());
    let mut x = 1e-8f64.ln();
    for _ in 0..40 {
        let (r, dr) = f(x.exp());
        if r > 0.0 { lo = x; } else { hi = x; }
        let mut next = x - r / dr;
        if !(next > lo && next < hi) { next = 0.5 * (lo + hi); }
        let step = (next - x).abs();
        x = next;
        if step < 1e-9 { break; }
    }
    let h = x.exp();
    let denom = h * h + c.k1 * h + c.k1 * c.k2;
    let co2 = dic * h * h / denom;
    let co3 = dic * c.k1 * c.k2 / denom;
    let hco3 = dic * c.k1 * h / denom;
    // Aragonite saturation: [Ca2+] ~ salinity-proportional,
    // Ksp aragonite after Mucci (1983), pressure neglected.
    let ca = 0.01028 * s / 35.0;
    let tk = t + 273.15;
    let log_ksp = -171.945 - 0.077993 * tk + 2903.293 / tk + 71.595 * tk.log10()
        + (-0.068393 + 0.0017276 * tk + 88.135 / tk) * s.sqrt()
        - 0.10018 * s + 0.0059415 * s * s.sqrt();
    // Implicit differentiation of alkalinity(DIC, ln h) = const.
    let carb_alk = (hco3 + 2.0 * co3) / dic.max(1e-12); // per mol DIC
    let dco2 = co2 / dic.max(1e-12) - co2 * carb_alk * carb_alk / f(h).1;
    Carbonate {
        dpco2_ddic: dco2 / c.k0,
        ph: -h.log10(),
        pco2_uatm: co2 / c.k0 * 1e6,
        omega_aragonite: ca * co3 / exp10(log_ksp),
        co3_umol_kg: co3 * 1e6,
    }
}

/// CO2 piston velocity, m/day (Wanninkhof 2014, Schmidt number for CO2).
pub fn co2_piston_velocity_m_day(wind_m_s: f64, t: f64) -> f64 {
    let sc = 2116.8 - 136.25 * t + 4.7353 * t * t - 0.092307 * t.powi(3)
        + 0.0007555 * t.powi(4);
    0.251 * wind_m_s * wind_m_s * (sc / 660.0).powf(-0.5) * 0.24
}

/// CO2 solubility K0, mol/kg/atm (Weiss 1974).
pub fn co2_solubility(t: f64, s: f64) -> f64 { consts(t, s).k0 }
