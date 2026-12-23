//! Basin carbon budget (D69, redone in D75): one year of DIC sources and
//! sinks, booked around every operator of the time step.
use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::{inventory, Budget, Model};

#[derive(Debug, Clone, Copy)]
pub struct CarbonBudget {
    /// Basin DIC inventory, mol/m2.
    pub dic_start: f64,
    pub dic_end: f64,
    pub delta: f64,
    /// Yearly change by process, mol/m2/yr (air_sea > 0 = uptake).
    pub terms: Budget,
    /// Mean carbon export below the euphotic zone, mol/m2/yr.
    pub export: f64,
    pub surface_ph: f64,
    pub surface_pco2: f64,
    pub omega: f64,
}

pub fn run() -> CarbonBudget {
    let mut m = Model::new(Params::default());
    m.run_years(60.0);
    let start = inventory(&m.basin, &m.basin.dic);
    m.budgets = Some(Default::default());
    let (mut export, t0) = (0.0, m.year);
    while m.year < t0 + 1.0 - 1e-9 {
        m.step();
        export += m.export_basin * m.dt / 1000.0; // mmol -> mol
    }
    let end = inventory(&m.basin, &m.basin.dic);
    let terms = m.budgets.take().unwrap().1;
    m.advance_to_september();
    let d = Diagnostics::of(&m);
    CarbonBudget {
        dic_start: start, dic_end: end, delta: end - start, terms, export,
        surface_ph: d.surface_ph, surface_pco2: d.surface_pco2,
        omega: d.omega_arag_surface,
    }
}
