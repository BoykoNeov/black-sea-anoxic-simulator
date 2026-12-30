//! The coupled model: operator-split time stepping.
//! Order per step: surface forcing -> Bosphorus plume -> heave -> Rim exchange
//! -> implicit vertical diffusion -> convective adjustment ->
//! biogeochemistry. Default dt = 2 days.

use crate::biogeochem;
use crate::config::{timeline_params, Forcing, Params, TimelinePath, Uncertain};
use crate::physics;
use crate::state::{Column, ColumnKind};

/// Basin column inventory change by process, mol/m2, accumulated since
/// the budget was switched on. Taken around each operator of the time
/// step, so the terms add up to the inventory change exactly.
#[derive(Debug, Clone, Copy, Default)]
pub struct Budget {
    pub air_sea: f64,
    pub plume: f64,
    pub lateral: f64,
    pub mixing: f64,
    pub biology: f64,
}

impl Budget {
    pub fn total(&self) -> f64 {
        self.air_sea + self.plume + self.lateral + self.mixing + self.biology
    }
}

/// Column inventory of a tracer, mol/m2 (umol/kg x m / 1000).
pub fn inventory(col: &Column, field: &[f64]) -> f64 {
    field.iter().zip(&col.grid.dz).map(|(c, h)| c * h / 1000.0).sum()
}

pub struct Model {
    pub basin: Column,
    pub shelf: Column,
    /// Bulgarian coast (Varna/Burgas), 0-44 m.
    pub coast: Column,
    /// Varna Lake + Kamchia coupled boxes.
    pub coastal: crate::coastal::CoastalBoxes,
    pub params: Params,
    /// Years since start (fractional; 0 = 1 January of year 0).
    pub year: f64,
    /// If set, forcing follows the 1950-2100 timeline; `year` is then
    /// years since 1950.
    pub timeline: Option<TimelinePath>,
    /// Ensemble parameter perturbation (identity = deterministic).
    pub uncertain: Uncertain,
    /// Paleo ensembles perturb forcing relatively (see
    /// Uncertain::apply_relative); default false = absolute.
    pub uncertain_relative: bool,
    /// Column-parallel stepping (paleo dt). Ensemble members set
    /// this false: member-level parallelism already saturates
    /// cores, nested spawning only adds overhead.
    pub parallel_columns: bool,
    pub dt: f64,
    /// Basin export production last step, umol C/m2/yr (sapropel proxy).
    pub export_basin: f64,
    /// Interannual variability amplitude (0 = deterministic, default).
    /// Stochastic winter severity + Danube discharge years, seeded.
    pub variability: f64,
    rng_state: u64,
    /// (danube_factor, mixing_factor, winter_temp_offset) this year.
    year_factors: (f64, f64, f64),
    factors_year: i64,
    /// Episodic storm/cold-air-outbreak events (D53):
    /// (start_year, duration_years, intensity 0-2). Empty =
    /// deterministic baseline, bit-identical.
    pub events: Vec<(f64, f64, f64)>,
    /// (O2, DIC) process budgets of the basin column; None = off.
    pub budgets: Option<(Budget, Budget)>,
}

/// Years under constant 1950 forcing before the timeline starts. After 30
/// the oxygen limit was still sinking, which hid 14 m of its later rise.
const TIMELINE_SPIN_UP: f64 = 100.0;

impl Model {
    pub fn new(params: Params) -> Self {
        Model {
            basin: Column::basin_modern(),
            shelf: Column::shelf(),
            coast: Column::coast(),
            coastal: crate::coastal::CoastalBoxes::default(),
            params,
            year: 0.0,
            timeline: None,
            uncertain: Uncertain::default(),
            uncertain_relative: false,
            parallel_columns: true,
            dt: 2.0 / 365.25,
            export_basin: 0.0,
            variability: 0.0,
            rng_state: 0x1234_5678_9abc_def0,
            year_factors: (1.0, 1.0, 0.0),
            factors_year: -1,
            events: Vec::new(),
            budgets: None,
        }
    }

    pub fn timeline(path: TimelinePath, rim: f64) -> Self {
        let mut m = Model::new(timeline_params(path, 1950.0, rim));
        // Settle under 1950 forcing first, so that the opening years
        // show the history and not the choice of starting profile.
        m.basin = Column::basin_1950();
        let dt = std::mem::replace(&mut m.dt, 5.0 / 365.25);
        m.run_years(TIMELINE_SPIN_UP);
        m.dt = dt;
        m.year = 0.0;
        m.timeline = Some(path);
        m
    }

