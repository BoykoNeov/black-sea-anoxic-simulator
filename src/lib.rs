//! Black Sea anoxic-sea simulator (physics core).
//!
//! Two coupled 1-D columns — the shallow, Danube-fed NW shelf and the
//! 2,200 m deep basin — with seasonal forcing, density-dependent mixing,
//! an explicit nitrogen/phosphorus cycle, Martin-curve particle export,
//! redox chemistry (nitrification, denitrification/anammox, sulfate
//! reduction, sulfide oxidation), a Bosphorus inflow plume, sediment
//! fluxes, and Rim-Current/eddy exchange between the columns.
//!
//! Everything is std-only: no network, no external crates.

pub mod assimilation;
pub mod biogeochem;
pub mod carbonate;
pub mod coastal;
pub mod config;
pub mod diagnostics;
pub mod enkf;
pub mod ensemble;
pub mod eos;
pub mod grid;
pub mod grid2d;
#[cfg(not(target_arch = "wasm32"))]
pub mod gui;
pub mod history;
pub mod io;
pub mod model;
pub mod observed;
pub mod paleo;
pub mod physics;
pub mod ring;
pub mod section;
pub mod state;

pub use config::{Forcing, Params, Scenario, TimelinePath, Uncertain};
pub use diagnostics::Diagnostics;
pub use model::Model;
pub mod wasm;
pub mod wrecks;
pub mod emulator;
pub mod par;
pub mod places;
pub mod story;
pub mod game;
pub mod argo;
pub mod bosphorus;
pub mod foodweb;
pub mod sedcore;
pub mod events;
pub mod hysteresis;
pub mod scenario;
pub mod report;
pub mod agetracer;
pub mod methane;
pub mod floodtest;
pub mod alkalinity;
pub mod plume;
pub mod azov;
pub mod o2budget;
pub mod noctiluca;
pub mod sealevel;
pub mod particles;
pub mod coldevent;
pub mod sensitivity;
pub mod fisheries;
pub mod carbonbudget;
pub mod varna;
