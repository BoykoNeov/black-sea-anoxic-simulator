//! 2-D vertical section (x-z): NW shelf -> Bulgarian coast ->
//! basin centre -> Bosphorus.
//!
//! Nine coupled columns along the transect, each with real
//! bathymetry, sharing the same physics/biogeochemistry as the
//! 3-column model. Coupling is lateral exchange at matching depths
//! plus prescribed Rim-Current advection along the section
//! (southward surface flow along the western boundary, weak deep
//! return). Danube nutrients enter at the NW node, the Bosphorus
//! plume at the southern nodes and cascades through the coupling.
//!
//! What this resolves that the column model parameterised: chemocline
//! depth varying along the section (observed H2S onset ~60 m deeper
//! in the SW), shelf-break front, plume descent along the slope,
//! and lateral ventilation as explicit transport.
//!
//! The 3-column Model is untouched; the section is a separate
//! configuration so existing results cannot regress.

use crate::biogeochem;
use crate::config::{Forcing, Params};
use crate::grid::Grid;
use crate::physics;
use crate::state::{Column, ColumnKind};

pub struct Node {
    pub name: &'static str,
    pub depth_m: f64,
    pub width_km: f64,
    pub kind: ColumnKind,
    pub col: Column,
}

pub const NODE_DEFS: &[(&str, f64, f64, ColumnKind)] = &[
    ("Danube shelf",     55.0,  80.0, ColumnKind::Shelf),
    ("NW shelf",         80.0, 120.0, ColumnKind::Shelf),
    ("Varna offshore",  120.0,  90.0, ColumnKind::Coast),
    ("W slope",         600.0, 110.0, ColumnKind::Basin),
    ("Basin centre",   2200.0, 220.0, ColumnKind::Basin),
    ("S basin",        1800.0, 180.0, ColumnKind::Basin),
    ("Anatolian slope", 500.0,  90.0, ColumnKind::Basin),
    ("Bosphorus appr.", 150.0,  60.0, ColumnKind::Basin),
    ("Bosphorus sill",   60.0,  40.0, ColumnKind::Basin),
];

fn init_column(depth: f64, kind: ColumnKind) -> Column {
    // Initialise from the modern basin/shelf profiles interpolated
    // onto the node grid.
    let basin = Column::basin_modern();
    let shelf = Column::shelf();
    let src = if kind.is_shelf_like() && depth <= 130.0 { &shelf } else { &basin };
    let grid = Grid::to_depth(depth);
    let n = grid.n();
    let pick = |f: &[f64]| -> Vec<f64> {
        grid.z.iter().map(|&z| src.grid.interp(f, z.min(src.grid.depth_max - 1.0))).collect()
    };
    Column {
        temp: pick(&src.temp), sal: pick(&src.sal), o2: pick(&src.o2),
        h2s: pick(&src.h2s), no3: pick(&src.no3), nh4: pick(&src.nh4),
        po4: pick(&src.po4), mn2: pick(&src.mn2), mno2: pick(&src.mno2),
        fe2: pick(&src.fe2), feox: pick(&src.feox), dic: pick(&src.dic),
        alk: pick(&src.alk),
        s0: pick(&src.s0), ch4: pick(&src.ch4),
        si: pick(&src.si), zoo: pick(&src.zoo),
        sed_c: src.sed_c, sed_p: src.sed_p, sed_fes: src.sed_fes, grid,
    }
}

pub struct Section {
    pub nodes: Vec<Node>,
    pub params: Params,
    pub year: f64,
    pub dt: f64,
}

impl Section {
    pub fn new(params: Params) -> Self {
        let nodes = NODE_DEFS.iter().map(|&(name, depth_m, width_km, kind)| {
            Node { name, depth_m, width_km, kind,
                   col: init_column(depth_m, kind) }
        }).collect();
        Section { nodes, params, year: 0.0, dt: 2.0 / 365.25 }
    }

    pub fn step(&mut self) {
        let p = self.params;
        let f = Forcing::at(self.year, p.warming);
        let dt = self.dt;
        const PLUME_ALL: [f64; 9] = [0.0, 0.0, 0.15, 0.5, 0.6, 0.8, 0.7, 1.0, 1.2];
        crate::par::par_for_each_indexed_mut(&mut self.nodes, |i, node| {
            let kind = node.kind;
            let col = &mut node.col;
            physics::surface_forcing(col, &f, &p, dt, kind);
            // Bosphorus plume enters in the south and spreads
            // basin-wide at depth, weakening northward.
            if PLUME_ALL[i] > 0.0 {
                let mut pp = p;
                pp.bosphorus *= PLUME_ALL[i];
                physics::bosphorus_plume(col, &pp, dt);
            }
            let kz = physics::kz_interfaces(col, &f, &p, kind);
            physics::diffuse_all(col, &kz, dt);
            physics::convective_adjustment(col);
        });
        self.lateral_exchange(dt);
        // NOTE: prescribed advection was removed after testing: a
        // uniform u(z) violates volume continuity where bathymetry
        // shallows, causing tracer pile-up at slope nodes. Lateral
        // exchange (diffusive, conservative) carries the Rim-Current
        // coupling; see D28.
        crate::par::par_for_each_mut(&mut self.nodes, |node| {
            biogeochem::step(&mut node.col, &f, &p, dt, node.kind);
            let c = &mut node.col;
            for v in c.sal.iter_mut() { *v = v.clamp(0.0, 40.0); }
            for v in c.o2.iter_mut() { *v = v.clamp(0.0, 650.0); }
            for v in c.h2s.iter_mut() { *v = v.clamp(0.0, 1200.0); }
        });
        self.year += dt;
    }

