//! Place-based explorer: named real locations mapped to the
//! nearest model column with local depth/nutrient factor.

use crate::config::Params;
use crate::model::Model;
use crate::state::ColumnKind;

pub struct Place {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub depth_m: f64,
    pub kind: ColumnKind,
    pub nutrient_factor: f64,
    pub blurb: &'static str,
}

pub const PLACES: &[Place] = &[
    Place { name: "Danube delta", lat: 45.4, lon: 29.7, depth_m: 30.0,
        kind: ColumnKind::Shelf, nutrient_factor: 1.85,
        blurb: "River plume source; dead-zone heartland at peak load." },
    Place { name: "Odessa", lat: 46.4, lon: 30.7, depth_m: 40.0,
        kind: ColumnKind::Shelf, nutrient_factor: 1.4,
        blurb: "NW shelf, shallow and hypoxia-prone in summer." },
    Place { name: "Varna", lat: 43.2, lon: 27.9, depth_m: 44.0,
        kind: ColumnKind::Coast, nutrient_factor: 1.0,
        blurb: "Bulgarian coast column; Varna Lake + Kamchia nearby." },
    Place { name: "Burgas", lat: 42.5, lon: 27.5, depth_m: 40.0,
        kind: ColumnKind::Coast, nutrient_factor: 1.1,
        blurb: "Burgas Bay, shallow enclosed coast." },
    Place { name: "Bosphorus", lat: 41.2, lon: 29.1, depth_m: 60.0,
        kind: ColumnKind::Coast, nutrient_factor: 0.8,
        blurb: "Two-layer strait; salty inflow ventilates deep sea." },
    Place { name: "Sevastopol / Crimea", lat: 44.6, lon: 33.5, depth_m: 100.0,
        kind: ColumnKind::Basin, nutrient_factor: 0.9,
        blurb: "Crimean slope above the chemocline." },
    Place { name: "Sinop", lat: 42.0, lon: 35.2, depth_m: 325.0,
        kind: ColumnKind::Basin, nutrient_factor: 0.9,
        blurb: "Anatolian slope; Sinop D Byzantine wreck at 325 m." },
    Place { name: "Batumi / Caucasus", lat: 41.6, lon: 41.6, depth_m: 200.0,
        kind: ColumnKind::Basin, nutrient_factor: 1.0,
        blurb: "Steep eastern coast, narrow shelf." },
    Place { name: "Central basin", lat: 43.0, lon: 34.0, depth_m: 2200.0,
        kind: ColumnKind::Basin, nutrient_factor: 1.0,
        blurb: "Deep anoxic basin; H2S below ~150 m." },
];

pub struct PlaceResult {
    pub bottom_o2: f64,
    pub bottom_h2s: f64,
    pub o2_at_depth: f64,
    pub h2s_at_depth: f64,
    pub chemocline_m: f64,
    pub surface_temp: f64,
}

pub fn evaluate(idx: usize, base: &Params) -> PlaceResult {
    let place = &PLACES[idx.min(PLACES.len() - 1)];
    let mut params = base.clone();
    params.nutrient *= place.nutrient_factor;
    let mut m = Model::new(params);
    m.run_years(60.0);
    m.advance_to_september();
    let col = match place.kind {
        ColumnKind::Shelf => &m.shelf,
        ColumnKind::Coast => &m.coast,
        ColumnKind::Basin => &m.basin,
    };
    let d = crate::diagnostics::Diagnostics::of(&m);
    PlaceResult {
        // At the place's own bed, not the bed of the deep column.
        bottom_o2: col.grid.interp(&col.o2, place.depth_m),
        bottom_h2s: col.grid.interp(&col.h2s, place.depth_m),
        o2_at_depth: col.grid.interp(&col.o2, place.depth_m),
        h2s_at_depth: col.grid.interp(&col.h2s, place.depth_m),
        chemocline_m: d.chemocline_m,
        surface_temp: col.temp[0],
    }
}
