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
                    let nf = 0.22 + 2.0 * (-dist / 2.8).exp();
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
                if kind == ColumnKind::Basin { physics::eddy_ventilation(col, &p, dt); }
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

    /// Cyclonic gyre advection from a streamfunction held at cell
    /// corners. Each face carries the difference between its two
    /// corners, so every layer is divergence-free by construction. A
    /// corner touching land or a cell too shallow for the layer is
    /// zero, which closes the coast and steers flow round the slope.
    /// Speed decays as exp(-z/90); it stands for the slow net drift of
    /// the gyre, far below instantaneous Rim-Current speeds.
    fn gyre_advect(&mut self, dt: f64) {
        const DRIFT_KM_YR: f64 = 150.0;
        const CELL_KM: f64 = 110.0;
        let pi = std::f64::consts::PI;
        let amp = DRIFT_KM_YR * self.params.rim * dt / CELL_KM * NY as f64 / pi;
        let n_max = self.cells.iter().flatten().map(|c| c.1.grid.n()).max().unwrap_or(0);
        // Grids share their levels down to the bed, so layer i is the
        // same depth range in every cell that fully contains it.
        let mut psi = [[0.0f64; NX + 1]; NY + 1];
        for i in 0..n_max {
            let deep_enough = |x: usize, y: usize| self.cells[Self::idx(x, y)].as_ref()
                .is_some_and(|c| c.1.grid.n() > i + 1 || (c.1.grid.n() == i + 1 && DEPTHS[y][x] >= 2200.0));
            let mut any = false;
            let mut z = 0.0;
            if let Some(c) = self.cells.iter().flatten().find(|c| c.1.grid.n() > i + 1) { z = c.1.grid.z[i]; }
            for cy in 1..NY {
                for cx in 1..NX {
                    let open = deep_enough(cx - 1, cy - 1) && deep_enough(cx, cy - 1)
                        && deep_enough(cx - 1, cy) && deep_enough(cx, cy);
                    any |= open;
                    psi[cy][cx] = if open {
                        amp * (-z / 90.0).exp() * (pi * cx as f64 / NX as f64).sin()
                            * (pi * cy as f64 / NY as f64).sin()
                    } else { 0.0 };
                }
            }
            if !any || z > 700.0 { break; }
            // (from, to, volume fraction moved this step)
            let mut faces: Vec<(usize, usize, f64)> = Vec::new();
            for y in 0..NY {
                for x in 0..NX {
                    let here = Self::idx(x, y);
                    if x + 1 < NX {
                        faces.push((here, Self::idx(x + 1, y), psi[y][x + 1] - psi[y + 1][x + 1]));
                    }
                    if y + 1 < NY {
                        faces.push((here, Self::idx(x, y + 1), psi[y + 1][x + 1] - psi[y + 1][x]));
                    }
                }
            }
            faces.retain(|f| f.2 != 0.0);
            for field in 0..16 {
                let old: Vec<f64> = self.cells.iter_mut().map(|c| c.as_mut()
                    .map_or(0.0, |c| c.1.fields_mut()[field].get(i).copied().unwrap_or(0.0))).collect();
                let mut change = [0.0; NX * NY];
                for &(a, b, q) in &faces {
                    let moved = q * if q > 0.0 { old[a] } else { old[b] };
                    change[a] -= moved;
                    change[b] += moved;
                }
                for (k, dc) in change.iter().enumerate() {
                    if *dc != 0.0 {
                        self.cells[k].as_mut().unwrap().1.fields_mut()[field][i] += dc;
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
                let chemo = crate::diagnostics::chemocline(&c.grid, &c.o2, &c.h2s);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gyre_conserves_and_keeps_uniform_fields_uniform() {
        let mut g = Grid2d::new(Params::default());
        for c in g.cells.iter_mut().flatten() {
            c.1.sal.fill(20.0);
            let n = c.1.grid.n();
            for i in 0..n { c.1.o2[i] = c.1.grid.depth_max; }
        }
        let total = |g: &Grid2d| g.cells.iter().flatten()
            .map(|c| crate::model::inventory(&c.1, &c.1.o2)).sum::<f64>();
        let before = total(&g);
        for _ in 0..50 { g.gyre_advect(g.dt); }
        assert!((total(&g) / before - 1.0).abs() < 1e-9);
        for c in g.cells.iter().flatten() {
            assert!(c.1.sal.iter().all(|s| (s - 20.0).abs() < 1e-9));
        }
    }
}
