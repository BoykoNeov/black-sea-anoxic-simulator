//! Column state: temperature, salinity and biogeochemical tracers.

use crate::grid::Grid;

#[derive(Debug, Clone)]
pub struct Column {
    pub grid: Grid,
    pub temp: Vec<f64>, // degC
    pub sal: Vec<f64>,  // PSU
    pub o2: Vec<f64>,   // umol/kg
    pub h2s: Vec<f64>,  // umol/kg
    pub no3: Vec<f64>,  // umol/kg
    pub nh4: Vec<f64>,  // umol/kg
    pub po4: Vec<f64>,  // umol/kg
    pub mn2: Vec<f64>,  // dissolved Mn(II), umol/kg
    pub mno2: Vec<f64>, // particulate Mn(IV) oxide, umol/kg
    pub fe2: Vec<f64>,  // dissolved Fe(II), umol/kg
    pub feox: Vec<f64>, // particulate Fe(III) oxyhydroxide, umol/kg
    pub dic: Vec<f64>,  // dissolved inorganic carbon, umol/kg
    pub alk: Vec<f64>,  // total alkalinity, umol/kg
    pub s0: Vec<f64>,   // elemental sulfur / thiosulfate pool, umol/kg
    pub ch4: Vec<f64>,  // methane, umol/kg
    pub si: Vec<f64>,   // dissolved silica, umol/kg
    pub zoo: Vec<f64>,  // zooplankton biomass, mmol C/m3
    // Reactive sediment pools (mol/m2): organic carbon, iron-bound P,
    // iron sulfide (pyrite precursor). Diagenesis in biogeochem.
    pub sed_c: f64,
    pub sed_p: f64,
    pub sed_fes: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Basin,
    /// NW (Danube) shelf, 0-80 m.
    Shelf,
    /// Bulgarian coast (Varna/Burgas), 0-44 m.
    Coast,
}

impl ColumnKind {
    pub fn is_shelf_like(self) -> bool { self != ColumnKind::Basin }
}

fn logistic(z: f64, centre: f64, width: f64) -> f64 {
    1.0 / (1.0 + (-(z - centre) / width).exp())
}

impl Column {
    /// Basin initialised from an observed-style modern profile
    /// (January): CIL near 7.5 degC, deep water 9.0 degC / S 22.3,
    /// O2 gone below ~150 m, H2S to ~380 umol/kg, deep NH4 ~90,
    /// deep PO4 ~7, nitrate maximum in the suboxic layer.
    pub fn basin_modern() -> Self {
        let grid = Grid::basin();
        let n = grid.n();
        let mut c = Column {
            temp: vec![0.0; n], sal: vec![0.0; n], o2: vec![0.0; n],
            h2s: vec![0.0; n], no3: vec![0.0; n], nh4: vec![0.0; n],
            po4: vec![0.0; n], mn2: vec![0.0; n], mno2: vec![0.0; n],
            fe2: vec![0.0; n], feox: vec![0.0; n], dic: vec![0.0; n],
            alk: vec![0.0; n], s0: vec![0.0; n], ch4: vec![0.0; n],
            si: vec![0.0; n], zoo: vec![0.0; n],
            sed_c: 30.0, sed_p: 0.30, sed_fes: 5.0, grid,
        };
        for i in 0..n {
            let z = c.grid.z[i];
            c.temp[i] = 9.0 - 2.2 * (-((z - 70.0) / 55.0).powi(2)).exp()
                - 1.2 * (-z / 25.0).exp();
            // The abyss is slightly saltier than the water above it; a
            // uniform start would convect for centuries.
            c.sal[i] = 18.0 + 4.24 * logistic(z, 115.0, 38.0) + 0.06 * (z / 2000.0).min(1.0);
            c.o2[i] = 300.0 * (1.0 - logistic(z, 88.0, 17.0));
            c.h2s[i] = if z < 130.0 { 0.0 } else { 390.0 * (1.0 - (-(z - 130.0) / 620.0).exp()) };
            // Nutrients start on the observed composite. Excess surface
            // phosphate would feed a bloom that disturbs the redoxcline
            // for a century.
            c.no3[i] = crate::observed::at(z, 5);
            c.nh4[i] = crate::observed::at(z, 6);
            c.po4[i] = crate::observed::at(z, 7);
            // Mn/Fe shuttle: dissolved Mn(II) onset at the chemocline
            // rising to ~7 umol/kg deep; particulate MnO2 peak at the
            // redoxcline (~50 nmol/kg observed); Fe(II) smaller and
            // deeper, capped by FeS precipitation.
            c.mn2[i] = 7.0 * logistic(z, 150.0, 45.0);
            c.mno2[i] = 0.05 * (-((z - 105.0) / 35.0).powi(2)).exp();
            c.fe2[i] = 0.35 * logistic(z, 190.0, 60.0);
            c.feox[i] = 0.02 * (-((z - 115.0) / 35.0).powi(2)).exp();
            // Carbonate: surface DIC ~3000 / TA ~3300 (river-fed high
            // alkalinity), deep DIC ~4050 / TA ~4350 (Hiscock &
            // Millero 2006).
            c.dic[i] = 3000.0 + 1050.0 * logistic(z, 220.0, 130.0);
            c.alk[i] = 3300.0 + 1050.0 * logistic(z, 240.0, 140.0);
            c.s0[i] = 2.0 * (-((z - 140.0) / 45.0).powi(2)).exp();
            c.ch4[i] = 8.0 * logistic(z, 400.0, 300.0);
            c.si[i] = 4.0 + 85.0 * logistic(z, 250.0, 180.0);
            c.zoo[i] = if z < 60.0 { 0.6 } else { 0.0 };
        }
        c
    }

