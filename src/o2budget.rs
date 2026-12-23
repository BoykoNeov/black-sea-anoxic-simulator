//! Basin oxygen budget (D61, redone in D75): one year of O2 sources and
//! sinks, booked around every operator of the time step. The terms add
//! up to the inventory change, and `closure_residual` proves it.
use crate::model::{inventory, Budget, Model};
use crate::config::Params;

#[derive(Debug, Clone, Copy)]
pub struct O2Budget {
    /// Basin O2 inventory at the start and end of the year, mol/m2.
    pub inventory_start: f64,
    pub inventory_end: f64,
    pub delta: f64,
    /// Yearly change by process, mol/m2/yr.
    pub terms: Budget,
    pub closure_residual: f64,
    pub chemocline_m: f64,
    pub shelf_o2: f64,
}

pub fn run(years_spin: f64) -> O2Budget {
    let mut m = Model::new(Params::default());
    m.run_years(years_spin);
    let start = inventory(&m.basin, &m.basin.o2);
    m.budgets = Some(Default::default());
    m.run_years(1.0);
    let end = inventory(&m.basin, &m.basin.o2);
    let terms = m.budgets.take().unwrap().0;
    m.advance_to_september();
    let d = crate::diagnostics::Diagnostics::of(&m);
    O2Budget {
        inventory_start: start, inventory_end: end, delta: end - start, terms,
        closure_residual: end - start - terms.total(),
        chemocline_m: d.chemocline_m, shelf_o2: d.shelf_bottom_o2,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn budget_closes_and_signs_make_sense() {
        let b = super::run(10.0);
        assert!(b.closure_residual.abs() < 1e-6, "residual {}", b.closure_residual);
        // The rim supplies O2 and biology consumes it. (The plume term is
        // near zero: it moves O2 down and loses some on the slope.)
        assert!(b.terms.lateral > 0.0 && b.terms.biology < 0.0);
        assert!(b.terms.mixing.abs() < 1e-6, "mixing only moves O2 around");
    }
}