    /// Diffusive lateral exchange between neighbours at matching
    /// depths, volume-weighted by node widths.
    fn lateral_exchange(&mut self, dt: f64) {
        let rim = self.params.rim;
        for i in 0..self.nodes.len() - 1 {
            let (left, right) = self.nodes.split_at_mut(i + 1);
            let a = &mut left[i];
            let b = &mut right[0];
            let wsum = a.width_km + b.width_km;
            for ia in 0..a.col.grid.n() {
                let z = a.col.grid.z[ia];
                if z > b.depth_m { break; }
                let ib = b.col.grid.index_at(z);
                let k = 0.002 + 0.035 * rim * (-z / 70.0).exp();
                let frac = 1.0 - (-dt * k).exp();
                // Conservative exchange: mass gained by a = mass
                // lost by b, with layer volumes width*dz.
                let va = a.width_km * a.col.grid.dz[ia];
                let vb = b.width_km * b.col.grid.dz[ib];
                let _ = wsum;
                macro_rules! exch {
                    ($field:ident) => {{
                        let delta = frac * (b.col.$field[ib] - a.col.$field[ia]);
                        a.col.$field[ia] += delta * (2.0 * vb / (va + vb));
                        b.col.$field[ib] -= delta * (2.0 * va / (va + vb));
                    }};
                }
                exch!(temp); exch!(sal); exch!(o2); exch!(h2s);
                exch!(no3); exch!(nh4); exch!(po4); exch!(mn2);
                exch!(fe2); exch!(dic); exch!(alk); exch!(s0); exch!(ch4); exch!(si); exch!(zoo);
            }
        }
    }

    /// Continuity-satisfying Rim advection: velocity profile per
    /// node u_i(z) = U0*(exp(-z/90) - c_i) with c_i chosen so the
    /// depth integral over each node's own depth is zero (surface
    /// southward flow balanced by deep return within every node,
    /// whatever its bathymetry). Interface flux uses the mean of
    /// the two node profiles; donor-cell upwind, volume-weighted.
    fn advect_streamfunction(&mut self, dt: f64) {
        let u0 = 55.0 * self.params.rim; // km/yr section-mean surface
        let c_of = |depth: f64| -> f64 {
            // integral_0^D exp(-z/90) dz = 90*(1-exp(-D/90)); c = that/D
            90.0 * (1.0 - (-depth / 90.0).exp()) / depth
        };
        for i in 0..self.nodes.len() - 1 {
            let (left, right) = self.nodes.split_at_mut(i + 1);
            let a = &mut left[i];
            let b = &mut right[0];
            let (ca, cb) = (c_of(a.depth_m), c_of(b.depth_m));
            for ia in 0..a.col.grid.n() {
                let z = a.col.grid.z[ia];
                if z > b.depth_m { break; }
                let ib = b.col.grid.index_at(z);
                let u = u0 * ((-z / 90.0).exp() - 0.5 * (ca + cb));
                let dz = a.col.grid.dz[ia].min(b.col.grid.dz[ib]);
                let dv = u * dt * dz;
                let va = a.width_km * a.col.grid.dz[ia];
                let vb = b.width_km * b.col.grid.dz[ib];
                macro_rules! adv {
                    ($field:ident) => {{
                        if dv >= 0.0 {
                            let mass = dv * a.col.$field[ia];
                            a.col.$field[ia] -= mass / va;
                            b.col.$field[ib] += mass / vb;
                        } else {
                            let mass = -dv * b.col.$field[ib];
                            b.col.$field[ib] -= mass / vb;
                            a.col.$field[ia] += mass / va;
                        }
                    }};
                }
                adv!(temp); adv!(sal); adv!(o2); adv!(h2s);
                adv!(no3); adv!(nh4); adv!(po4); adv!(mn2);
                adv!(fe2); adv!(dic); adv!(alk); adv!(s0); adv!(ch4);
                adv!(si);
            }
        }
    }

    pub fn run_years(&mut self, years: f64) {
        let target = self.year + years;
        while self.year < target - 1e-12 {
            self.step();
        }
    }

    /// Per-node diagnostics: (chemocline_m, bottom_o2, bottom_h2s,
    /// surface_sal). Chemocline = first depth O2<5 and H2S>5,
    /// or bottom depth if none.
    pub fn node_diag(&self) -> Vec<(f64, f64, f64, f64)> {
        self.nodes.iter().map(|node| {
            let c = &node.col;
            let mut chemo = node.depth_m;
            for i in 0..c.grid.n() {
                if c.o2[i] < 5.0 && c.h2s[i] > 5.0 {
                    chemo = c.grid.z[i];
                    break;
                }
            }
            (chemo, *c.o2.last().unwrap(), *c.h2s.last().unwrap(), c.sal[0])
        }).collect()
    }
}
