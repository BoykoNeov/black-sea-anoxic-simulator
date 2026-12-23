//! Game mode: manage the sea 2025-2100 in 5-year turns.
//! Policy points per turn allocated to wastewater, fertiliser,
//! fishing limits, Mnemiopsis control. Warming is exogenous.
//! Seeded events. Score from model diagnostics.

use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;

pub struct Game {
    pub model: Model,
    pub year: i32,
    pub budget: f64,      // accumulated unspent points
    pub mnemiopsis: f64,  // 0-1 state
    pub score: f64,
    rng: u64,
    pub last_event: &'static str,
}

pub struct TurnResult {
    pub year: i32,
    pub shelf_o2: f64,
    pub coast_o2: f64,
    pub chemocline_m: f64,
    pub anchovy: f64,
    pub score: f64,
    pub budget: f64,
    pub event: &'static str,
    pub finished: bool,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut m = Model::new(Params::default());
        m.run_years(30.0); // spin-up to modern-ish state
        m.advance_to_september(); // every turn ends in September
        Game { model: m, year: 2025, budget: 0.0, mnemiopsis: 0.3,
               score: 0.0, rng: seed ^ 0x9E37_79B9_7F4A_7C15,
               last_event: "You take office." }
    }

    fn unit(&mut self) -> f64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// allocations each 0..=4, total budget 10 points/turn.
    pub fn turn(&mut self, wastewater: f64, fertiliser: f64,
                fishing: f64, mnemiopsis_ctl: f64) -> TurnResult {
        // Overspending is scaled back to what the treasury holds.
        let asked = [wastewater, fertiliser, fishing, mnemiopsis_ctl]
            .map(|v| if v.is_finite() { v.clamp(0.0, 4.0) } else { 0.0 });
        let wanted: f64 = asked.iter().sum();
        let available = (10.0 + self.budget).max(0.0);
        let scale = if wanted > available { available / wanted } else { 1.0 };
        let [ww, fe, fi, mc] = asked.map(|v| v * scale);
        self.budget += 10.0 - wanted * scale;

        // Seeded event.
        let roll = self.unit();
        let (event, nutrient_event, mixing_event) = if roll < 0.15 {
            ("Drought year: Danube flow low, nutrients concentrate.", 1.15, 1.0)
        } else if roll < 0.30 {
            ("Cold winter outbreak: deep convection ventilates.", 1.0, 1.3)
        } else if roll < 0.42 {
            ("Mnemiopsis bloom reported off Crimea.", 1.0, 1.0)
        } else if roll < 0.54 {
            ("EU grant: +4 budget points.", 1.0, 1.0)
        } else {
            ("Quiet five years.", 1.0, 1.0)
        };
        if roll >= 0.30 && roll < 0.42 { self.mnemiopsis = (self.mnemiopsis + 0.25).min(1.0); }
        if roll >= 0.42 && roll < 0.54 { self.budget += 4.0; }
        self.last_event = event;

        self.mnemiopsis = (self.mnemiopsis - 0.12 * mc + 0.03).clamp(0.0, 1.0);
        let nutrient = (1.05 * nutrient_event
            * (1.0 - 0.11 * ww - 0.09 * fe)).max(0.35);
        let warming = ((self.year - 2025) as f64 * 0.025).min(1.9);
        self.model.params.nutrient = nutrient;
        self.model.params.warming = warming;
        self.model.params.mixing = mixing_event;
        self.model.params.mnemiopsis = self.mnemiopsis;
        self.model.run_years(5.0);
        self.year += 5;

        let d = Diagnostics::of(&self.model);
        let anchovy = (d.anchovy_index * (0.7 + 0.12 * fi)).min(1.0);
        let turn_score = (d.shelf_bottom_o2 / 180.0).min(1.0) * 35.0
            + (d.coast_bottom_o2 / 220.0).min(1.0) * 20.0
            + anchovy * 30.0
            + ((d.chemocline_m - 90.0) / 60.0).clamp(0.0, 1.0) * 15.0;
        self.score += turn_score;
        TurnResult {
            year: self.year,
            shelf_o2: d.shelf_bottom_o2,
            coast_o2: d.coast_bottom_o2,
            chemocline_m: d.chemocline_m,
            anchovy,
            score: self.score,
            budget: self.budget,
            event,
            finished: self.year >= 2100,
        }
    }
}
