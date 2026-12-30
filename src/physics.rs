//! Physical processes: density-dependent vertical mixing (implicit
//! diffusion), convective adjustment, surface forcing and air-sea gas
//! exchange, the Bosphorus inflow plume, and Rim-Current exchange.

use crate::config::{Forcing, Params};
use crate::eos;
use crate::state::{Column, ColumnKind};

pub const SECONDS_PER_YEAR: f64 = 31_557_600.0;

/// Seasonal mixed-layer depth (m). Winter cooling + wind deepen it;
/// the basin rarely convects below ~90 m because the halocline caps it.
pub fn mixed_layer_depth(f: &Forcing, p: &Params, kind: ColumnKind) -> f64 {
    if kind.is_shelf_like() {
        (10.0 + 75.0 * p.mixing * f.winter).min(80.0)
    } else {
        // Freshwater/brackish lake phase: no halocline cap, winter
        // cooling toward the 4C density maximum convects deeply
        // (the ventilation that keeps a deep lake oxygenated).
        // Vanishes as surface salinity approaches modern.
        let lake = (8.0 - p.surface_sal).max(0.0) * 95.0 * f.winter;
        // Cold winters mix deeper than mild ones.
        let depth = 28.0 * (1.0 + 0.5 * (cold_formed(p) - 1.0)).clamp(0.3, 2.0);
        12.0 + depth * p.mixing * f.winter.powf(0.7) + lake
    }
}

/// Interior diffusivity without stratification, m2/s: far below the surface,
/// and what the upper layers add. N2 (1/s2) at which it is halved.
/// (All three fitted, with the plume constants below, to the salinity and
/// temperature of the World Ocean Database casts of 1985-1999, D89.)
const KZ_DEEP: f64 = 5.3e-6;
const KZ_UPPER: f64 = 4.3e-5;
const KZ_N2: f64 = 6.7e-5;

/// Mean depth of the halocline (salinity 20.5) in the casts of 1985-1999,
/// m, from which mixing and the Bosphorus plume were fitted.
pub const FITTED_AT_HALOCLINE_M: f64 = 116.7;
/// The same for its top (salinity 19.0), m.
pub const FITTED_AT_HALOCLINE_TOP_M: f64 = 70.7;

/// How far the density layers lie above their place in those casts, m; 0
/// without a record. Mixing and the plume belong to the layers, not to a depth,
/// and move with them. At fixed depths, layers that rose met stronger mixing and
/// less upwelling and sank back, so `heave` had to lift them again and
/// again, which hauled sulfide up through the layers (D106).
fn layer_rise(p: &Params) -> f64 {
    p.halocline_m.map_or(0.0, |depth| FITTED_AT_HALOCLINE_M - depth)
}

/// Vertical eddy diffusivity at interfaces, m2/yr.
///
/// Interior values follow microstructure observations (Gregg &
/// Yakushev; Zatsepin et al.): ~2-6e-5 m2/s in the Cold Intermediate
/// Layer, falling to 1-4e-6 m2/s below it, suppressed where the
/// Brunt-Vaisala frequency is large. The mixed layer is homogenised
/// with a large Kz, and Rim-Current eddies add diffusivity across
/// the chemocline.
pub fn kz_interfaces(col: &Column, f: &Forcing, p: &Params, kind: ColumnKind) -> Vec<f64> {
    let shelf = kind.is_shelf_like();
    let sigma = col.sigma();
    let n2 = eos::n2_interfaces(&col.grid.z, &sigma);
    let mld = mixed_layer_depth(f, p, kind);
    let n = col.grid.n();
    let shape = &col.grid.shape;
    let upper = KZ_UPPER * (-layer_rise(p) / crate::grid::UPPER_KZ_REACH_M).exp();
    let mut kz = vec![0.0; n + 1];
    for i in 0..=n {
        let z = col.grid.z_face[i];
        let mut k = if shelf {
            // Shelf: weaker background, strong summer thermocline cap.
            let cap = 1.0 - 0.96 * f.summer * shape.thermocline[i];
            (1.2e-6 + 7.0e-6 * shape.shelf_kz[i]) * cap
        } else {
            (KZ_DEEP + upper * shape.cil_kz[i]) / (1.0 + n2[i].max(0.0) / KZ_N2)
        };
        k *= p.kz_scale; // ensemble uncertainty on interior mixing
        if z < mld {
            k = k.max(2.5e-4 * p.mixing);
        }
        if !shelf {
            // Geothermal heating keeps the bottom ~450 m well mixed
            // (Murray et al. 1991).
            if z > 1750.0 { k = k.max(1.0e-4); }
            k += p.rim * 0.2e-6 * shape.rim_kz[i];
        }
        kz[i] = k * SECONDS_PER_YEAR; // m2/s -> m2/yr
    }
    kz
}