    /// ~1950 basin: the modern structure with a slightly smaller store
    /// of sulfide and ammonium. The redoxcline itself settles under 1950
    /// forcing during the spin-up; starting it deeper would leave a false
    /// trend that lasts beyond 2100.
    pub fn basin_1950() -> Self {
        let mut c = Self::basin_modern();
        for v in c.h2s.iter_mut().chain(c.nh4.iter_mut()) { *v *= 0.95; }
        c
    }

    /// NW shelf, 0-80 m: fresher, nutrient-rich, oxygenated in winter.
    pub fn shelf() -> Self {
        let grid = Grid::shelf();
        let n = grid.n();
        let mut c = Column {
            temp: vec![0.0; n], sal: vec![0.0; n], o2: vec![0.0; n],
            h2s: vec![0.0; n], no3: vec![0.0; n], nh4: vec![0.0; n],
            po4: vec![0.0; n], mn2: vec![0.0; n], mno2: vec![0.0; n],
            fe2: vec![0.0; n], feox: vec![0.0; n], dic: vec![0.0; n],
            alk: vec![0.0; n], s0: vec![0.0; n], ch4: vec![0.0; n],
            si: vec![0.0; n], zoo: vec![0.0; n],
            sed_c: 30.0, sed_p: 0.30, sed_fes: 5.0, grid,
        };
        for i in 0..n {
            let z = c.grid.z[i];
            c.temp[i] = 7.0 + 1.5 * logistic(z, 30.0, 12.0);
            c.sal[i] = 16.5 + 1.8 * logistic(z, 28.0, 10.0);
            c.o2[i] = 290.0 - 60.0 * logistic(z, 45.0, 18.0);
            c.no3[i] = 6.0 - 3.0 * logistic(z, 25.0, 12.0);
            c.nh4[i] = 1.0 + 3.0 * logistic(z, 55.0, 15.0);
            c.po4[i] = 0.5 + 0.8 * logistic(z, 55.0, 15.0);
            c.mn2[i] = 0.05 + 0.6 * logistic(z, 60.0, 15.0);
            c.mno2[i] = 0.02;
            c.fe2[i] = 0.01 + 0.08 * logistic(z, 65.0, 12.0);
            c.feox[i] = 0.03;
            c.dic[i] = 2980.0 + 120.0 * logistic(z, 45.0, 18.0);
            c.alk[i] = 3350.0 + 80.0 * logistic(z, 45.0, 18.0);
        }
        c
    }

    /// Early-Holocene freshwater lake basin (~10 ka BP): weakly
    /// stratified, oxygenated at depth, no sulfide, low nutrients.
    pub fn basin_lake() -> Self {
        let mut c = Self::basin_modern();
        for i in 0..c.grid.n() {
            let z = c.grid.z[i];
            c.temp[i] = 6.5 + 1.0 * logistic(z, 60.0, 40.0);
            c.sal[i] = 1.2 + 2.3 * logistic(z, 300.0, 250.0);
            c.o2[i] = 300.0 - 130.0 * logistic(z, 250.0, 200.0);
            c.h2s[i] = 0.0;
            c.no3[i] = 3.0 * (1.0 - logistic(z, 120.0, 60.0)) + 1.5;
            c.nh4[i] = 0.5 + 6.0 * logistic(z, 400.0, 300.0);
            c.po4[i] = 0.2 + 0.7 * logistic(z, 400.0, 300.0);
            c.mn2[i] = 0.05;
            c.mno2[i] = 0.01;
            c.fe2[i] = 0.01;
            c.feox[i] = 0.01;
            c.dic[i] = 1750.0 + 450.0 * logistic(z, 300.0, 250.0);
            c.alk[i] = 1950.0 + 500.0 * logistic(z, 300.0, 250.0);
            c.s0[i] = 0.0;
            c.ch4[i] = 0.5 * logistic(z, 500.0, 300.0);
            c.si[i] = 15.0 + 20.0 * logistic(z, 300.0, 200.0);
            c.zoo[i] = if z < 60.0 { 0.6 } else { 0.0 };
        }
        // Iron-bound phosphate of the glacial lake mud, mol/m2: about a
        // metre of sediment holding ~15 umol/g (total P ~18 umol/g,
        // Dijkstra et al. 2014). It feeds the deep store once the bed
        // turns sulfidic; rivers alone supply only a third of it.
        c.sed_c = 12.0; c.sed_p = 12.0; c.sed_fes = 0.5;
        c
    }

