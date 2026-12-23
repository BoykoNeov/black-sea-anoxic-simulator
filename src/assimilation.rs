//! Data assimilation by Newtonian nudging toward the composite
//! observed profile (observed.rs).
//!
//! The basin column is relaxed toward observed T/S/O2/H2S with
//! timescale tau (days). This is the simplest form of DA — no
//! covariance, no adjoint — but it demonstrates the workflow:
//! free-run RMSE vs assimilated RMSE, and how hard the nudging has
//! to push (a diagnostic of model bias). Research-grade DA
//! (ensemble Kalman, 4D-Var) is out of scope; see D32.

use crate::config::Params;
use crate::model::Model;
use crate::observed::{rmse, OBSERVED};

/// Depth reached by the seasonal cycle, m.
const SEASONAL_LAYER_M: f64 = 60.0;

pub struct AssimResult {
    pub free_rmse: Vec<(&'static str, f64)>,
    pub assim_rmse: Vec<(&'static str, f64)>,
    /// Mean absolute nudging increment per year (O2, umol/kg/yr):
    /// how hard DA must push against model physics.
    pub mean_o2_increment: f64,
}

pub fn run_assimilation(years: f64, tau_days: f64) -> AssimResult {
    // Free run.
    let mut free = Model::new(Params::default());
    free.run_years(years);
    free.advance_to_september();
    let report = |m: &Model| -> Vec<(&'static str, f64)> {
        let z = &m.basin.grid.z;
        vec![("temp", rmse(z, &m.basin.temp, 1)),
             ("sal", rmse(z, &m.basin.sal, 2)),
             ("o2", rmse(z, &m.basin.o2, 3)),
             ("h2s", rmse(z, &m.basin.h2s, 4))]
    };
    let free_rmse = report(&free);

    // Nudged run: step manually so nudging applies each step.
    let mut m = Model::new(Params::default());
    let tau = (tau_days / 365.25).max(1.0 / 365.25);
    let steps = ((years + 0.70 + m.dt) / m.dt) as usize;
    let mut incr_sum = 0.0;
    let mut incr_n = 0usize;
    for _ in 0..steps {
        m.step();
        let k = 1.0 - (-m.dt / tau).exp();
        // The composite is a late-summer profile, so the seasonal upper
        // layer is left to the model; only the water below is nudged.
        for obs in OBSERVED.iter().filter(|o| o.0 >= SEASONAL_LAYER_M) {
            let i = m.basin.grid.index_at(obs.0);
            let push = k * (obs.3 - m.basin.o2[i]);
            incr_sum += push.abs() / m.dt;
            incr_n += 1;
            m.basin.temp[i] += k * (obs.1 - m.basin.temp[i]);
            m.basin.sal[i] += k * (obs.2 - m.basin.sal[i]);
            m.basin.o2[i] += push;
            m.basin.h2s[i] += k * (obs.4 - m.basin.h2s[i]);
        }
    }
    AssimResult {
        free_rmse,
        assim_rmse: report(&m),
        mean_o2_increment: incr_sum / incr_n.max(1) as f64,
    }
}