/// Implicit (backward-Euler) vertical diffusion for one field.
/// Unconditionally stable, conservative, no-flux boundaries.
pub fn diffuse_implicit(grid: &crate::grid::Grid, kz: &[f64], dt: f64, field: &mut [f64]) {
    let (cp, denom) = thomas_factor(grid, kz, dt);
    let mut dp = vec![0.0; grid.n()];
    thomas_solve(grid, kz, dt, &cp, &denom, field, &mut dp);
}

/// Thomas-algorithm factorisation of the diffusion matrix. The matrix
/// depends only on grid/Kz/dt, so all seven tracers share one
/// factorisation per step (identical arithmetic, ~7x less work).
fn thomas_factor(grid: &crate::grid::Grid, kz: &[f64], dt: f64) -> (Vec<f64>, Vec<f64>) {
    let n = grid.n();
    let (dz, z) = (&grid.dz, &grid.z);
    let mut cp = vec![0.0; n];
    let mut denom = vec![0.0; n]; // b[i] - a[i]*cp[i-1]
    for i in 0..n {
        let k_up = if i == 0 { 0.0 } else { kz[i] / (z[i] - z[i - 1]) };
        let k_dn = if i == n - 1 { 0.0 } else { kz[i + 1] / (z[i + 1] - z[i]) };
        let a = -dt * k_up / dz[i];
        let c = -dt * k_dn / dz[i];
        let b = 1.0 - a - c;
        denom[i] = if i == 0 { b } else { b - a * cp[i - 1] };
        cp[i] = if i < n - 1 { c / denom[i] } else { 0.0 };
    }
    (cp, denom)
}

fn thomas_solve(grid: &crate::grid::Grid, kz: &[f64], dt: f64,
                cp: &[f64], denom: &[f64], field: &mut [f64],
                dp: &mut [f64]) {
    let n = grid.n();
    let (dz, z) = (&grid.dz, &grid.z);
    dp[0] = field[0] / denom[0];
    for i in 1..n {
        let a = -dt * (kz[i] / (z[i] - z[i - 1])) / dz[i];
        dp[i] = (field[i] - a * dp[i - 1]) / denom[i];
    }
    field[n - 1] = dp[n - 1];
    for i in (0..n - 1).rev() {
        field[i] = dp[i] - cp[i] * field[i + 1];
    }
}

pub fn diffuse_all(col: &mut Column, kz: &[f64], dt: f64) {
    let (cp, denom) = thomas_factor(&col.grid, kz, dt);
    let mut dp = vec![0.0; col.grid.n()];
    let (grid, fields) = col.split_mut();
    for field in fields {
        thomas_solve(grid, kz, dt, &cp, &denom, field, &mut dp);
    }
}

/// Convective adjustment: wherever denser water sits above lighter
/// water, mix the pair (volume-weighted) until stable. This is what
/// forms the Cold Intermediate Layer in winter.
///
/// Unstable neighbours are merged into blocks that keep growing until
/// the profile is stable (pool-adjacent-violators), so one pass gives
/// the fully adjusted column and conserves every tracer.
pub fn convective_adjustment(col: &mut Column) {
    struct Block { lo: usize, vol: f64, t: f64, s: f64, sigma: f64 }
    let n = col.grid.n();
    let mut stack: Vec<Block> = Vec::with_capacity(n);
    for i in 0..n {
        let (t, s) = (col.temp[i], col.sal[i]);
        let mut b = Block { lo: i, vol: col.grid.dz[i], t, s,
                            sigma: eos::sigma_theta(t, s) };
        while let Some(top) = stack.last() {
            if top.sigma <= b.sigma + 1e-5 { break; }
            let vol = top.vol + b.vol;
            let t = (top.t * top.vol + b.t * b.vol) / vol;
            let s = (top.s * top.vol + b.s * b.vol) / vol;
            b = Block { lo: top.lo, vol, t, s, sigma: eos::sigma_theta(t, s) };
            stack.pop();
        }
        stack.push(b);
    }
    if stack.len() == n { return; }
    for (k, b) in stack.iter().enumerate() {
        let hi = stack.get(k + 1).map_or(n, |next| next.lo);
        if hi - b.lo < 2 { continue; }
        let (grid, fields) = col.split_mut();
        let dz = &grid.dz[b.lo..hi];
        for field in fields {
            let cells = &mut field[b.lo..hi];
            let mean = cells.iter().zip(dz).map(|(c, h)| c * h).sum::<f64>() / b.vol;
            cells.fill(mean);
        }
    }
}

