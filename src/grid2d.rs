//! Lat-lon column grid: 10 x 7 columns over the basin map.
//!
//! Each wet cell is a full water column with the shared physics;
//! neighbours couple by conservative diffusive exchange, stronger
//! along the Rim-Current boundary. This is the "pretty" 2-D mode:
//! top-down chemocline/hypoxia maps and hypoxic area in km2 (the
//! observed dead-zone metric: 3,500 km2 in 1973, 30,000 km2 in
//! 1978, Mee et al. 2005). Circulation is prescribed/diffusive, not
//! momentum-resolving — see D29 for the honest limits. Cost is
//! ~50 columns, so ensembles/paleo stay with the column model;
//! grid runs use dt = 5 days.

use crate::biogeochem;
use crate::config::{Forcing, Params};
use crate::grid::Grid;
use crate::physics;
use crate::state::{Column, ColumnKind};

pub const NX: usize = 10;
pub const NY: usize = 7;
/// Cell size ~1.4 deg lon x 0.95 deg lat at 44N: ~110 x 105 km.
pub const CELL_AREA_KM2: f64 = 6400.0; // basin area / wet cells

/// Bottom depth (m) per cell, rows north->south (~46N to ~41N,
/// cols ~28E to ~41.5E), 0 = land. Bathymetry follows the real
/// sea at this resolution: broad NW shelf north-west of the
/// shelf break, Crimea/Azov land in the NE, deep western and
/// eastern basins, narrow Anatolian shelf in the south,
/// Bosphorus at SW, steep Caucasus coast in the east.
pub const DEPTHS: [[f64; NX]; NY] = [
    [0.0, 25.0, 40.0, 55.0, 75.0, 110.0, 180.0, 0.0, 0.0, 0.0],
    [30.0, 40.0, 55.0, 70.0, 120.0, 500.0, 1400.0, 900.0, 250.0, 0.0],
    [35.0, 50.0, 90.0, 350.0, 1500.0, 2100.0, 2200.0, 1800.0, 700.0, 180.0],
    [45.0, 90.0, 700.0, 1900.0, 2200.0, 2200.0, 2200.0, 2000.0, 900.0, 120.0],
    [55.0, 350.0, 1500.0, 2100.0, 2200.0, 2200.0, 2100.0, 1700.0, 500.0, 60.0],
    [60.0, 800.0, 1900.0, 2200.0, 2200.0, 2100.0, 1900.0, 1100.0, 250.0, 50.0],
    [0.0, 60.0, 300.0, 900.0, 1500.0, 1700.0, 900.0, 250.0, 70.0, 0.0],
];
/// Bottom depth (m) at a lon/lat, nearest 10x7 cell; 0 = land.
/// Grid spans ~27.5-42.2E, ~40.6-46.7N (cell centres in docs).
pub fn depth_at(lon: f64, lat: f64) -> f64 {
    let x = (((lon - 27.5) / 1.47).floor() as i32).clamp(0, NX as i32 - 1) as usize;
    let y = (((46.7 - lat) / 0.87).floor() as i32).clamp(0, NY as i32 - 1) as usize;
    DEPTHS[y][x]
}

/// Column kind the grid assigns at a lon/lat (Argo sampling).
pub fn kind_at(lon: f64, lat: f64) -> ColumnKind {
    let x = (((lon - 27.5) / 1.47).floor() as i32).clamp(0, NX as i32 - 1) as usize;
    let y = (((46.7 - lat) / 0.87).floor() as i32).clamp(0, NY as i32 - 1) as usize;
    kind_for(x, y, DEPTHS[y][x])
}

fn kind_for(x: usize, y: usize, depth: f64) -> ColumnKind {
    if depth <= 90.0 && x <= 3 && y <= 3 {
        ColumnKind::Shelf // Danube-influenced NW shelf
    } else if depth <= 130.0 && x <= 1 {
        ColumnKind::Coast // Bulgarian coast
    } else {
        ColumnKind::Basin
    }
}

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

pub struct Grid2d {
    pub cells: Vec<Option<(ColumnKind, Column, f64)>>, // + Danube nutrient factor
    pub params: Params,
    pub year: f64,
    pub dt: f64,
}

