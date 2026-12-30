//! 2-D vertical section (x-z): NW shelf -> Bulgarian coast ->
//! basin centre -> Bosphorus.
//!
//! Nine coupled columns along the transect, each with real
//! bathymetry, sharing the same physics/biogeochemistry as the
//! 3-column model. Coupling is lateral exchange at matching depths
//! plus a wind-driven overturning that lifts the density layers in the
//! centre and lowers them along the slopes (D99). Oxygen supply and
//! respiration follow those layers (D100), and eddies mix the deep columns
//! along them (D101). Danube nutrients enter at the
//! NW node, the Bosphorus plume at the southern nodes and cascades
//! through the coupling.
//!
//! What this resolves that the column model parameterised: chemocline
//! depth varying along the section (observed H2S onset ~60 m deeper
//! in the SW), shelf-break front, plume descent along the slope,
//! and lateral ventilation as explicit transport.
//!
//! The 3-column Model is untouched; the section is a separate
//! configuration so existing results cannot regress.

use crate::biogeochem;
use crate::config::{timeline_params, Forcing, Params, TimelinePath};
use crate::grid::Grid;
use crate::model::Model;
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

/// A column `depth` m deep with the water of `src`; `from` gives the depth
/// in `src` that belongs to a depth here.
fn init_column(depth: f64, src: &Column, from: impl Fn(f64) -> f64) -> Column {
    let grid = Grid::to_depth(depth);
    let pick = |f: &[f64]| -> Vec<f64> {
        grid.z.iter().map(|&z| src.grid.interp(f, from(z).min(src.grid.depth_max - 1.0))).collect()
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

/// Depth, m, of the top (salinity 19.0) and the middle (20.5) of the
/// halocline in the four deep columns, "W slope" to "Anatolian slope":
/// casts of 1985-1999 over the same bed depths west of 33 E
/// (docs/OBSERVED.md). Only their differences are used.
const FIRST_DEEP: usize = 3;
const MEASURED_HALOCLINE: [(f64, f64); 4] =
    [(89.9, 139.5), (60.4, 96.3), (66.4, 104.5), (79.5, 126.4)];
/// Salinity near sigma-t 16.2, where sulfide starts. The casts show the
/// same tilt there as at 20.5.
const LOWER_SALINITY: f64 = 20.95;
/// Time in which the overturning restores that tilt, years.
const TILT_YR: f64 = 1.0;
/// Depths over which the overturning fades out, m.
const OVERTURN_FADE: (f64, f64) = (250.0, 450.0);
/// Surface salinity of each column relative to what its kind gets in the
/// three-column model, whose shelf is fresher than these casts.
const SALINITY_OFFSET: [f64; 9] = [1.2, 1.4, 1.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

/// Depth, m, of the same two salinities in the three-column model under
/// constant forcing.
const FITTED_HALOCLINE: (f64, f64) = (74.5, 121.5);

/// The record of the halocline (`config::HALOCLINE_TOP`, `HALOCLINE`) is a mean
/// over the whole deep basin. In 1985-1999, when `MEASURED_HALOCLINE` was taken,
/// it lay at these depths, m; the four columns are moved by its changes since.
const RECORD_1985_1999: (f64, f64) = (physics::FITTED_AT_HALOCLINE_TOP_M, physics::FITTED_AT_HALOCLINE_M);
/// Year in which a section with the real history leaves the three-column model.
/// 1985 or 2000 give nearly the same section from 2018 on.
pub const HISTORY_FROM: f64 = 1990.0;

/// Pairs (first column of each) that meet at the shelf edge, where up- and
/// downwelling renew the water over the bed about once a month (D102).
/// Assumed: at the Crimean shelf edge its oxygen changes within hours to days
/// (Lichtschlag et al. 2015); 6-30 per year give nearly the same section.
const SHELF_EDGES: [usize; 2] = [2, 6];
const EDGE_RENEWAL: f64 = 12.0;

/// Mixing by eddies along density layers between the deep columns, m2/s
/// (D101). Assumed: surface drifters give 1400-7500, eddies weaken with depth
/// and nothing was found for the halocline. 300-2000 give nearly the same section.
const EDDY_MIXING: f64 = 1000.0;

/// Bosphorus inflow of the four deep columns relative to the three-column
/// model, per area. The plume spreads below 178 m, so columns that end above
/// have none, and the slopes miss most of its deep part. The deep columns
/// therefore get more, so that all columns reaching the halocline (750 km)
/// together receive as much per area as the three-column model (D105).
/// The south gets the most, being closest to the strait.
const PLUME_SHARE: [f64; 4] = [1.094, 1.310, 1.757, 1.541];

pub struct Section {
    pub nodes: Vec<Node>,
    pub params: Params,
    /// Years since the start; with a timeline, years since 1950.
    pub year: f64,
    pub dt: f64,
    /// If set, forcing follows the 1950-2100 timeline.
    pub timeline: Option<TimelinePath>,
}

/// Depths matched so that the same density layers belong together: `here` and
/// `there` are the top and the middle of the halocline. The match fades to
/// equal depths towards the lower end of the overturning.
fn layer_knots(here: (f64, f64), there: (f64, f64)) -> [(f64, f64); 7] {
    [(0.0, 0.0), (10.0, 10.0), (here.0.max(15.0), there.0), (here.1, there.1),
     (OVERTURN_FADE.0, OVERTURN_FADE.0 + there.1 - here.1),
     (OVERTURN_FADE.1, OVERTURN_FADE.1), (1e4, 1e4)]
}

/// The matching depth and how much the layers are stretched there.
fn match_depth(knots: &[(f64, f64)], z: f64) -> (f64, f64) {
    let k = (1..knots.len() - 1).find(|&k| z <= knots[k].0).unwrap_or(knots.len() - 1);
    let ((z0, r0), (z1, r1)) = (knots[k - 1], knots[k]);
    let stretch = (r1 - r0) / (z1 - z0);
    (r0 + stretch * (z - z0), stretch)
}

/// Mean over the four deep columns, weighted by their widths.
fn deep_mean(v: impl Iterator<Item = f64>) -> f64 {
    let width = NODE_DEFS[FIRST_DEEP..].iter().map(|n| n.2);
    let (sum, w) = v.zip(width).fold((0.0, 0.0), |(s, t), (v, w)| (s + v * w, t + w));
    sum / w
}

/// Mean depth, m, of the top and the middle of the halocline in the four deep
/// columns when the basin-wide record is at `record`.
fn mean_halocline(record: (f64, f64)) -> (f64, f64) {
    (deep_mean(MEASURED_HALOCLINE.iter().map(|m| m.0)) + record.0 - RECORD_1985_1999.0,
     deep_mean(MEASURED_HALOCLINE.iter().map(|m| m.1)) + record.1 - RECORD_1985_1999.1)
}

/// Oxygen supply and respiration sit on density layers, not at fixed depths
/// (D100): each depth is matched to the depth the same layer has in the
/// three-column model, where these processes were fitted. With a record of the
/// halocline, respiration moves in that model too (D116), so it is matched to the
/// depths of 1985-1999.
fn follow_layers(col: &mut Column, p: &Params) {
    let top = physics::salinity_depth(col, 19.0);
    let mid = physics::salinity_depth(col, 20.5);
    if mid > OVERTURN_FADE.0 || mid - top < 5.0 || mid >= col.grid.depth_max { return; }
    let (supply, respiration) = match (p.halocline_top_m, p.halocline_m) {
        (Some(top), Some(mid)) => ((top, mid), RECORD_1985_1999),
        _ => (FITTED_HALOCLINE, FITTED_HALOCLINE),
    };
    let knots = layer_knots((top, mid), supply);
    col.grid.supply_follows(|z| match_depth(&knots, z));
    let knots = layer_knots((top, mid), respiration);
    col.grid.respiration_follows(|z| match_depth(&knots, z));
}

/// Moves the respiration of the three-column model with the density layers of the
/// record (D116). Without a record it stays where it was fitted.
pub(crate) fn respiration_follows_record(col: &mut Column, p: &Params) {
    if let (Some(top), Some(mid)) = (p.halocline_top_m, p.halocline_m) {
        let knots = layer_knots((top, mid), RECORD_1985_1999);
        col.grid.respiration_follows(|z| match_depth(&knots, z));
    }
}

impl Section {
    pub fn new(params: Params) -> Self {
        // The modern basin and shelf profiles at their own depths.
        let (basin, shelf) = (Column::basin_modern(), Column::shelf());
        let nodes = NODE_DEFS.iter().map(|&(name, depth_m, width_km, kind)| {
            let src = if kind.is_shelf_like() { &shelf } else { &basin };
            Node { name, depth_m, width_km, kind, col: init_column(depth_m, src, |z| z) }
        }).collect();
        Section { nodes, params, year: 0.0, dt: 2.0 / 365.25, timeline: None }
    }

    /// The section with the real history: it takes over the water of the
    /// three-column timeline in 1990 and follows the same record of river
    /// load, winters and density layers from there (D104).
    pub fn timeline(path: TimelinePath, rim: f64) -> Self {
        let mut m = Model::timeline(path, rim);
        m.run_until(HISTORY_FROM);
        let there = (physics::salinity_depth(&m.basin, 19.0), physics::salinity_depth(&m.basin, 20.5));
        let mean = mean_halocline(there);
        let usual = mean_halocline(RECORD_1985_1999);
        let tilt = rim.clamp(0.0, 2.0);
        let mut s = Section::new(timeline_params(path, HISTORY_FROM, rim));
        for (i, node) in s.nodes.iter_mut().enumerate() {
            let src = if node.kind.is_shelf_like() { &m.shelf } else { &m.basin };
            // The deep columns take each layer at the depth it has in the dome.
            let dome = i.checked_sub(FIRST_DEEP).and_then(|j| MEASURED_HALOCLINE.get(j));
            let knots = dome.map(|d| layer_knots(
                (mean.0 + tilt * (d.0 - usual.0), mean.1 + tilt * (d.1 - usual.1)), there));
            node.col = init_column(node.depth_m, src,
                |z| knots.map_or(z, |k| match_depth(&k, z).0));
        }
        s.year = m.year;
        s.timeline = Some(path);
        s
    }

    /// Run until a calendar year (with a timeline).
    pub fn run_until(&mut self, calendar_year: f64) {
        self.run_years((calendar_year - 1950.0 - self.year).max(0.0));
    }

    pub fn step(&mut self) {
        if let Some(path) = self.timeline {
            self.params = timeline_params(path, 1950.0 + self.year, self.params.rim);
        }
        let p = self.params;
        // A recorded winter also sets how cold the surface gets.
        let frac = self.year.rem_euclid(1.0);
        let sst_offset = match p.cold_formed {
            Some(formed) if !(0.25..=0.85).contains(&frac) => physics::winter_offset(formed),
            _ => p.warming,
        };
        let f = Forcing::at(self.year, sst_offset);
        let dt = self.dt;
        crate::par::par_for_each_indexed_mut(&mut self.nodes, |i, node| {
            let kind = node.kind;
            let col = &mut node.col;
            if i >= FIRST_DEEP && kind == ColumnKind::Basin { follow_layers(col, &p); }
            let ps = Params { surface_sal: p.surface_sal + SALINITY_OFFSET[i], ..p };
            physics::surface_forcing(col, &f, &ps, dt, kind);
            if let Some(&share) = i.checked_sub(FIRST_DEEP).and_then(|j| PLUME_SHARE.get(j)) {
                physics::bosphorus_plume_share(col, &p, share, dt);
            }
            let kz = physics::kz_interfaces(col, &f, &p, kind);
            physics::diffuse_all(col, &kz, dt);
            physics::convective_adjustment(col);
            if kind == ColumnKind::Basin { physics::eddy_ventilation(col, &p, dt); }
        });
        self.heave(dt);
        self.overturn(dt);
        self.mix_along_layers(dt);
        self.lateral_exchange(dt);
        // NOTE: prescribed advection was removed after testing: a
        // uniform u(z) violates volume continuity where bathymetry
        // shallows, causing tracer pile-up at slope nodes. Lateral
        // exchange (diffusive, conservative) carries the Rim-Current
        // coupling; see D28. The overturning above closes its loop.
        crate::par::par_for_each_mut(&mut self.nodes, |node| {
            biogeochem::step(&mut node.col, &f, &p, dt, node.kind);
            let c = &mut node.col;
            for v in c.sal.iter_mut() { *v = v.clamp(0.0, 40.0); }
            for v in c.o2.iter_mut() { *v = v.clamp(0.0, 650.0); }
            for v in c.h2s.iter_mut() { *v = v.clamp(0.0, 1200.0); }
        });
        self.year += dt;
    }

    /// Rise and fall of all density layers together, as `physics::heave` does
    /// it for one column. The tilt between the columns is left to `overturn`.
    fn heave(&mut self, dt: f64) {
        let (Some(mid), Some(top)) = (self.params.halocline_m, self.params.halocline_top_m) else { return };
        let target = mean_halocline((top, mid));
        let deep = &mut self.nodes[FIRST_DEEP..FIRST_DEEP + MEASURED_HALOCLINE.len()];
        let now = |sal: f64| deep_mean(deep.iter().map(|n| physics::salinity_depth(&n.col, sal)));
        let (w_top, w_mid) = (physics::rise_speed(now(19.0), target.0),
                              physics::rise_speed(now(20.5), target.1));
        for n in deep { physics::lift(&mut n.col, w_mid, w_top, dt); }
    }

    /// Wind-driven overturning. The cyclonic wind lifts the water in the
    /// centre and presses it down along the slopes, which tilts the
    /// density layers in balance with the Rim Current. The flow is the one
    /// that keeps the measured tilt, scaled by the Rim Current; the mean
    /// depth of the halocline is left to the model. What rises in one
    /// column sinks in the others and the loop closes sideways, so volume
    /// and every tracer are conserved.
    fn overturn(&mut self, dt: f64) {
        let deep = &mut self.nodes[FIRST_DEEP..FIRST_DEEP + MEASURED_HALOCLINE.len()];
        let width: Vec<f64> = deep.iter().map(|n| n.width_km).collect();
        let mean = |v: &[f64]| deep_mean(v.iter().copied());
        let tilt = self.params.rim.clamp(0.0, 2.0);
        // Mean depth of a salinity and the upward velocity (m/yr) that
        // brings each column to its place around that mean.
        let level = |sal: f64, measured: Vec<f64>| {
            let now: Vec<f64> = deep.iter().map(|n| physics::salinity_depth(&n.col, sal)).collect();
            let (m_now, m_obs) = (mean(&now), mean(&measured));
            let w = now.iter().zip(&measured)
                .map(|(d, o)| ((d - m_now) - tilt * (o - m_obs)) / TILT_YR).collect::<Vec<f64>>();
            (m_now, w)
        };
        let (top, mut w_top) = level(19.0, MEASURED_HALOCLINE.iter().map(|m| m.0).collect());
        let (mid, mut w_mid) = level(20.5, MEASURED_HALOCLINE.iter().map(|m| m.1).collect());
        let (low, mut w_low) = level(LOWER_SALINITY, MEASURED_HALOCLINE.iter().map(|m| m.1).collect());
        // Without a halocline in the upper sea there is nothing to tilt.
        if mid > OVERTURN_FADE.0 || mid - top < 5.0 { return; }
        // Water that salty may be missing or lie too deep; the flow then
        // follows the halocline alone.
        let low = if low > OVERTURN_FADE.0 || low - mid < 5.0 {
            w_low.clone_from(&w_mid);
            OVERTURN_FADE.0
        } else { low };
        // One factor for all columns, so that the sum stays zero.
        let fastest = w_top.iter().chain(&w_mid).chain(&w_low).fold(0.0f64, |a, w| a.max(w.abs()));
        let slow = (30.0 / fastest.max(1e-9)).min(1.0);
        w_top.iter_mut().chain(w_mid.iter_mut()).chain(w_low.iter_mut()).for_each(|w| *w *= slow);
        // The columns share their levels down to the lower end of the flow.
        let grid = deep[0].col.grid.clone();
        let n = grid.z_face.iter().position(|&z| z >= OVERTURN_FADE.1).unwrap();
        // Upward transport through the top of each cell, km m/yr.
        let up = |j: usize, k: usize| {
            let z = grid.z_face[k];
            width[j] * if z >= low {
                w_low[j] * ((OVERTURN_FADE.1 - z) / (OVERTURN_FADE.1 - OVERTURN_FADE.0)).clamp(0.0, 1.0)
            } else if z >= mid {
                w_mid[j] + (w_low[j] - w_mid[j]) * (z - mid) / (low - mid)
            } else if z > top {
                w_top[j] + (w_mid[j] - w_top[j]) * (z - top) / (mid - top)
            } else {
                w_top[j] * ((z - 10.0) / (top - 10.0).max(5.0)).clamp(0.0, 1.0)
            }
        };
        // (from column, from cell, to column, to cell, transport)
        let mut flows = Vec::with_capacity(8 * n);
        for k in 0..n {
            let mut side = 0.0;
            for j in 0..width.len() {
                if k > 0 { flows.push((j, k, j, k - 1, up(j, k))); }
                side += up(j, k + 1) - up(j, k);
                if j + 1 < width.len() { flows.push((j, k, j + 1, k, side)); }
            }
        }
        let mut cols: Vec<_> = deep.iter_mut().map(|n| n.col.fields_mut()).collect();
        let mut change = vec![0.0; n * width.len()];
        for field in 0..cols[0].len() {
            change.fill(0.0);
            for &(ja, ka, jb, kb, q) in &flows {
                let moved = dt * q * if q > 0.0 { cols[ja][field][ka] } else { cols[jb][field][kb] };
                change[ja * n + ka] -= moved;
                change[jb * n + kb] += moved;
            }
            for (j, col) in cols.iter_mut().enumerate() {
                for k in 0..n { col[field][k] += change[j * n + k] / (width[j] * grid.dz[k]); }
            }
        }
    }

    /// Eddies mix neighbouring deep columns along density layers. Water of
    /// the same density changes places, equal volumes both ways, so every
    /// tracer is conserved and the layers stay where they are.
    fn mix_along_layers(&mut self, dt: f64) {
        let deep = &mut self.nodes[FIRST_DEEP..FIRST_DEEP + MEASURED_HALOCLINE.len()];
        // Density at the cell faces, never decreasing downwards.
        let faces: Vec<Vec<f64>> = deep.iter().map(|n| {
            let (z, s, zf) = (&n.col.grid.z, n.col.sigma(), &n.col.grid.z_face);
            let mut face = vec![s[0]];
            for k in 1..s.len() {
                let t = (zf[k] - z[k - 1]) / (z[k] - z[k - 1]);
                face.push((s[k - 1] + t * (s[k] - s[k - 1])).max(face[k - 1]));
            }
            face.push(s[s.len() - 1].max(face[s.len() - 1]));
            face
        }).collect();
        for j in 0..deep.len() - 1 {
            let (left, right) = deep.split_at_mut(j + 1);
            let (a, b) = (&mut left[j], &mut right[0]);
            let distance = 0.5 * (a.width_km + b.width_km);
            // m2/s to km2/yr, per km of distance.
            let speed = EDDY_MIXING * self.params.rim * 31.5576 / distance;
            let (fa, fb) = (&faces[j], &faces[j + 1]);
            // (cell of a, cell of b, area changing places in one step, km m)
            let mut swaps = Vec::with_capacity(fa.len() + fb.len());
            let (mut ka, mut kb) = (0, 0);
            while ka + 1 < fa.len() && kb + 1 < fb.len() {
                let shared = fa[ka + 1].min(fb[kb + 1]) - fa[ka].max(fb[kb]);
                if shared > 0.0 {
                    let ha = a.col.grid.dz[ka] * shared / (fa[ka + 1] - fa[ka]);
                    let hb = b.col.grid.dz[kb] * shared / (fb[kb + 1] - fb[kb]);
                    swaps.push((ka, kb, dt * speed * 2.0 * ha * hb / (ha + hb)));
                }
                if fa[ka + 1] <= fb[kb + 1] { ka += 1 } else { kb += 1 }
            }
            let (ga, ca) = a.col.split_mut();
            let (gb, cb) = b.col.split_mut();
            for (ca, cb) in ca.into_iter().zip(cb) {
                for &(ka, kb, q) in &swaps {
                    let moved = q * (cb[kb] - ca[ka]);
                    ca[ka] += moved / (a.width_km * ga.dz[ka]);
                    cb[kb] -= moved / (b.width_km * gb.dz[kb]);
                }
            }
        }
    }

    /// Diffusive lateral exchange between neighbours at matching
    /// depths, volume-weighted by node widths. Not between the deep columns:
    /// their density layers lie at different depths, so this would mix across
    /// the layers. `mix_along_layers` does it there (D105).
    fn lateral_exchange(&mut self, dt: f64) {
        let rim = self.params.rim;
        for i in 0..self.nodes.len() - 1 {
            if (FIRST_DEEP..FIRST_DEEP + MEASURED_HALOCLINE.len() - 1).contains(&i) { continue; }
            let (left, right) = self.nodes.split_at_mut(i + 1);
            let a = &mut left[i];
            let b = &mut right[0];
            let wsum = a.width_km + b.width_km;
            for ia in 0..a.col.grid.n() {
                let z = a.col.grid.z[ia];
                if z > b.depth_m { break; }
                let ib = b.col.grid.index_at(z);
                let edge = if SHELF_EDGES.contains(&i) { EDGE_RENEWAL } else { 0.0 };
                let k = 0.002 + 0.035 * rim * (-z / 70.0).exp() + edge;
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

    pub fn run_years(&mut self, years: f64) {
        let target = self.year + years;
        while self.year < target - 1e-12 {
            self.step();
        }
    }

    /// Highest nitrate below 40 m in one column, umol/kg.
    pub fn nitrate_peak(&self, node: usize) -> f64 {
        let c = &self.nodes[node].col;
        c.no3.iter().zip(&c.grid.z).filter(|(_, &z)| z > 40.0).fold(0.0, |m, (&v, _)| v.max(m))
    }

    /// Per-node diagnostics: (chemocline_m, bottom_o2, bottom_h2s,
    /// surface_sal). Chemocline = first depth O2<5 and H2S>5,
    /// or bottom depth if none.
    pub fn node_diag(&self) -> Vec<(f64, f64, f64, f64)> {
        self.nodes.iter().map(|node| {
            let c = &node.col;
            let chemo = crate::diagnostics::chemocline(&c.grid, &c.o2, &c.h2s);
            (chemo, *c.o2.last().unwrap(), *c.h2s.last().unwrap(), c.sal[0])
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overturning_conserves_and_keeps_uniform_fields_uniform() {
        let mut s = Section::new(Params::default());
        for n in s.nodes.iter_mut() {
            n.col.dic.fill(2000.0);
            let depth = n.depth_m;
            n.col.o2.fill(depth);
        }
        let total = |s: &Section| s.nodes.iter()
            .map(|n| n.width_km * crate::model::inventory(&n.col, &n.col.o2)).sum::<f64>();
        let before = total(&s);
        let centre = s.nodes[4].col.o2.clone();
        for _ in 0..100 { s.overturn(s.dt); }
        assert_ne!(centre, s.nodes[4].col.o2, "nothing moved");
        assert!((total(&s) / before - 1.0).abs() < 1e-9);
        for n in &s.nodes {
            assert!(n.col.dic.iter().all(|v| (v - 2000.0).abs() < 1e-6), "{}", n.name);
        }
    }

    /// The inflow that spreads in the deep columns, against the three-column
    /// model over the width of all columns that reach the halocline.
    #[test]
    fn no_inflow_is_lost() {
        let p = Params::default();
        // Alkalinity gained by a column that has none: what the plume brings.
        let gain = |depth: f64, share: f64| {
            let mut c = init_column(depth, &Column::basin_modern(), |z| z);
            c.alk.fill(0.0);
            physics::bosphorus_plume_share(&mut c, &p, share, 1e-4);
            crate::model::inventory(&c, &c.alk)
        };
        let reach: f64 = NODE_DEFS.iter().filter(|n| n.1 > 100.0).map(|n| n.2).sum();
        let given: f64 = NODE_DEFS[FIRST_DEEP..].iter().zip(PLUME_SHARE)
            .map(|(n, share)| n.2 * gain(n.1, share)).sum();
        let ratio = given / (reach * gain(2200.0, 1.0));
        assert!((ratio - 1.0).abs() < 0.03, "{ratio}");
        for n in NODE_DEFS.iter().filter(|n| n.1 < 178.0) { assert_eq!(gain(n.1, 1.0), 0.0); }
    }

    #[test]
    fn mixing_along_layers_conserves_and_keeps_the_layers() {
        let mut s = Section::new(Params::default());
        s.run_years(2.0); // the columns now differ in density
        for n in s.nodes.iter_mut() {
            let depth = n.depth_m;
            n.col.dic.fill(2000.0);
            n.col.o2.fill(depth);
            n.col.no3 = n.col.sigma(); // the same on each layer everywhere
        }
        let total = |s: &Section| s.nodes.iter()
            .map(|n| n.width_km * crate::model::inventory(&n.col, &n.col.o2)).sum::<f64>();
        let before = total(&s);
        let spread = |s: &Section| s.nodes[4].col.o2[40] - s.nodes[3].col.o2[40];
        let (apart, start) = (spread(&s), s.nodes[3].col.no3.clone());
        for _ in 0..183 { s.mix_along_layers(s.dt); } // one year
        assert!(spread(&s) < 0.5 * apart, "hardly mixed: {}", spread(&s) / apart);
        assert!((total(&s) / before - 1.0).abs() < 1e-9);
        for n in &s.nodes {
            assert!(n.col.dic.iter().all(|v| (v - 2000.0).abs() < 1e-6), "{}", n.name);
        }
        for (a, b) in s.nodes[3].col.no3.iter().zip(&start) {
            assert!((a - b).abs() < 0.05, "layer moved: {b} to {a}");
        }
    }
}