/// Surface boundary forcing: SST relaxation, freshwater/salinity
/// relaxation, and air-sea O2 exchange (Garcia & Gordon solubility,
/// Wanninkhof piston velocity).
pub fn surface_forcing(col: &mut Column, f: &Forcing, p: &Params, dt: f64, kind: ColumnKind) {
    let shelf = kind.is_shelf_like();
    let dz0 = col.grid.dz[0];
    // Heat and freshwater fluxes are distributed over the mixed layer
    // (turbulent transport), strongest at the surface. In winter this
    // cools the whole layer that becomes the Cold Intermediate Layer.
    let mld = mixed_layer_depth(f, &crate::config::Params::default(), kind);
    let s_target = if shelf { p.surface_sal - 1.9 - 1.4 * (f.danube - 1.0) } else { p.surface_sal - 0.3 * (f.danube - 1.0) };
    for i in 0..col.grid.n() {
        let z = col.grid.z[i];
        if z > mld + 15.0 { break; }
        let w = (-z / mld.max(10.0)).exp();
        let kt = 1.0 - (-dt * 26.0 * w).exp();
        col.temp[i] += kt * (f.sst - col.temp[i]);
        // Freshwater forcing is a surface flux: confine salinity
        // relaxation to the upper half of the mixed layer so winter
        // mixing does not dilute the halocline (observed S at 100 m
        // is 21.3; a deep-distributed relaxation gave 18.9).
        let ws = (-z / (0.5 * mld).max(8.0)).exp();
        let ks = 1.0 - (-dt * 4.0 * ws).exp();
        col.sal[i] += ks * (s_target - col.sal[i]);
    }
    // Gas exchange.
    let osat = eos::o2_saturation_umol_kg(col.temp[0], col.sal[0]);
    let kw = eos::piston_velocity_m_day(f.wind, col.temp[0]) * 365.25; // m/yr
    let kg = 1.0 - (-dt * kw / dz0).exp();
    col.o2[0] += kg * (osat - col.o2[0]);
    // Air-sea CO2 exchange: flux from the pCO2 gradient, Wanninkhof
    // piston velocity. DIC changes; alkalinity does not.
    let carb = crate::carbonate::solve(col.dic[0], col.alk[0], col.temp[0],
                                        col.sal[0], col.h2s[0], col.nh4[0]);
    let kw_co2 = crate::carbonate::co2_piston_velocity_m_day(f.wind, col.temp[0])
        * 365.25; // m/yr
    // dDIC/dt = kw * K0 * (pCO2_atm - pCO2_sw) / dz, umol/kg/yr.
    // Linearised-implicit in DIC (pCO2_sw rises ~Revelle-factor times
    // faster than DIC), so the 30-day paleo step cannot overshoot.
    let k0 = crate::carbonate::co2_solubility(col.temp[0], col.sal[0]);
    let rate = dt * kw_co2 / dz0 * k0;
    col.dic[0] += rate * (p.co2_ppm - carb.pco2_uatm)
        / (1.0 + rate * carb.dpco2_ddic.max(0.0));
}

/// Two-layer hydraulic exchange factor relative to modern geometry.
/// Maximal-exchange scaling Q ~ width * sill_depth^1.5 * sqrt(g'),
/// g' from the Marmara-Black Sea density contrast (S 38.5 vs basin
/// surface salinity). Returns 1.0 for modern sill/width/salinity.
pub fn hydraulic_factor(p: &Params) -> f64 {
    let g_prime = (38.5 - p.surface_sal).max(0.0) / (38.5 - 18.1);
    (p.strait_width_m / 700.0)
        * (p.sill_depth_m.max(0.0) / 35.0).powf(1.5)
        * g_prime.sqrt()
}