    /// Lake-phase shelf: fresh, oxygenated.
    pub fn shelf_lake() -> Self {
        let mut c = Self::shelf();
        for i in 0..c.grid.n() {
            let z = c.grid.z[i];
            c.sal[i] = 0.8 + 0.8 * logistic(z, 40.0, 20.0);
            c.o2[i] = 300.0 - 40.0 * logistic(z, 45.0, 18.0);
            c.h2s[i] = 0.0;
            c.dic[i] = 1700.0 + 100.0 * logistic(z, 45.0, 18.0);
            c.alk[i] = 1900.0 + 100.0 * logistic(z, 45.0, 18.0);
            c.mn2[i] = 0.05;
            c.fe2[i] = 0.01;
            c.s0[i] = 0.0;
            c.ch4[i] = 0.0;
            c.si[i] = 15.0;
        }
        c.sed_c = 15.0; c.sed_p = 0.15; c.sed_fes = 0.5;
        c
    }

    /// Bulgarian coast column: shallow, brackish, own river/wastewater
    /// nutrient sources (Kamchia, Varna/Burgas), warmer bottom water.
    pub fn coast() -> Self {
        let grid = Grid::coast();
        let n = grid.n();
        let mut c = Column {
            temp: vec![0.0; n], sal: vec![0.0; n], o2: vec![0.0; n],
            h2s: vec![0.0; n], no3: vec![0.0; n], nh4: vec![0.0; n],
            po4: vec![0.0; n], mn2: vec![0.0; n], mno2: vec![0.0; n],
            fe2: vec![0.0; n], feox: vec![0.0; n], dic: vec![0.0; n],
            alk: vec![0.0; n], s0: vec![0.0; n], ch4: vec![0.0; n],
            si: vec![0.0; n], zoo: vec![0.0; n],
            sed_c: 30.0, sed_p: 0.30, sed_fes: 5.0, grid,
        };
        for i in 0..n {
            let z = c.grid.z[i];
            c.temp[i] = 7.5 + 1.0 * logistic(z, 25.0, 10.0);
            c.sal[i] = 16.8 + 1.2 * logistic(z, 25.0, 10.0);
            c.o2[i] = 290.0 - 70.0 * logistic(z, 35.0, 12.0);
            c.no3[i] = 4.0 - 2.0 * logistic(z, 20.0, 10.0);
            c.nh4[i] = 0.8 + 2.5 * logistic(z, 35.0, 10.0);
            c.po4[i] = 0.4 + 0.6 * logistic(z, 35.0, 10.0);
            c.mn2[i] = 0.05 + 0.5 * logistic(z, 35.0, 10.0);
            c.mno2[i] = 0.02;
            c.fe2[i] = 0.01 + 0.06 * logistic(z, 38.0, 8.0);
            c.feox[i] = 0.03;
            c.dic[i] = 2970.0 + 90.0 * logistic(z, 30.0, 12.0);
            c.alk[i] = 3340.0 + 60.0 * logistic(z, 30.0, 12.0);
        }
        c
    }

    pub fn coast_lake() -> Self {
        let mut c = Self::coast();
        for i in 0..c.grid.n() {
            c.sal[i] = 1.0;
            c.o2[i] = 300.0;
            c.dic[i] = 1700.0;
            c.alk[i] = 1900.0;
            c.mn2[i] = 0.05;
            c.fe2[i] = 0.01;
            c.s0[i] = 0.0;
            c.ch4[i] = 0.0;
            c.si[i] = 15.0;
        }
        c.sed_c = 12.0; c.sed_p = 0.12; c.sed_fes = 0.5;
        c
    }

    /// Every tracer carried by the water, in a fixed order (T, S, O2,
    /// H2S, NO3, NH4, PO4, Mn2, MnO2, Fe2, FeOx, DIC, TA, S0, CH4, Si).
    /// Zooplankton swims, so mixing and advection leave it alone.
    pub fn fields_mut(&mut self) -> [&mut Vec<f64>; 16] { self.split_mut().1 }

    /// The grid together with `fields_mut`, for loops that need both.
    pub fn split_mut(&mut self) -> (&Grid, [&mut Vec<f64>; 16]) {
        (&self.grid,
         [&mut self.temp, &mut self.sal, &mut self.o2, &mut self.h2s,
          &mut self.no3, &mut self.nh4, &mut self.po4, &mut self.mn2,
          &mut self.mno2, &mut self.fe2, &mut self.feox, &mut self.dic,
          &mut self.alk, &mut self.s0, &mut self.ch4, &mut self.si])
    }

    pub fn sigma(&self) -> Vec<f64> {
        self.temp.iter().zip(&self.sal)
            .map(|(&t, &s)| crate::eos::sigma_theta(t, s)).collect()
    }
}