impl Grid2d {
    pub fn new(params: Params) -> Self {
        let mut cells = Vec::with_capacity(NX * NY);
        for y in 0..NY {
            for x in 0..NX {
                let depth = DEPTHS[y][x];
                if depth <= 0.0 {
                    cells.push(None);
                } else {
                    let kind = kind_for(x, y, depth);
                    // Danube plume: nutrient load decays with distance
                    // from the delta, faster southward along the
                    // Bulgarian coast (plume is trapped on the NW
                    // shelf by the Rim Current front; Varna/Burgas
                    // see a diluted share, not the full load).
                    let dx = x as f64 - 0.7;
                    let dy = (y as f64 - 0.3) * 1.9;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let nf = 0.22 + 1.5 * (-dist / 2.2).exp();
                    cells.push(Some((kind, init_column(depth, kind), nf)));
                }
            }
        }
        Grid2d { cells, params, year: 0.0, dt: 5.0 / 365.25 }
    }

    fn idx(x: usize, y: usize) -> usize { y * NX + x }

    pub fn step(&mut self) {
        let p = self.params;
        let f = Forcing::at(self.year, p.warming);
        let dt = self.dt;
        crate::par::par_for_each_indexed_mut(&mut self.cells, |i, cell| {
            let (x, y) = (i % NX, i / NX);
            if let Some((kind, col, _)) = cell {
                let kind = *kind;
                physics::surface_forcing(col, &f, &p, dt, kind);
                let plume_w = match (x, y) {
                    (0, 6) | (1, 6) => 1.0,
                    (1, 5) | (2, 6) => 0.7,
                    (2, 5) | (3, 6) => 0.45,
                    _ if DEPTHS[y][x] > 1000.0 => 0.5,
                    _ => 0.0,
                };
                if plume_w > 0.0 {
                    let mut pp = p;
                    pp.bosphorus *= plume_w;
                    physics::bosphorus_plume(col, &pp, dt);
                }
                let kz = physics::kz_interfaces(col, &f, &p, kind);
                physics::diffuse_all(col, &kz, dt);
                physics::convective_adjustment(col);
            }
        });
        self.couple(dt);
        self.gyre_advect(dt);
        crate::par::par_for_each_mut(&mut self.cells, |cell| {
            if let Some(cell) = cell {
                let mut pp = p;
                pp.nutrient *= cell.2;
                biogeochem::step(&mut cell.1, &f, &pp, dt, cell.0);
                for v in cell.1.sal.iter_mut() { *v = v.clamp(0.0, 40.0); }
                for v in cell.1.o2.iter_mut() { *v = v.clamp(0.0, 650.0); }
                for v in cell.1.h2s.iter_mut() { *v = v.clamp(0.0, 1200.0); }
            }
        });
        self.year += dt;
    }