/// Mediterranean water spread over the basin area: 310 km3/yr over
/// 436,000 km2, m/yr.
const MED_INFLOW_M_YR: f64 = 0.71;
/// Share of the inflow that gets through the permanent halocline; the
/// rest mixes away in the upper layer. (Calibrated.)
const BELOW_HALOCLINE: f64 = 0.45;
/// Dilution of the densest, deepest-reaching plume water today.
/// (Calibrated; it fixes the deep salinity near 22.3.)
const MIN_DILUTION: f64 = 4.47;
/// Share of the plume volume in the deep limb, below 300 m. (Calibrated;
/// a larger share shoals the chemocline over centuries.)
const DEEP_SHARE: f64 = 0.33;
/// The least diluted water runs deepest: the Mediterranean share of the
/// deep limb is lower by this fraction at its top than at the bed. Water
/// detrained higher up is then never denser than the water below it.
const DEEP_LIMB_SPREAD: f64 = 0.04;
/// Peak rate at which Rim-Current eddies renew oxygen below the Cold
/// Intermediate Layer, 1/yr. (Calibrated on the observed oxycline and on
/// the oxygen record of 1955-2021, D91, D107, D108, D112, D116.)
const PERIPHERAL_RATE: f64 = 0.122;
/// Depth of the deep end of the mixing line that this water lies on, m. Between 160
/// and 250 m the choice makes no difference (D113).
const MIXING_LINE_TO_M: f64 = 200.0;
/// Extra eddy renewal per unit of surface salinity above `SALT_REFERENCE`, as a
/// share of today's: saltier winter water is denser, so it reaches denser layers
/// however mild the winter. (Fitted to the oxygen on density layers, D115, D116.)
const SALT_RENEWAL: f64 = 3.7;
/// Surface salinity that `PERIPHERAL_RATE` belongs to, the default of `Params`.
const SALT_REFERENCE: f64 = 18.1;
/// Density, sigma-t, that winter water reaches in the open sea today, and the
/// width of the bell curve by which the effect of salt fades below that (D115).
/// An exponential fades too fast at sigma-t 15.0-15.6 and too slowly where
/// sulfide starts. (Fitted to the oxygen on density layers, D116; the water
/// itself sinks to 14.8 at most, eddies must carry its oxygen on.)
const WINTER_REACH: f64 = 14.4;
const WINTER_REACH_FADE: f64 = 0.75;
/// Oxygen in newly formed cold intermediate water, umol/kg (290-300
/// observed, Yakushev et al.).
const CIL_O2: f64 = 290.0;
/// Heat deficit of today's coldest surface water (7 degC) against the
/// 8.35 degC that bounds the Cold Intermediate Layer (Capet et al. 2020).
const WINTER_DEFICIT: f64 = 1.35;
/// Winter-to-winter spread of surface temperature, degC, the same as in
/// the variable-weather years of `model.rs`.
const WINTER_SPREAD: f64 = 1.3;
/// Properties of the inflow at the strait, in `Column::fields_mut`
/// order (T, S, O2, H2S, NO3, NH4, PO4, Mn2, MnO2, Fe2, FeOx, DIC, TA,
/// S0, CH4, Si).
const MED_WATER: [f64; 16] = [14.0, 36.0, 200.0, 0.0, 5.0, 0.0, 0.25, 0.0,
                              0.0, 0.0, 0.0, 2350.0, 2580.0, 0.0, 0.0, 6.0];

/// Bosphorus inflow plume and the upwelling that closes it.
///
/// Mediterranean water (S~36 past the strait) sinks down the slope and
/// entrains several times its volume of cold intermediate water. The
/// mixture detrains into the interior, and the whole column above
/// upwells to make room. Volume, salt and every tracer are carried by
/// the same flow, so the halocline, the ~400-yr deep residence time and
/// the oxygen the plume delivers follow from one set of fluxes.
///
/// Two limbs: an upper one that detrains where it is neutrally buoyant
/// (its Mediterranean share is set by the ambient salinity), and a deep
/// one close to minimum dilution that reaches the abyss and sets deep S.
pub fn bosphorus_plume(col: &mut Column, p: &Params, dt: f64) {
    bosphorus_plume_share(col, p, 1.0, dt);
}

