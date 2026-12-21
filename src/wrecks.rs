//! Shipwreck preservation explorer.
//!
//! The Black Sea's anoxic deep preserves wooden wrecks for
//! millennia (Black Sea MAP found 60+ wrecks, Byzantine Sinop D
//! at ~325 m with mast and rudders standing). Preservation depends
//! on oxygen (shipworm Teredo + microbial decay need O2), H2S
//! (inhibits borers, but attacks iron), temperature, and burial.
//!
//! Model: decay rate k = k0 * O2/(O2+8) * Q10(T) with H2S
//! inhibition; wood survival = exp(-k * age). Iron corrosion
//! peaks in the suboxic/chemocline zone (microbially influenced),
//! slower in full anoxia, concretion in oxic water.

use crate::state::Column;

pub struct Wreck {
    pub name: &'static str,
    pub depth_m: f64,
    pub age_years: f64,
    pub era: &'static str,
}

pub const WRECKS: &[Wreck] = &[
    Wreck { name: "Sinop D (Byzantine)", depth_m: 325.0, age_years: 1500.0, era: "~5th-7th c." },
    Wreck { name: "Sinop A (Byzantine)", depth_m: 320.0, age_years: 1200.0, era: "~8th c." },
    Wreck { name: "Black Sea MAP Ottoman", depth_m: 180.0, age_years: 350.0, era: "~17th c." },
    Wreck { name: "Medieval wreck off Sozopol", depth_m: 90.0, age_years: 800.0, era: "~13th c." },
    Wreck { name: "Roman wreck off Varna", depth_m: 55.0, age_years: 1800.0, era: "~2nd c." },
    Wreck { name: "Greek wreck off Kiten", depth_m: 45.0, age_years: 2400.0, era: "~4th c. BC" },
    Wreck { name: "WWII submarine (shelf)", depth_m: 70.0, age_years: 82.0, era: "1943" },
    Wreck { name: "Hypothetical trireme, deep", depth_m: 1200.0, age_years: 2400.0, era: "~4th c. BC" },
];

pub struct WreckState {
    pub name: &'static str,
    pub depth_m: f64,
    pub age_years: f64,
    pub era: &'static str,
    pub o2: f64,
    pub h2s: f64,
    pub temp: f64,
    /// Wood survival fraction 0-1.
    pub wood: f64,
    /// Iron survival fraction 0-1.
    pub iron: f64,
    pub verdict: &'static str,
}

fn at(col: &Column, f: &[f64], depth: f64) -> f64 {
    col.grid.interp(f, depth.min(col.grid.depth_max - 1.0))
}

pub fn evaluate(basin: &Column) -> Vec<WreckState> {
    WRECKS.iter().map(|w| {
        let o2 = at(basin, &basin.o2, w.depth_m);
        let h2s = at(basin, &basin.h2s, w.depth_m);
        let temp = at(basin, &basin.temp, w.depth_m);
        // Wood: shipworm/microbial decay needs oxygen; H2S inhibits.
        let q10 = 2.0f64.powf((temp - 9.0) / 10.0);
        let k_wood = 0.055 * (o2 / (o2 + 8.0)) * q10
            / (1.0 + h2s / 25.0)
            + 0.000012; // anaerobic background, ~millennial
        let wood = (-k_wood * w.age_years).exp();
        // Iron: corrosion fastest suboxic (MIC), concretion oxic,
        // slow sulfidic.
        let mic = (-((o2 - 12.0) / 18.0).powi(2)).exp();
        let k_iron = 0.0016 * (0.25 + o2 / (o2 + 60.0) + 1.6 * mic)
            / (1.0 + h2s / 300.0);
        let iron = (-k_iron * w.age_years).exp();
        let verdict = if wood > 0.85 {
            "pristine: mast/rigging may stand"
        } else if wood > 0.5 {
            "hull largely intact"
        } else if wood > 0.15 {
            "partial hull, frames survive"
        } else if wood > 0.02 {
            "keel/fittings only"
        } else {
            "wood gone; cargo/ballast scatter"
        };
        WreckState {
            name: w.name, depth_m: w.depth_m, age_years: w.age_years,
            era: w.era, o2, h2s, temp, wood, iron, verdict,
        }
    }).collect()
}

/// Preservation vs depth for a 1,500-year wooden wreck (profile).
pub fn wood_profile(basin: &Column, age_years: f64) -> Vec<(f64, f64)> {
    basin.grid.z.iter().map(|&z| {
        let o2 = at(basin, &basin.o2, z);
        let h2s = at(basin, &basin.h2s, z);
        let temp = at(basin, &basin.temp, z);
        let q10 = 2.0f64.powf((temp - 9.0) / 10.0);
        let k = 0.055 * (o2 / (o2 + 8.0)) * q10 / (1.0 + h2s / 25.0)
            + 0.000012;
        (z, (-k * age_years).exp())
    }).collect()
}