    /// Conservative diffusive exchange with E and S neighbours.
    /// Stronger near the boundary (Rim Current) and near surface.
    fn couple(&mut self, dt: f64) {
        let rim = self.params.rim;
        for y in 0..NY {
            for x in 0..NX {
                for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                    if nx >= NX || ny >= NY { continue; }
                    let (ia, ib) = (Self::idx(x, y), Self::idx(nx, ny));
                    if self.cells[ia].is_none() || self.cells[ib].is_none() {
                        continue;
                    }
                    let (left, right) = self.cells.split_at_mut(ib);
                    let a = &mut left[ia].as_mut().unwrap().1;
                    let b = &mut right[0].as_mut().unwrap().1;
                    let boundary = DEPTHS[y][x] < 300.0 || DEPTHS[ny][nx] < 300.0;
                    for i in 0..a.grid.n() {
                        let z = a.grid.z[i];
                        if z > b.grid.depth_max { break; }
                        let j = b.grid.index_at(z);
                        let k = (0.002 + 0.030 * rim * (-z / 70.0).exp())
                            * if boundary { 1.6 } else { 1.0 };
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
            }
        }
    }

    /// Cyclonic gyre advection from a streamfunction
    /// psi = sin(pi x/NX) sin(pi y/NY): u = -dpsi/dy, v = dpsi/dx,
    /// depth profile exp(-z/90) minus depth-mean (zero net transport
    /// per column). Donor-cell, volume-weighted; land faces closed.
    fn gyre_advect(&mut self, dt: f64) {
        let u0 = 18.0 * self.params.rim; // km/yr scale
        let pi = std::f64::consts::PI;
        for y in 0..NY {
            for x in 0..NX {
                // East face velocity (cells/day scale in km/yr).
                let faces = [
                    (x + 1, y, -u0 * (pi * (x + 1) as f64 / NX as f64).sin()
                        * (pi * (y as f64 + 0.5) / NY as f64).cos()),
                    (x, y + 1, u0 * (pi * (x as f64 + 0.5) / NX as f64).cos()
                        * (pi * (y + 1) as f64 / NY as f64).sin()),
                ];
                for (nx, ny, vel) in faces {
                    if nx >= NX || ny >= NY { continue; }
                    let (ia, ib) = (Self::idx(x, y), Self::idx(nx, ny));
                    if self.cells[ia].is_none() || self.cells[ib].is_none() {
                        continue;
                    }
                    let (left, right) = self.cells.split_at_mut(ib);
                    let a = &mut left[ia].as_mut().unwrap().1;
                    let b = &mut right[0].as_mut().unwrap().1;
                    let depth = a.grid.depth_max.min(b.grid.depth_max);
                    let c = 90.0 * (1.0 - (-depth / 90.0).exp()) / depth;
                    for i in 0..a.grid.n() {
                        let z = a.grid.z[i];
                        if z > b.grid.depth_max { break; }
                        let j = b.grid.index_at(z);
                        let u = vel * ((-z / 90.0).exp() - c);
                        let dz = a.grid.dz[i].min(b.grid.dz[j]);
                        // Cell width ~110 km; dv/v = u*dt/110.
                        let frac = (u * dt / 110.0).clamp(-0.3, 0.3);
                        let va = a.grid.dz[i];
                        let vb = b.grid.dz[j];
                        macro_rules! adv {
                            ($field:ident) => {{
                                if frac >= 0.0 {
                                    let mass = frac * dz * a.$field[i];
                                    a.$field[i] -= mass / va;
                                    b.$field[j] += mass / vb;
                                } else {
                                    let mass = -frac * dz * b.$field[j];
                                    b.$field[j] -= mass / vb;
                                    a.$field[i] += mass / va;
                                }
                            }};
                        }
                        adv!(temp); adv!(sal); adv!(o2); adv!(h2s);
                        adv!(no3); adv!(nh4); adv!(po4); adv!(mn2);
                        adv!(fe2); adv!(dic); adv!(alk); adv!(s0);
                        adv!(ch4); adv!(si);
                    }
                }
            }
        }
    }

    pub fn run_years(&mut self, years: f64) {
        let target = self.year + years;
        while self.year < target - 1e-12 {
            self.step();
        }
    }

    /// Per-cell (chemocline_m, bottom_o2, bottom_h2s); land = NaNs.
    pub fn cell_diag(&self) -> Vec<(f64, f64, f64)> {
        self.cells.iter().map(|cell| match cell {
            None => (f64::NAN, f64::NAN, f64::NAN),
            Some((_, c, _)) => {
                let mut chemo = c.grid.depth_max;
                for i in 0..c.grid.n() {
                    if c.o2[i] < 5.0 && c.h2s[i] > 5.0 {
                        chemo = c.grid.z[i];
                        break;
                    }
                }
                (chemo, *c.o2.last().unwrap(), *c.h2s.last().unwrap())
            }
        }).collect()
    }

    /// Hypoxic NW-shelf area (dead-zone metric): NW-shelf cells
    /// only (<=90 m, rows 0-2 plus the 45 m cell at (0,3); the
    /// Bulgarian-coast cells further south are a separate regime),
    /// bottom O2 < 60, with fractional area for coastal cells that
    /// are partly land. Observed: 3,500 km2 (1973), 30,000 (1978),
    /// ~40,000 km2 peak by 1990 (Zaitsev 1993).
    pub fn hypoxic_area_km2(&self) -> f64 {
        let mut area = 0.0;
        for y in 0..NY {
            for x in 0..NX {
                let nw_shelf = DEPTHS[y][x] > 0.0 && DEPTHS[y][x] <= 90.0
                    && (y <= 2 && x <= 4 || (x == 0 && y == 3));
                if nw_shelf {
                    if let Some((_, c, _)) = &self.cells[Self::idx(x, y)] {
                        if *c.o2.last().unwrap() < 60.0 {
                            // Coastal cells partly land: count the
                            // wet fraction only.
                            let land_neighbours = [(x.wrapping_sub(1), y),
                                (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)]
                                .iter()
                                .filter(|&&(nx, ny)| nx >= NX || ny >= NY
                                    || DEPTHS[ny][nx] <= 0.0)
                                .count();
                            let wet_frac = 1.0 - 0.18 * land_neighbours as f64;
                            area += CELL_AREA_KM2 * wet_frac.max(0.45);
                        }
                    }
                }
            }
        }
        area
    }
}