/// The same with `share` times the inflow per area. The share changes the
/// amount only: how far the plume is diluted depends on the whole inflow.
pub fn bosphorus_plume_share(col: &mut Column, p: &Params, share: f64, dt: f64) {
    let strength = p.bosphorus * hydraulic_factor(p);
    if strength <= 0.0 { return; }
    let n = col.grid.n();
    let dz = col.grid.dz.clone();
    let shape = &col.grid.shape;
    let weight: f64 = (0..n).map(|i| shape.entrain[i] * dz[i]).sum();
    if weight <= 0.0 { return; }
    let entrain: Vec<f64> = (0..n).map(|i| shape.entrain[i] * dz[i] / weight).collect();
    let s_cil: f64 = (0..n).map(|i| entrain[i] * col.sal[i]).sum();
    let s_med = MED_WATER[1];
    // Line-plume scaling: entrained volume grows with the cube root of
    // the buoyancy flux, so a stronger inflow is diluted less.
    let g_ratio = (38.5 - p.surface_sal).max(0.0) / (38.5 - 18.1);
    let dilution = (MIN_DILUTION * strength.powf(-2.0 / 3.0) * g_ratio.cbrt())
        .clamp(1.5, 10.0);
    let m_max = 1.0 / dilution;
    // Plume water much denser than the deep water meets no halocline
    // that could hold it up: all of it runs to the bed. This is how the
    // basin fills after the reconnection; at steady state it is off.
    let s_mix = m_max * s_med + (1.0 - m_max) * s_cil;
    let sinking = ((s_mix - col.sal[n - 1] - 0.4) / 1.0).clamp(0.0, 1.0);
    let below = BELOW_HALOCLINE + (1.0 - BELOW_HALOCLINE) * sinking;
    let deep_share = DEEP_SHARE + (1.0 - DEEP_SHARE) * sinking;
    let total = share * strength * below * MED_INFLOW_M_YR * dilution;
    // Detrainment (m/yr) and Mediterranean share per cell.
    let rise = layer_rise(p);
    let mut inj = vec![(0.0, 0.0); n];
    let mut o2_kept = vec![1.0; n];
    let mut entrained = 0.0;
    for i in 0..n {
        // The upper limb spreads at its own density, wherever that lies.
        let here = col.grid.interp(&shape.plume_upper, col.grid.z[i] + rise);
        let upper = total * (1.0 - deep_share) * here * dz[i];
        let deep = total * deep_share * shape.plume_deep[i] * dz[i];
        let m_deep = m_max * (1.0 - DEEP_LIMB_SPREAD * (1.0 - sinking) * shape.plume_dilute[i]);
        let neutral = ((col.sal[i] - s_cil) / (s_med - s_cil)).clamp(0.0, m_max);
        let q = upper + deep;
        if q > 0.0 {
            inj[i] = (q, (upper * neutral + deep * m_deep) / q);
            // The deep limb loses its oxygen on the way down through
            // sulfidic water.
            o2_kept[i] = upper / q;
            entrained += q * (1.0 - inj[i].1);
        }
    }
    for (j, (&c_med, field)) in MED_WATER.iter().zip(col.fields_mut()).enumerate() {
        let c_cil: f64 = (0..n).map(|i| entrain[i] * field[i]).sum();
        // Implicit upwind upwelling from the bed; w is the volume flux
        // through the lower face. Entrainment takes water at the
        // cell's own concentration, so it only changes w.
        let (mut w, mut below) = (0.0, 0.0);
        for i in (0..n).rev() {
            let (q, m) = inj[i];
            let kept = if j == 2 { o2_kept[i] } else { 1.0 };
            let c_in = kept * (m * c_med + (1.0 - m) * c_cil);
            field[i] = (field[i] * dz[i] + dt * (w * below + q * c_in))
                / (dz[i] + dt * (w + q));
            w = (w + q - entrained * entrain[i]).max(0.0);
            below = field[i];
        }
    }
}

/// Salinity that marks the middle of the halocline.
const HALOCLINE_SALINITY: f64 = 20.5;
/// Salinity at the top of the halocline.
const HALOCLINE_TOP_SALINITY: f64 = 19.0;
/// Depth from which the water takes part in that rise, m.
const HEAVE_FROM_M: f64 = 10.0;
/// Time in which the halocline is brought to its recorded depth, years.
const HEAVE_YR: f64 = 1.0;

