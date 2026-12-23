//! Diagnostics: chemocline, suboxic layer, inventories, CIL, hypoxia,
//! and shipwreck preservation under current conditions.

use crate::grid::basin_area_fraction;
use crate::model::Model;

#[derive(Debug, Clone, Copy)]
pub struct Diagnostics {
    pub calendar_year: f64,
    /// First depth where O2 < 5 and H2S > 5 umol/kg.
    pub chemocline_m: f64,
    /// Thickness of the suboxic layer (O2 < 10, H2S < 5).
    pub suboxic_thickness_m: f64,
    /// Deepest depth with O2 > 60 (fish habitat).
    pub fish_habitat_m: f64,
    pub anoxic_volume_fraction: f64,
    pub bottom_h2s: f64,
    pub o2_at_100m: f64,
    pub o2_at_150m: f64,
    pub h2s_at_200m: f64,
    pub cil_core_temp: f64,
    pub cil_core_depth_m: f64,
    pub shelf_bottom_o2: f64,
    /// Bulgarian coast bottom O2, umol/kg.
    pub coast_bottom_o2: f64,
    /// Anchovy relative index 0-1 (Mnemiopsis + hypoxia pressure).
    pub anchovy_index: f64,
    pub surface_temp: f64,
    pub deep_temp: f64,
    pub deep_sal: f64,
    pub surface_ph: f64,
    pub deep_ph: f64,
    pub surface_pco2: f64, // uatm
    pub omega_arag_surface: f64,
    pub deep_dic: f64,     // umol/kg
    pub deep_alk: f64,     // umol/kg
    pub deep_mn2: f64,     // umol/kg
    pub mno2_peak: f64,    // umol/kg
    pub mno2_peak_depth: f64,
    pub deep_fe2: f64,     // umol/kg
    pub deep_ch4: f64,     // umol/kg
    pub s0_peak: f64,      // umol/kg
    pub lake_no3: f64,     // Varna Lake DIN, umol/kg
    pub lake_o2: f64,      // Varna Lake O2, umol/kg
}

impl Diagnostics {
    pub fn of(m: &Model) -> Self {
        let b = &m.basin;
        let mut fish = 0.0;
        let (mut anox_vol, mut tot_vol) = (0.0, 0.0);
        for i in 0..b.grid.n() {
            let z = b.grid.z[i];
            if b.o2[i] > 60.0 { fish = z; }
            let vol = basin_area_fraction(z) * b.grid.dz[i];
            tot_vol += vol;
            if b.o2[i] < 5.0 { anox_vol += vol; }
        }
        // Cold Intermediate Layer: temperature minimum between 30-150 m.
        let (mut cil_t, mut cil_z) = (f64::MAX, 0.0);
        for i in 0..b.grid.n() {
            let z = b.grid.z[i];
            if (30.0..=150.0).contains(&z) && b.temp[i] < cil_t {
                cil_t = b.temp[i];
                cil_z = z;
            }
        }
        let last = b.grid.n() - 1;
        let surf = crate::carbonate::solve(b.dic[0], b.alk[0], b.temp[0],
                                           b.sal[0], b.h2s[0], b.nh4[0]);
        let deep = crate::carbonate::solve(b.dic[last], b.alk[last],
                                           b.temp[last], b.sal[last],
                                           b.h2s[last], b.nh4[last]);
        let (mut mno2_peak, mut mno2_peak_depth) = (0.0, 0.0);
        for i in 0..b.grid.n() {
            if b.mno2[i] > mno2_peak {
                mno2_peak = b.mno2[i];
                mno2_peak_depth = b.grid.z[i];
            }
        }
        Diagnostics {
            calendar_year: m.calendar_year(),
            chemocline_m: chemocline(&b.grid, &b.o2, &b.h2s),
            suboxic_thickness_m: suboxic_thickness(&b.grid, &b.o2, &b.h2s),
            fish_habitat_m: fish,
            anoxic_volume_fraction: anox_vol / tot_vol,
            bottom_h2s: b.h2s[last],
            o2_at_100m: b.grid.interp(&b.o2, 100.0),
            o2_at_150m: b.grid.interp(&b.o2, 150.0),
            h2s_at_200m: b.grid.interp(&b.h2s, 200.0),
            cil_core_temp: cil_t,
            cil_core_depth_m: cil_z,
            shelf_bottom_o2: *m.shelf.o2.last().unwrap(),
            coast_bottom_o2: *m.coast.o2.last().unwrap(),
            // Anchovy follow zooplankton food + shelf oxygen.
            anchovy_index: ((m.shelf.zoo[0] / (m.shelf.zoo[0] + 0.8))
                * (0.35 + 0.65 * (*m.shelf.o2.last().unwrap() / 150.0).min(1.0))
                / 0.62).min(1.0),
            surface_temp: b.temp[0],
            deep_temp: b.temp[last],
            deep_sal: b.sal[last],
            surface_ph: surf.ph,
            deep_ph: deep.ph,
            surface_pco2: surf.pco2_uatm,
            omega_arag_surface: surf.omega_aragonite,
            deep_dic: b.dic[last],
            deep_alk: b.alk[last],
            deep_mn2: b.mn2[last],
            mno2_peak,
            mno2_peak_depth,
            deep_fe2: b.fe2[last],
            deep_ch4: b.ch4[last],
            s0_peak: b.s0.iter().cloned().fold(0.0, f64::max),
            lake_no3: m.coastal.lake_no3,
            lake_o2: m.coastal.lake_o2,
        }
    }

