//! Bulgarian coastal boxes: Varna Lake + Kamchia river.
//!
//! Varna Lake is a brackish lagoon (S ~5-12) connected to Varna Bay
//! by navigation canals; it receives wastewater and agricultural
//! load, stratifies in summer, and exports nutrient-rich water to
//! the coast especially in late summer/autumn. Modelled as a
//! well-mixed box with its own NO3/PO4/salinity/O2 state, seasonal
//! exchange with the coast column, and internal recycling.
//!
//! Kamchia is the largest Bulgarian Black Sea river: spring flood
//! pulse routed through a catchment storage reservoir (lag +
//! smoothing), delivering DIN/DIP/silica to the coast column.

use crate::config::{Forcing, Params};
use crate::state::Column;

#[derive(Clone)]
pub struct CoastalBoxes {
    // Varna Lake state (umol/kg, PSU).
    pub lake_no3: f64,
    pub lake_po4: f64,
    pub lake_sal: f64,
    pub lake_o2: f64,
    // Kamchia catchment storage (relative units).
    pub kamchia_storage: f64,
    /// Last exchange flux to coast (umol N/m2/yr), for diagnostics.
    pub lake_export_n: f64,
    pub kamchia_export_n: f64,
}

impl Default for CoastalBoxes {
    fn default() -> Self {
        CoastalBoxes {
            lake_no3: 28.0,
            lake_po4: 3.2,
            lake_sal: 8.0,
            lake_o2: 180.0,
            kamchia_storage: 1.0,
            lake_export_n: 0.0,
            kamchia_export_n: 0.0,
        }
    }
}

impl CoastalBoxes {
    /// Step boxes and exchange with the coast column surface.
    pub fn step(&mut self, coast: &mut Column, f: &Forcing, p: &Params, dt: f64) {
        let load = p.nutrient;
        // --- Varna Lake ---
        // Inputs: wastewater (summer tourism peak) + agriculture
        // (spring). Internal recycling keeps lake DIN high.
        let input_n = (55.0 * (0.55 + 0.9 * f.summer) + 30.0 * f.bloom) * load;
        let input_p = input_n / 10.0;
        // Exchange with coast: canal flow, strongest late summer
        // (decay season) when lake level/outflow peaks.
        let exchange = 0.55 + 1.15 * f.decay; // /yr
        let dz0 = coast.grid.dz[0];
        // Flux coast receives (lake -> coast), scaled by relative
        // volumes (lake small vs coast surface layer).
        let vol_ratio = 0.16;
        let flux_n = exchange * (self.lake_no3 - coast.no3[0]) * vol_ratio;
        let flux_p = exchange * (self.lake_po4 - coast.po4[0]) * vol_ratio;
        coast.no3[0] += dt * flux_n * 10.0 / dz0;
        coast.po4[0] += dt * flux_p * 10.0 / dz0;
        coast.sal[0] += dt * exchange * (self.lake_sal - coast.sal[0])
            * vol_ratio * 0.35;
        self.lake_export_n = flux_n * 10.0;
        // Lake state update: inputs, exchange loss, denitrification
        // + burial sink, salinity relaxation toward brackish mix of
        // river (S~0.5) and sea inflow.
        self.lake_no3 += dt * (input_n * 0.55
            - exchange * (self.lake_no3 - coast.no3[0])
            - 0.35 * self.lake_no3);
        self.lake_po4 += dt * (input_p * 0.55
            - exchange * (self.lake_po4 - coast.po4[0])
            - 0.22 * self.lake_po4);
        self.lake_no3 = self.lake_no3.clamp(0.0, 160.0);
        self.lake_po4 = self.lake_po4.clamp(0.0, 24.0);
        let sal_target = 4.5 + 5.5 * f.summer + 2.0 * f.decay;
        self.lake_sal += dt * 1.4 * (sal_target - self.lake_sal);
        // Lake oxygen: summer stratification + respiration drawdown,
        // winter reaeration.
        let o2_target = 285.0 - 150.0 * f.summer
            - 40.0 * (self.lake_no3 / 60.0).min(1.0);
        self.lake_o2 += dt * 2.2 * (o2_target - self.lake_o2);
        self.lake_o2 = self.lake_o2.clamp(5.0, 320.0);

        // --- Kamchia river ---
        // Catchment storage: spring flood fills, release lags by
        // ~1-2 months, smoothing the pulse delivered to the coast.
        let inflow = 0.35 + 2.4 * f.bloom + 0.5 * f.winter;
        let release = 3.2 * self.kamchia_storage;
        self.kamchia_storage += dt * (inflow - release);
        self.kamchia_storage = self.kamchia_storage.clamp(0.05, 4.0);
        let kam_n = 13.0 * release * load;
        coast.no3[0] += dt * kam_n / dz0;
        coast.po4[0] += dt * kam_n / dz0 / 9.0;
        coast.si[0] += dt * kam_n * 1.8 / dz0;
        self.kamchia_export_n = kam_n;
    }
}