/// Depth at which the salinity first exceeds `sal`, m; the bed if nowhere.
pub fn salinity_depth(col: &Column, sal: f64) -> f64 {
    let z = &col.grid.z;
    let Some(i) = (1..col.grid.n()).find(|&i| col.sal[i] > sal) else {
        return col.grid.depth_max;
    };
    let t = (sal - col.sal[i - 1]) / (col.sal[i] - col.sal[i - 1]);
    z[i - 1] + t.max(0.0) * (z[i] - z[i - 1])
}

/// Rise and fall of the density layers. Wind-driven circulation lifts the
/// layers of the deep basin by tens of metres; a single column cannot
/// produce that, so it follows the record at two salinities, the halocline
/// and its top (D89, D94). Every tracer moves with the water: at a given
/// density nothing changes. The water comes from and goes to the basin
/// margin at its own depth, so column totals do change.
pub fn heave(col: &mut Column, p: &Params, dt: f64) {
    let (Some(target), Some(top_target)) = (p.halocline_m, p.halocline_top_m) else { return };
    let (deep, top) = (salinity_depth(col, HALOCLINE_SALINITY),
                       salinity_depth(col, HALOCLINE_TOP_SALINITY));
    lift(col, rise_speed(deep, target), rise_speed(top, top_target), dt);
}

/// Upward velocity, m/yr, that brings a layer to its recorded depth.
pub fn rise_speed(depth: f64, target: f64) -> f64 {
    ((depth - target) / HEAVE_YR).clamp(-30.0, 30.0)
}

/// Move the water up at `w_deep` in the middle of the halocline and at
/// `w_top` at its top, m/yr.
pub fn lift(col: &mut Column, w_deep: f64, w_top: f64, dt: f64) {
    let (deep, top) = (salinity_depth(col, HALOCLINE_SALINITY),
                       salinity_depth(col, HALOCLINE_TOP_SALINITY));
    let (grid, fields) = col.split_mut();
    let z = &grid.z;
    // Linear between the two, fading out to 10 m and from 400 to 1000 m.
    let w: Vec<f64> = z.iter().map(|&z| {
        if z >= deep {
            w_deep * ((1000.0 - z) / 600.0).clamp(0.0, 1.0)
        } else if z > top {
            w_top + (w_deep - w_top) * (z - top) / (deep - top)
        } else {
            w_top * ((z - HEAVE_FROM_M) / (top - HEAVE_FROM_M).max(5.0)).clamp(0.0, 1.0)
        }
    }).collect();
    for f in fields {
        // Upwind: each cell takes from the side the water comes from, and
        // from values not yet changed in this step.
        let mut above = f[0];
        for i in 0..z.len() {
            let old = f[i];
            if w[i] > 0.0 && i + 1 < z.len() {
                f[i] += dt * w[i] * (f[i + 1] - old) / (z[i + 1] - z[i]);
            } else if w[i] < 0.0 && i > 0 {
                f[i] += dt * w[i] * (old - above) / (z[i] - z[i - 1]);
            }
            above = old;
        }
    }
}

/// Rim-Current / eddy exchange between shelf and basin columns.
/// Approximately volume-conservative: what the shelf gains, the
/// basin loses, scaled by the shelf:basin layer-volume ratio.
pub fn rim_exchange(shelf: &mut Column, basin: &mut Column, p: &Params, dt: f64) {
    exchange_columns(shelf, basin, p, dt, 0.18, 1.0);
    eddy_ventilation(basin, p, dt);
}