    pub fn set_variability(&mut self, amplitude: f64, seed: u64) {
        self.variability = amplitude;
        self.rng_state = seed ^ 0x9E37_79B9_7F4A_7C15;
        self.factors_year = -1;
    }

    fn next_unit(&mut self) -> f64 {
        // SplitMix64, same family as the ensemble sampler.
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_unit().max(1e-12);
        let u2 = self.next_unit();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    pub fn calendar_year(&self) -> f64 {
        if self.timeline.is_some() { 1950.0 + self.year } else { self.year }
    }

    pub fn step(&mut self) {
        if let Some(path) = self.timeline {
            self.params = timeline_params(path, self.calendar_year(), self.params.rim);
        }
        let mut p = if self.uncertain_relative {
            self.uncertain.apply_relative(self.params)
        } else {
            self.uncertain.apply(self.params)
        };
        if self.timeline.is_some() {
            self.uncertain.apply_future(&mut p, &self.params, self.calendar_year());
        }
        // Interannual variability: redraw year factors each January.
        // Danube discharge lognormal (sigma 0.35), winter severity
        // drives mixing and a winter temperature offset. Amplitude 0
        // leaves every existing result bit-identical.
        if self.variability > 0.0 {
            let yr = self.year.floor() as i64;
            if yr != self.factors_year {
                self.factors_year = yr;
                let a = self.variability;
                let danube = (0.35 * a * self.next_normal()).exp();
                let winter = self.next_normal();
                self.year_factors = (
                    danube,
                    (1.0 + 0.30 * a * winter).clamp(0.35, 2.2),
                    -1.3 * a * winter,
                );
            }
            let (danube, mixing_f, winter_dt) = self.year_factors;
            p.nutrient *= danube.powf(0.7);
            p.mixing *= mixing_f;
            let frac = self.year.rem_euclid(1.0);
            if frac < 0.25 || frac > 0.85 {
                p.warming += winter_dt;
            }
        }
        // Storm / cold-air outbreak events: during an event the
        // surface cools hard and wind mixing multiplies; the
        // envelope is triangular over the event duration.
        for &(start, dur, inten) in &self.events {
            let t = self.year - start;
            if t >= 0.0 && t < dur {
                let env = 1.0 - (2.0 * t / dur - 1.0).abs();
                p.warming -= 4.5 * inten * env;
                p.mixing *= 1.0 + 1.6 * inten * env;
            }
        }
        let frac = self.year.rem_euclid(1.0);
        // A recorded winter also sets how cold the surface gets. The warming
        // offset is added to it, so take the winter before that offset.
        let sst_offset = match self.params.cold_formed {
            Some(formed) if frac < 0.25 || frac > 0.85 =>
                p.warming - self.params.warming + physics::winter_offset(formed),
            _ => p.warming,
        };
        let f = Forcing::at(self.year, sst_offset);
        let dt = self.dt;
        let mut last = self.budgets.map(|_| self.o2_dic());

        physics::surface_forcing(&mut self.basin, &f, &p, dt, ColumnKind::Basin);
        physics::surface_forcing(&mut self.shelf, &f, &p, dt, ColumnKind::Shelf);
        physics::surface_forcing(&mut self.coast, &f, &p, dt, ColumnKind::Coast);
        self.book(&mut last, |b| &mut b.air_sea);
        physics::bosphorus_plume(&mut self.basin, &p, dt);
        self.book(&mut last, |b| &mut b.plume);
        physics::heave(&mut self.basin, &p, dt);
        crate::section::respiration_follows_record(&mut self.basin, &p);
        physics::rim_exchange(&mut self.shelf, &mut self.basin, &p, dt);
        physics::exchange_columns(&mut self.coast, &mut self.basin, &p, dt, 0.05, 0.55);
        self.coastal.step(&mut self.coast, &f, &p, dt);
        self.book(&mut last, |b| &mut b.lateral);

        // Diffusion + convection: paleo (large dt) in parallel,
        // main thread takes the basin (longest pole).
        if dt >= 20.0 / 365.25 && self.parallel_columns && crate::par::threads() > 1 {
            let (basin, shelf, coast) =
                (&mut self.basin, &mut self.shelf, &mut self.coast);
            std::thread::scope(|sc| {
                sc.spawn(|| {
                    let kz = physics::kz_interfaces(shelf, &f, &p, ColumnKind::Shelf);
                    physics::diffuse_all(shelf, &kz, dt);
                    physics::convective_adjustment(shelf);
                });
                sc.spawn(|| {
                    let kz = physics::kz_interfaces(coast, &f, &p, ColumnKind::Coast);
                    physics::diffuse_all(coast, &kz, dt);
                    physics::convective_adjustment(coast);
                });
                let kz = physics::kz_interfaces(basin, &f, &p, ColumnKind::Basin);
                physics::diffuse_all(basin, &kz, dt);
                physics::convective_adjustment(basin);
            });
        } else {
            let kz = physics::kz_interfaces(&self.basin, &f, &p, ColumnKind::Basin);
            physics::diffuse_all(&mut self.basin, &kz, dt);
            let kz = physics::kz_interfaces(&self.shelf, &f, &p, ColumnKind::Shelf);
            physics::diffuse_all(&mut self.shelf, &kz, dt);
            let kz = physics::kz_interfaces(&self.coast, &f, &p, ColumnKind::Coast);
            physics::diffuse_all(&mut self.coast, &kz, dt);
            physics::convective_adjustment(&mut self.basin);
            physics::convective_adjustment(&mut self.shelf);
            physics::convective_adjustment(&mut self.coast);
        }

        self.book(&mut last, |b| &mut b.mixing);

        // Biogeochemistry subcycles at <=5-day steps: its explicit
        // nutrient caps are dt-sensitive, unlike implicit diffusion.
        // This keeps large-dt (paleo) runs faithful to dt=2d results.
        let sub = ((dt / (5.0 / 365.25)).ceil() as usize).max(1);
        let sdt = dt / sub as f64;
        // Paleo (large dt): columns in parallel, bit-identical.
        // Small dt: thread spawn would dominate, stay sequential.
        if dt >= 20.0 / 365.25 && self.parallel_columns && crate::par::threads() > 1 {
            let (basin, shelf, coast) =
                (&mut self.basin, &mut self.shelf, &mut self.coast);
            let export = std::thread::scope(|sc| {
                sc.spawn(|| {
                    for _ in 0..sub {
                        biogeochem::step(shelf, &f, &p, sdt, ColumnKind::Shelf);
                    }
                });
                sc.spawn(|| {
                    for _ in 0..sub {
                        biogeochem::step(coast, &f, &p, sdt, ColumnKind::Coast);
                    }
                });
                let mut e = 0.0;
                for _ in 0..sub {
                    e = biogeochem::step(basin, &f, &p, sdt, ColumnKind::Basin);
                }
                e
            });
            self.export_basin = export;
        } else {
            for _ in 0..sub {
                self.export_basin = biogeochem::step(&mut self.basin, &f, &p, sdt, ColumnKind::Basin);
                biogeochem::step(&mut self.shelf, &f, &p, sdt, ColumnKind::Shelf);
                biogeochem::step(&mut self.coast, &f, &p, sdt, ColumnKind::Coast);
            }
        }

        self.book(&mut last, |b| &mut b.biology);
        self.year += dt;
    }

    fn o2_dic(&self) -> (f64, f64) {
        (inventory(&self.basin, &self.basin.o2), inventory(&self.basin, &self.basin.dic))
    }

    /// Credit the inventory change since `last` to one budget term.
    fn book(&mut self, last: &mut Option<(f64, f64)>, term: fn(&mut Budget) -> &mut f64) {
        let Some(before) = *last else { return };
        let now = self.o2_dic();
        if let Some((o2, dic)) = &mut self.budgets {
            *term(o2) += now.0 - before.0;
            *term(dic) += now.1 - before.1;
        }
        *last = Some(now);
    }

    /// Run on to the next early September (year fraction 0.70), when
    /// all headline diagnostics are taken.
    pub fn advance_to_september(&mut self) {
        let frac = self.year.rem_euclid(1.0);
        self.run_years(if frac < 0.70 { 0.70 - frac } else { 1.70 - frac });
    }

    pub fn run_years(&mut self, years: f64) {
        let target = self.year + years;
        while self.year < target - 1e-12 {
            self.step();
        }
    }

    /// Run until a calendar year (timeline mode) or elapsed year.
    pub fn run_until(&mut self, calendar_year: f64) {
        let target = if self.timeline.is_some() { calendar_year - 1950.0 } else { calendar_year };
        while self.year < target - 1e-12 {
            self.step();
        }
    }
}
