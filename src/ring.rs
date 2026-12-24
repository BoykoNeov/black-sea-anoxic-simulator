//! Ring of columns around the coast + basin centre.
//!
//! Eight coastal nodes in a cycle (Danube shelf -> Varna -> Burgas
//! -> Bosphorus -> Anatolian coast -> Caucasus -> Crimea -> NW
//! shelf) with alongshore Rim-Current exchange (asymmetric:
//! stronger downstream, cyclonic), each also exchanging with a
//! central basin column. Captures coastal heterogeneity at ~3x
//! column-model cost; top-down map still works.

use crate::biogeochem;
use crate::config::{Forcing, Params};
use crate::grid::Grid;
use crate::physics;
use crate::state::{Column, ColumnKind};

pub const RING_DEFS: &[(&str, f64, ColumnKind)] = &[
    ("Danube shelf", 55.0, ColumnKind::Shelf),
    ("Varna", 44.0, ColumnKind::Coast),
    ("Burgas", 50.0, ColumnKind::Coast),
    ("Bosphorus", 80.0, ColumnKind::Basin),
    ("Anatolian coast", 120.0, ColumnKind::Basin),
    ("Caucasus", 150.0, ColumnKind::Basin),
    ("Crimea", 90.0, ColumnKind::Shelf),
    ("NW shelf", 70.0, ColumnKind::Shelf),
];

fn init_column(depth: f64, kind: ColumnKind) -> Column {
    let basin = Column::basin_modern();
    let shelf = Column::shelf();
    let src = if kind.is_shelf_like() && depth <= 130.0 { &shelf } else { &basin };
    let grid = Grid::to_depth(depth);
    let pick = |f: &[f64]| -> Vec<f64> {
        grid.z.iter()
            .map(|&z| src.grid.interp(f, z.min(src.grid.depth_max - 1.0)))
            .collect()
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

pub struct Ring {
    pub nodes: Vec<(ColumnKind, Column)>,
    pub centre: Column,
    pub params: Params,
    pub year: f64,
    pub dt: f64,
}

impl Ring {
    pub fn new(params: Params) -> Self {
        let nodes = RING_DEFS.iter()
            .map(|&(_, depth, kind)| (kind, init_column(depth, kind)))
            .collect();
        Ring { nodes, centre: Column::basin_modern(), params,
               year: 0.0, dt: 2.0 / 365.25 }
    }

    pub fn step(&mut self) {
        let p = self.params;
        let f = Forcing::at(self.year, p.warming);
        let dt = self.dt;
        for (i, (kind, col)) in self.nodes.iter_mut().enumerate() {
            let kind = *kind;
            physics::surface_forcing(col, &f, &p, dt, kind);
            if RING_DEFS[i].0 == "Bosphorus" {
                physics::bosphorus_plume(col, &p, dt);
            }
            let kz = physics::kz_interfaces(col, &f, &p, kind);
            physics::diffuse_all(col, &kz, dt);
            physics::convective_adjustment(col);
            if kind == ColumnKind::Basin { physics::eddy_ventilation(col, &p, dt); }
        }
        physics::surface_forcing(&mut self.centre, &f, &p, dt, ColumnKind::Basin);
        physics::bosphorus_plume(&mut self.centre, &p, dt);
        let kz = physics::kz_interfaces(&self.centre, &f, &p, ColumnKind::Basin);
        physics::diffuse_all(&mut self.centre, &kz, dt);
        physics::convective_adjustment(&mut self.centre);
        physics::eddy_ventilation(&mut self.centre, &p, dt);

        // Alongshore exchange between ring neighbours (diffusive, the
        // same strength in both directions).
        let n = self.nodes.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = if i < j {
                let (l, r) = self.nodes.split_at_mut(j);
                (&mut l[i].1, &mut r[0].1)
            } else {
                let (l, r) = self.nodes.split_at_mut(i);
                (&mut r[0].1, &mut l[j].1)
            };
            exchange(a, b, dt, 0.05 * p.rim + 0.005);
        }
        // Each coastal node exchanges with the centre.
        for (_, col) in self.nodes.iter_mut() {
            exchange(col, &mut self.centre, dt, 0.02 * p.rim + 0.002);
        }
        for (kind, col) in self.nodes.iter_mut() {
            biogeochem::step(col, &f, &p, dt, *kind);
        }
        biogeochem::step(&mut self.centre, &f, &p, dt, ColumnKind::Basin);
        self.year += dt;
    }

    pub fn run_years(&mut self, years: f64) {
        let target = self.year + years;
        while self.year < target - 1e-12 {
            self.step();
        }
    }

    /// (name, bottom_o2, bottom_h2s) per ring node + centre.
    pub fn diag(&self) -> Vec<(&'static str, f64, f64)> {
        let mut out: Vec<_> = self.nodes.iter().enumerate().map(|(i, (_, c))| {
            (RING_DEFS[i].0, *c.o2.last().unwrap(), *c.h2s.last().unwrap())
        }).collect();
        out.push(("Basin centre", *self.centre.o2.last().unwrap(),
                  *self.centre.h2s.last().unwrap()));
        out
    }
}

fn exchange(a: &mut Column, b: &mut Column, dt: f64, k_base: f64) {
    for i in 0..a.grid.n() {
        let z = a.grid.z[i];
        if z > b.grid.depth_max { break; }
        let j = b.grid.index_at(z);
        let k = k_base * (0.3 + 0.7 * (-z / 70.0).exp());
        let frac = 1.0 - (-dt * k).exp();
        let va = a.grid.dz[i];
        let vb = b.grid.dz[j];
        macro_rules! exch {
            ($field:ident) => {{
                let delta = frac * (b.$field[j] - a.$field[i]);
                a.$field[i] += delta * (2.0 * vb / (va + vb));
                b.$field[j] -= delta * (2.0 * va / (va + vb));
            }};
        }
        exch!(temp); exch!(sal); exch!(o2); exch!(h2s);
        exch!(no3); exch!(nh4); exch!(po4); exch!(mn2);
        exch!(fe2); exch!(dic); exch!(alk); exch!(s0); exch!(ch4); exch!(si); exch!(zoo);
    }
}