/// Peripheral ventilation: Rim-Current eddies and anticyclones inject
/// oxygenated CIL/shelf water laterally into the basin interior just
/// below the CIL (observed O2 intrusions in the suboxic zone,
/// Glazer et al. 2006). The fitted rate is a small part
/// of what the too shallow halocline before D89 needed.
///
/// Most of that oxygen is brought down by winter cooling, so the rate
/// follows the amount of cold water formed; winters milder than today's keep
/// `Params::winterless_share` of it. Salt makes winter water dense as well: where
/// the surface salinity follows the record, the rate of the upper layers rises
/// and falls with it (D115).
///
/// The same water brings its temperature. It is a mix of the cold core and the
/// deep water, on the straight line between the two in temperature and salinity,
/// where the casts lie (D113). Salinity changes with it so that density does not.
pub fn eddy_ventilation(basin: &mut Column, p: &Params, dt: f64) {
    let cold = cold_formed(p);
    let share = if cold < 1.0 { p.winterless_share } else { 0.0 };
    let supply = share + (1.0 - share) * cold;
    let salt = if p.halocline_m.is_some() { SALT_RENEWAL * (p.surface_sal - SALT_REFERENCE) } else { 0.0 };
    let sigma = basin.sigma();
    let deep = basin.grid.index_at(MIXING_LINE_TO_M);
    let core = (0..=deep).min_by(|&a, &b| basin.temp[a].total_cmp(&basin.temp[b])).unwrap_or(0);
    let (t_core, s_core) = (basin.temp[core], basin.sal[core]);
    let (t_span, s_span) = (basin.temp[deep] - t_core, basin.sal[deep] - s_core);
    for i in 0..basin.grid.n() {
        let reach = (-((sigma[i] - WINTER_REACH) / WINTER_REACH_FADE).max(0.0).powi(2)).exp();
        let rate = p.rim * PERIPHERAL_RATE * (supply + salt * reach).max(0.0)
            * basin.grid.shape.peripheral[i];
        if rate <= 0.0 { continue; }
        let k = 1.0 - (-dt * rate).exp();
        basin.o2[i] += k * (CIL_O2 - basin.o2[i]);
        // Without a halocline, as in the lake of the paleo runs, there is no line.
        if i <= core || i >= deep || s_span < 0.5 { continue; }
        let (t, s) = (basin.temp[i], basin.sal[i]);
        let line = t_core + t_span * ((s - s_core) / s_span).clamp(0.0, 1.0);
        let warmed = t + k * (line - t);
        let sigma = eos::sigma_theta(warmed, s);
        let per_salt = (eos::sigma_theta(warmed, s + 0.01) - sigma) / 0.01;
        basin.temp[i] = warmed;
        basin.sal[i] = s + (eos::sigma_theta(t, s) - sigma) / per_salt;
    }
}

/// This winter's cold water relative to today: the record if there is one,
/// otherwise the mean for the warming. The record is negative for winters too
/// warm to form any (`COLD_CONTENT` in config.rs).
pub fn cold_formed(p: &Params) -> f64 {
    p.cold_formed.map_or_else(|| cold_water_formation(p.warming), |c| c.max(0.0))
}

/// Surface-temperature offset of a winter that forms `formed` times
/// today's cold water, degC: the inverse of the mean heat deficit.
pub fn winter_offset(formed: f64) -> f64 {
    WINTER_DEFICIT - formed * mean_deficit(WINTER_DEFICIT)
}

/// Mean of max(0, x) for winters spread around x.
fn mean_deficit(x: f64) -> f64 {
    let s = WINTER_SPREAD * 3f64.sqrt() / std::f64::consts::PI;
    s * (x / s).exp().ln_1p()
}

/// Cold intermediate water formed per winter relative to today (1.0 at
/// no warming): the mean heat deficit over many winters. Winters differ,
/// so formation fades out with warming instead of stopping at a threshold.
pub fn cold_water_formation(warming: f64) -> f64 {
    mean_deficit(WINTER_DEFICIT - warming) / mean_deficit(WINTER_DEFICIT)
}