    pub fn print(&self, label: &str) {
        println!("{label}");
        println!("  year                {:.1}", self.calendar_year);
        println!("  chemocline          {:.0} m", self.chemocline_m);
        println!("  suboxic thickness   {:.0} m", self.suboxic_thickness_m);
        println!("  fish habitat        0-{:.0} m", self.fish_habitat_m);
        println!("  anoxic volume       {:.0}%", 100.0 * self.anoxic_volume_fraction);
        println!("  O2 @100m / @150m    {:.0} / {:.0} umol/kg", self.o2_at_100m, self.o2_at_150m);
        println!("  H2S @200m / bottom  {:.0} / {:.0} umol/kg", self.h2s_at_200m, self.bottom_h2s);
        println!("  CIL core            {:.1} C at {:.0} m", self.cil_core_temp, self.cil_core_depth_m);
        println!("  shelf bottom O2     {:.0} umol/kg", self.shelf_bottom_o2);
        println!("  coast bottom O2     {:.0} umol/kg (Varna/Burgas), anchovy index {:.2}",
                 self.coast_bottom_o2, self.anchovy_index);
        println!("  Varna Lake          DIN {:.0} umol/kg, O2 {:.0} umol/kg",
                 self.lake_no3, self.lake_o2);
        println!("  surface / deep T    {:.1} / {:.1} C, deep S {:.2}",
                 self.surface_temp, self.deep_temp, self.deep_sal);
        println!("  pH surface / deep   {:.2} / {:.2}, surface pCO2 {:.0} uatm, Omega_arag {:.2}",
                 self.surface_ph, self.deep_ph, self.surface_pco2, self.omega_arag_surface);
        println!("  deep DIC / alkalinity {:.0} / {:.0} umol/kg", self.deep_dic, self.deep_alk);
        println!("  deep Mn2+ {:.1} umol/kg, MnO2 peak {:.3} umol/kg at {:.0} m, deep Fe2+ {:.2} umol/kg",
                 self.deep_mn2, self.mno2_peak, self.mno2_peak_depth, self.deep_fe2);
    }
}

/// Shallowest depth where O2 < 5 and H2S > 5 umol/kg, interpolated
/// between cell centres; the bed if there is none.
pub fn chemocline(grid: &crate::grid::Grid, o2: &[f64], h2s: &[f64]) -> f64 {
    let Some(i) = (0..grid.n()).find(|&i| o2[i] < 5.0 && h2s[i] > 5.0) else {
        return grid.depth_max;
    };
    if i == 0 { return grid.z[0]; }
    let at = |v: &[f64]| if (v[i - 1] - 5.0) * (v[i] - 5.0) < 0.0 {
        grid.z[i - 1] + (5.0 - v[i - 1]) / (v[i] - v[i - 1]) * (grid.z[i] - grid.z[i - 1])
    } else { grid.z[i - 1] };
    at(o2).max(at(h2s))
}

/// Thickness of the layer with O2 < 10 and H2S < 5 umol/kg, both
/// crossings interpolated between cell centres.
pub fn suboxic_thickness(grid: &crate::grid::Grid, o2: &[f64], h2s: &[f64]) -> f64 {
    let crossing = |v: &[f64], level: f64, below: bool| {
        (0..grid.n()).find(|&i| (v[i] < level) == below).map(|i| {
            if i == 0 { return grid.z[0]; }
            let t = (level - v[i - 1]) / (v[i] - v[i - 1]);
            grid.z[i - 1] + t * (grid.z[i] - grid.z[i - 1])
        }).unwrap_or(grid.depth_max)
    };
    (crossing(h2s, 5.0, false) - crossing(o2, 10.0, true)).max(0.0)
}

/// Thickness (m) of the thickest stretch between two depths where the
/// density of neighbouring cells is the same, as convection leaves it.
pub fn largest_uniform_layer(col: &crate::state::Column, from_m: f64, to_m: f64) -> f64 {
    let (z, sigma) = (&col.grid.z, col.sigma());
    let (mut run, mut largest) = (0.0, 0.0f64);
    for i in 1..z.len() {
        if z[i - 1] < from_m || z[i] > to_m { continue; }
        run = if sigma[i] - sigma[i - 1] < 1e-5 { run + z[i] - z[i - 1] } else { 0.0 };
        largest = largest.max(run);
    }
    largest
}

/// Shipwreck preservation under the model's current conditions:
/// shipworm and aerobic microbes need oxygen, so wooden-hull decay
/// scales with O2 at wreck depth and nearly stops in anoxic water.
pub fn wreck_integrity(m: &Model, depth_m: f64, age_years: f64, iron: bool) -> f64 {
    let o2 = if depth_m < 80.0 {
        m.shelf.grid.interp(&m.shelf.o2, depth_m)
    } else {
        m.basin.grid.interp(&m.basin.o2, depth_m)
    };
    let k = if iron {
        0.0004 + 0.0022 * o2 / (o2 + 60.0)
    } else {
        0.000015 + 0.0045 * o2 / (o2 + 35.0)
    };
    (-k * age_years).exp()
}
