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
        12.0 + 50.0 * p.mixing * f.winter.powf(0.7) + lake
    }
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
    let mut kz = vec![0.0; n + 1];
    for i in 0..=n {
        let z = col.grid.z_face[i];
        let mut k = if shelf {
            // Shelf: weaker background, strong summer thermocline cap.
            let cap = 1.0 - 0.96 * f.summer * (-((z - 22.0) / 16.0).powi(2)).exp();
            (1.2e-6 + 7.0e-6 * (-z / 40.0).exp()) * cap
        } else {
            (0.8e-6 + 2.4e-5 * (-z / 70.0).exp()) / (1.0 + n2[i].max(0.0) / 3.0e-5)
        };
        k *= p.kz_scale; // ensemble uncertainty on interior mixing
        if z < mld {
            k = k.max(2.5e-4 * p.mixing);
        }
        if !shelf {
            k += p.rim * 0.8e-6 * (-((z - 175.0) / 85.0).powi(2)).exp();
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
    let grid = col.grid.clone();
    let mut dp = vec![0.0; grid.n()];
    for field in [&mut col.temp, &mut col.sal, &mut col.o2, &mut col.h2s,
                  &mut col.no3, &mut col.nh4, &mut col.po4, &mut col.mn2,
                  &mut col.mno2, &mut col.fe2, &mut col.feox,
                  &mut col.dic, &mut col.alk,
                  &mut col.s0, &mut col.ch4,
                  &mut col.si] { // zoo swims: not diffused
        thomas_solve(&grid, kz, dt, &cp, &denom, field, &mut dp);
    }
}

/// Convective adjustment: wherever denser water sits above lighter
/// water, mix the pair (volume-weighted) until stable. This is what
/// forms the Cold Intermediate Layer in winter.
pub fn convective_adjustment(col: &mut Column) {
    let n = col.grid.n();
    // Decisions within a sweep use the density snapshot from the sweep
    // start (as before); only cells mixed in a sweep need their
    // density refreshed for the next sweep. Identical results, far
    // fewer EOS evaluations in winter.
    let mut sigma = col.sigma();
    let mut changed = vec![false; n];
    for _ in 0..40 {
        let mut any = false;
        for i in 0..n - 1 {
            if sigma[i] > sigma[i + 1] + 1e-5 {
                any = true;
                changed[i] = true;
                changed[i + 1] = true;
                let (w0, w1) = (col.grid.dz[i], col.grid.dz[i + 1]);
                for field in [&mut col.temp, &mut col.sal, &mut col.o2, &mut col.h2s,
                              &mut col.no3, &mut col.nh4, &mut col.po4,
                              &mut col.mn2, &mut col.mno2, &mut col.fe2,
                              &mut col.feox, &mut col.dic, &mut col.alk,
                  &mut col.s0, &mut col.ch4,
                  &mut col.si] { // zoo swims: not diffused
                    let m = (field[i] * w0 + field[i + 1] * w1) / (w0 + w1);
                    field[i] = m;
                    field[i + 1] = m;
                }
            }
        }
        if !any { break; }
        for i in 0..n {
            if changed[i] {
                sigma[i] = eos::sigma_theta(col.temp[i], col.sal[i]);
                changed[i] = false;
            }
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
    // Buffering is implicit: pCO2_sw responds weakly to DIC, so the
    // effective equilibration is ~Revelle-factor times slower than
    // the raw piston rate.
    let k0 = crate::carbonate::co2_solubility(col.temp[0], col.sal[0]);
    col.dic[0] += dt * kw_co2 / dz0 * k0 * (p.co2_ppm - carb.pco2_uatm);
}

/// Bosphorus inflow plume. Lower-layer inflow is ~310 km3/yr of
/// S~38.5, T~14.5 water; it entrains ambient Black Sea water as it
/// descends the slope, so what actually intrudes into the interior
/// is a diluted plume (S~23, T~9.3) spreading at its neutral-density
/// depth, with a weaker upper intrusion. Modelled as relaxation
/// toward plume properties with a depth-dependent rate whose
/// integral gives a deep renewal time of several centuries.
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

pub fn bosphorus_plume(col: &mut Column, p: &Params, dt: f64) {
    // (T, S, O2, NO3, NH4, PO4, H2S, Mn2, MnO2, Fe2, FeOx, DIC, Alk)
    // of the diluted plume: Mediterranean water is metal-poor and
    // lower-alkalinity than Black Sea deep water.
    let target = [9.3, 23.05, 35.0, 4.0, 20.0, 3.0, 0.0,
                  0.2, 0.0, 0.0, 0.0, 3200.0, 3400.0, 0.0, 0.0, 30.0, 0.0];
    for i in 0..col.grid.n() {
        let z = col.grid.z[i];
        let rate = p.bosphorus * hydraulic_factor(p) * (0.0016 * (-((z - 650.0) / 420.0).powi(2)).exp()
             + 0.0030 * (-((z - 140.0) / 65.0).powi(2)).exp());
        if rate <= 0.0 { continue; }
        // Salt/heat are conservative along the plume path; oxygen and
        // reduced species are consumed/produced en route, so the
        // chemical relaxation is weaker than the physical one. This
        // separation is what lets the halocline stay sharp (observed
        // S 21.3 at 100 m) without ventilating the chemocline away.
        let k_phys = 1.0 - (-dt * rate * 4.0).exp();
        let k_chem = 1.0 - (-dt * rate).exp();
        let fields = [&mut col.temp, &mut col.sal, &mut col.o2, &mut col.no3,
                      &mut col.nh4, &mut col.po4, &mut col.h2s, &mut col.mn2,
                      &mut col.mno2, &mut col.fe2, &mut col.feox,
                      &mut col.dic, &mut col.alk,
                  &mut col.s0, &mut col.ch4,
                  &mut col.si, &mut col.zoo];
        for (j, field) in fields.into_iter().enumerate() {
            let k = if j < 2 { k_phys } else { k_chem };
            field[i] += k * (target[j] - field[i]);
        }
    }
}

/// Rim-Current / eddy exchange between shelf and basin columns.
/// Approximately volume-conservative: what the shelf gains, the
/// basin loses, scaled by the shelf:basin layer-volume ratio.
pub fn rim_exchange(shelf: &mut Column, basin: &mut Column, p: &Params, dt: f64) {
    exchange_columns(shelf, basin, p, dt, 0.18, 1.0);
    // Peripheral ventilation: Rim-Current eddies and anticyclones
    // inject oxygenated CIL/shelf water laterally into the basin
    // interior at 60-150 m (observed O2 intrusions in the suboxic
    // zone, Glazer et al. 2006). Without a lateral O2 source, a
    // correctly sharp halocline starves the oxycline.
    for i in 0..basin.grid.n() {
        let z = basin.grid.z[i];
        let rate = p.rim * 0.030 * (-((z - 90.0) / 38.0).powi(2)).exp();
        if rate <= 0.0 { continue; }
        let k = 1.0 - (-dt * rate).exp();
        basin.o2[i] += k * (245.0 - basin.o2[i]);
    }
}

/// Exchange between two columns at matching depths, approximately
/// volume-conservative via `vol_ratio`; `strength` scales the rate
/// (Bulgarian coast <-> basin is weaker than Danube shelf <-> basin).
pub fn exchange_columns(shelf: &mut Column, basin: &mut Column, p: &Params,
                        dt: f64, vol_ratio: f64, strength: f64) {
    for i in 0..shelf.grid.n() {
        let z = shelf.grid.z[i];
        let k = strength * ((0.10 + 0.75 * p.rim) * (-z / 32.0).exp() + 0.02 + 0.03 * p.rim);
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