/// Exchange between two columns at matching depths, approximately
/// volume-conservative via `vol_ratio`; `strength` scales the rate
/// (Bulgarian coast <-> basin is weaker than Danube shelf <-> basin).
pub fn exchange_columns(shelf: &mut Column, basin: &mut Column, p: &Params,
                        dt: f64, vol_ratio: f64, strength: f64) {
    for i in 0..shelf.grid.n() {
        let z = shelf.grid.z[i];
        let k = strength * ((0.10 + 0.75 * p.rim) * shelf.grid.shape.lateral[i] + 0.02 + 0.03 * p.rim);
        let frac = 1.0 - (-dt * k).exp();
        let j = basin.grid.index_at(z);
        macro_rules! exchange {
            ($field:ident) => {{
                let delta = frac * (basin.$field[j] - shelf.$field[i]);
                shelf.$field[i] += delta;
                basin.$field[j] -= delta * vol_ratio * shelf.grid.dz[i] / basin.grid.dz[j];
            }};
        }
        exchange!(temp);
        exchange!(sal);
        exchange!(o2);
        exchange!(h2s);
        exchange!(mno2);
        exchange!(feox);
        exchange!(no3);
        exchange!(nh4);
        exchange!(po4);
        exchange!(mn2);
        exchange!(fe2);
        exchange!(dic);
        exchange!(alk);
        exchange!(s0);
        exchange!(ch4);
        exchange!(si);
        exchange!(zoo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::inventory;

    #[test]
    fn plume_keeps_a_uniform_tracer_uniform() {
        // Water in = water out at every depth: a tracer that is the same
        // in the sea and in the inflow must not change anywhere.
        let mut c = Column::basin_modern();
        c.dic.fill(MED_WATER[11]);
        for _ in 0..200 { bosphorus_plume(&mut c, &Params::default(), 2.0 / 365.25); }
        for v in &c.dic { assert!((v - MED_WATER[11]).abs() < 1e-6 * v, "{v}"); }
    }

    #[test]
    fn plume_adds_the_salt_of_the_inflow() {
        let mut c = Column::basin_modern();
        let before = inventory(&c, &c.sal);
        for _ in 0..183 { bosphorus_plume(&mut c, &Params::default(), 2.0 / 365.25); }
        // A share of 0.71 m/yr at S ~36-38 arrives, water at S ~18-21 leaves.
        let gain = (inventory(&c, &c.sal) - before) * 1000.0;
        assert!((3.0..15.0).contains(&gain), "{gain} m of salinity per year");
    }

    #[test]
    fn eddies_change_temperature_but_not_density() {
        let mut c = Column::basin_modern();
        let core = (0..40).min_by(|&a, &b| c.temp[a].total_cmp(&c.temp[b])).unwrap();
        c.temp[core] -= 1.5; // a cold winter
        let before = c.clone();
        for _ in 0..183 { eddy_ventilation(&mut c, &Params::default(), 2.0 / 365.25); }
        for (a, b) in before.sigma().iter().zip(c.sigma()) { assert!((a - b).abs() < 1e-4, "{a} {b}"); }
        let below = core + 5;
        assert!(c.temp[below] < before.temp[below] - 0.01, "{} {}", c.temp[below], before.temp[below]);
        assert_eq!(c.temp[core], before.temp[core]);
    }

    #[test]
    fn a_saltier_surface_renews_the_upper_layers_most() {
        let gain = |surface_sal: f64| {
            let mut c = Column::basin_modern();
            let sigma = c.sigma();
            let before = c.o2.clone();
            let p = Params { surface_sal, cold_formed: Some(0.0), halocline_m: Some(100.0), ..Params::default() };
            eddy_ventilation(&mut c, &p, 0.1);
            let on = |layer: f64| {
                let i = (0..sigma.len()).find(|&i| sigma[i] > layer).unwrap();
                (c.o2[i] - before[i]) / (CIL_O2 - before[i])
            };
            (on(14.7), on(15.8))
        };
        let (fresh, salty) = (gain(18.1), gain(18.8));
        assert!(salty.0 > 3.0 * fresh.0, "{fresh:?} {salty:?}");
        assert!(salty.1 / fresh.1 < 0.5 * salty.0 / fresh.0, "{fresh:?} {salty:?}");
    }

    #[test]
    fn convection_conserves_and_leaves_no_instability() {
        let mut c = Column::basin_modern();
        for i in 0..12 { c.temp[i] = 4.0; c.sal[i] = 20.5 - 0.1 * i as f64; }
        let before = [inventory(&c, &c.temp), inventory(&c, &c.sal), inventory(&c, &c.o2)];
        convective_adjustment(&mut c);
        let after = [inventory(&c, &c.temp), inventory(&c, &c.sal), inventory(&c, &c.o2)];
        for (a, b) in before.iter().zip(&after) { assert!((a - b).abs() < 1e-9 * a.abs()); }
        for i in 1..c.grid.n() {
            let up = crate::eos::sigma_theta(c.temp[i - 1], c.sal[i - 1]);
            let dn = crate::eos::sigma_theta(c.temp[i], c.sal[i]);
            assert!(dn >= up - 1e-6, "unstable at {i}");
        }
    }
}
