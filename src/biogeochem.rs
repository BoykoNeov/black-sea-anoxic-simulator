//! Biogeochemistry: nutrient-limited production, Martin-curve particle
//! export and remineralisation, and the redox ladder — aerobic
//! respiration, denitrification/anammox, sulfate reduction, sulfide
//! oxidation (by O2 and by nitrate), nitrification, sediment fluxes.
//!
//! Stoichiometry is Redfield-based: C:N:P = 106:16:1,
//! O2:C = 138:106 for production/aerobic remineralisation.

use crate::config::{Forcing, Params};
use crate::grid::DISSOLVED_REACH_M;
use crate::state::{Column, ColumnKind};

const O2_PER_C: f64 = 138.0 / 106.0;
const N_PER_C: f64 = 16.0 / 106.0;
const P_PER_C: f64 = 1.0 / 106.0;
/// Molar N:P of the dissolved input: 41 in the rivers (Kocak et al. 2016). At
/// 20, up to v0.73, the deep phosphate store grew faster than the measured
/// budget allows (D111).
const RIVER_N_PER_P: f64 = 41.0;
/// Phosphate released by river particles once they meet salt water, spread
/// over the basin, mmol/m2/yr. It comes from rock weathering, so it does not
/// follow the nutrient slider. (Calibrated; all river phosphorus together is
/// about 3 mmol/m2/yr, Dijkstra et al. 2014.)
const RIVER_PARTICLE_P: f64 = 0.6;
/// Uptake of phosphate by sinking Mn/Fe oxides in the open sea: rate where they
/// are plentiful, 1/yr, and the oxide concentration at which it is half as
/// fast, umol/kg. This trap keeps phosphate near 1 umol/kg above the sulfide.
/// (Fitted to phosphate on density layers, D109.)
const OXIDE_P_UPTAKE: f64 = 0.7;
const OXIDE_P_HALF: f64 = 0.004;
/// The oxides start to dissolve where sulfide reaches this, umol/kg, and
/// release their phosphate over this depth, m (e-folding). (Fitted, D109, D113.)
const OXIDE_P_SULFIDE: f64 = 0.1;
const OXIDE_P_FADE_M: f64 = 13.0;
/// Sinking speed of MnO2 aggregates and Fe oxides, m/yr.
const MNO2_SINKING: f64 = 550.0;
const FEOX_SINKING: f64 = 500.0;
/// Manganese that shelf particles bring to the sulfidic water, mmol/m2/yr. They
/// sink through all of it and meet the bed at every depth, so it is spread
/// evenly. (Fitted: with it the deep water keeps its measured 5 umol/kg, D110.)
const DEEP_MN_SUPPLY: f64 = 3.0;
/// Strength of the particle layer at the pycnocline, and the depth above
/// which it takes its carbon. Deeper water gets the plain Martin flux. A
/// much stronger one starves the sulfidic water of carbon (D107, D108).
const PYCNOCLINE_BUMP: f64 = 6.6;
const BUMP_REACH_M: f64 = 450.0;
/// Share of the phosphate carried by Mn/Fe oxides that comes back there. The
/// rest sinks on and meets the bed, which lies at every depth below; the bed
/// returns `BED_P_RETURNED` of it. (Fitted, D109.)
const OXIDE_P_RETURNED: f64 = 0.82;
/// Share of settling phosphorus released again by the deep, sulfidic bed:
/// burial efficiency there is ~27% (Geochim. Cosmochim. Acta, 2018).
const BED_P_RETURNED: f64 = 0.73;
/// Release time of the iron-bound phosphate in old lake sediment once
/// sulfide reaches it, years. (Calibrated.)
const LAKE_P_RELEASE_YR: f64 = 3000.0;

/// Dissolved organic carbon carried below the mixed layer and respired
/// there, mmol C/m2/yr at today's river load (depths in `grid.rs`; it belongs
/// to the density layers and moves with them, D116).
/// Sinking particles alone use up too little oxygen in the upper oxycline;
/// carbon-rich dissolved matter explains the rest (Konovalov et al. 2006).
/// It follows the river load of nine years before (`Params::past_load`),
/// though less than in proportion: the load tripled from the 1960s to the 1980s.
/// (All fitted to the 1955-2021 oxygen record and to oxygen on density
/// layers, D91; refitted D107, D108, D116.)
const DISSOLVED_CARBON: f64 = 1920.0;
const DISSOLVED_LOAD_POWER: f64 = 0.70;
/// The same in the seasonal thermocline, between the sunlit water and the depth
/// where the sinking flux starts, mmol C/m2/yr. Without it nothing used oxygen
/// there, and the water stayed 20-40 umol/kg too rich in every period. (Fitted
/// to the seasons of 2012-2019 in float profiles, D112.)
const THERMOCLINE_CARBON: f64 = 550.0;

/// Oxygen, umol/kg, below which bacteria switch from breathing oxygen to
/// breathing nitrate and then sulfate. Nitrate use is half inhibited at
/// 0.2-0.8 umol/kg O2 (Dalsgaard et al. 2014), and in the Black Sea nitrate
/// starts to fall where O2 reaches 3 (Rasse et al. 2020).
const O2_SWITCH: f64 = 0.2;
/// The same for anammox: e-folding O2, umol/kg.
const ANAMMOX_O2: f64 = 1.0;
/// Nitrification: rate, 1/yr, and the oxygen at which it runs at half speed,
/// umol/kg (0.33 +/- 0.13 measured, Bristow et al. 2016; D103). The rate is
/// fitted to ammonium on density layers (D108).
const NITRIFICATION: f64 = 1.4;
const NITRIFICATION_O2: f64 = 0.33;
/// Oxidation rate of sulfide by plentiful oxygen, 1/yr: a few days, so the
/// two hardly overlap.
const SULFIDE_BY_O2: f64 = 100.0;
/// Oxygen at which it runs at half speed, umol/kg.
const SULFIDE_O2: f64 = 5.0;
/// Oxygen used per sulfide oxidised, mol/mol.
const O2_PER_H2S: f64 = 1.025;
/// Peak N2 fixation, umol N/kg/yr. (Fitted to the nitrate maximum and the
/// oxygen record, D90, D107, D108.)
const N2_FIXATION: f64 = 4.9;
/// Nitrogen that rivers and rain bring to the open sea at today's river load,
/// mmol/m2/yr. (Fitted, D108, D109, D111; what falls from the air alone is measured at about
/// 190, organic nitrogen included.)
const BASIN_N_INPUT: f64 = 30.0;
/// Sulfide made when bacteria split elemental sulfur: 4 S0 + 4 H2O ->
/// 3 H2S + SO4 + 2 H+ (Neretin et al. 2003). Returning all of it as sulfide
/// would waste the oxidant that made the sulfur (D107).
const SULFIDE_PER_S0: f64 = 0.75;

/// Respiration of that dissolved carbon. Its nitrogen and phosphorus stay
/// in the surface water; carbon and oxygen are booked where it is made.
/// `scale` is its amount relative to today's yearly mean.
fn respire_dissolved(col: &mut Column, scale: f64, dt: f64) {
    let mut respired = 0.0; // umol C/kg * m
    for i in 0..col.grid.n() {
        let demand = DISSOLVED_CARBON / DISSOLVED_REACH_M * col.grid.shape.dissolved[i]
            + THERMOCLINE_CARBON * col.grid.shape.seasonal[i];
        if demand <= 0.0 { continue; }
        let r = (dt * scale * demand
                 * col.o2[i] / (col.o2[i] + 9.0))
            .min(col.o2[i] / O2_PER_C);
        col.o2[i] -= r * O2_PER_C;
        col.dic[i] += r;
        respired += r * col.grid.dz[i];
    }
    col.dic[0] -= respired / col.grid.dz[0];
    col.o2[0] += respired * O2_PER_C / col.grid.dz[0];
}

/// P:C uptake ratio of plankton: P-frugal in poor water, P-rich where
/// phosphate is plentiful (Galbraith & Martiny 2015).
fn p_quota(po4: f64) -> f64 { (6.0e-3 + 6.9e-3 * po4).min(2.0 * P_PER_C) }

/// Effective nutrient load seen by each column: a weak Rim Current
/// traps Danube nutrients on the shelf; a strong one exports them.
pub fn nut_shelf(p: &Params) -> f64 { p.nutrient * (1.25 - 0.25 * p.rim).max(0.35) }
pub fn nut_basin(p: &Params) -> f64 { p.nutrient * (0.8 + 0.25 * p.rim) }

fn clamp_nonnegative(col: &mut Column) {
    for field in [&mut col.o2, &mut col.h2s, &mut col.no3, &mut col.nh4,
                  &mut col.po4, &mut col.mn2, &mut col.mno2, &mut col.fe2,
                  &mut col.feox, &mut col.s0, &mut col.ch4, &mut col.si, &mut col.zoo] {
        for v in field.iter_mut() { *v = v.max(0.0); }
    }
    for v in col.dic.iter_mut() { *v = v.clamp(500.0, 6000.0); }
    for v in col.alk.iter_mut() { *v = v.clamp(500.0, 7000.0); }
}

/// Implicit upwind sinking of a particulate tracer at velocity
/// w (m/yr); material leaving the bottom cell is buried.
fn sink(field: &mut [f64], dz: &[f64], w: f64, dt: f64) {
    let mut above = 0.0; // concentration of cell above (new values)
    for i in 0..field.len() {
        let a = w * dt / dz[i];
        field[i] = (field[i] + a * above) / (1.0 + a);
        above = field[i];
    }
}

pub fn step(col: &mut Column, f: &Forcing, p: &Params, dt: f64, kind: ColumnKind) -> f64 {
    let shelf = kind.is_shelf_like();
    let n = col.grid.n();
    let load = if shelf { nut_shelf(p) } else { nut_basin(p) };

    // --- River / atmospheric nutrient input to the surface layer ---
    // Danube DIN load spread over the shelf surface layer; the basin
    // receives a diluted share. Seasonal with discharge.
    let dz0 = col.grid.dz[0];
    let n_input = match kind {
        ColumnKind::Shelf => 75.0 * f.danube,  // Danube discharge seasonal
        // Bulgarian coast base load (Burgas + diffuse); Varna Lake
        // and Kamchia are explicit coupled boxes (coastal.rs) added
        // by the Model, not seasonal terms here.
        ColumnKind::Coast => 9.0 * (0.7 + 0.5 * f.summer),
        ColumnKind::Basin => BASIN_N_INPUT * f.danube,
    } * load; // mmol/m2/yr
    col.no3[0] += dt * n_input / dz0;
    col.po4[0] += dt * n_input / dz0 / RIVER_N_PER_P;
    if !shelf { col.po4[0] += dt * RIVER_PARTICLE_P * f.danube / dz0; }
    if shelf {
        // Danube water is alkalinity-rich (the reason Black Sea TA
        // is ~1.5x oceanic) and carries dissolved Mn/Fe.
        col.alk[0] += dt * 55.0 * f.danube / dz0;
        col.dic[0] += dt * 42.0 * f.danube / dz0;
        col.mn2[0] += dt * 1.6 * f.danube / dz0;
        col.fe2[0] += dt * 0.35 * f.danube / dz0;
        col.si[0] += dt * 90.0 * f.danube / dz0; // Danube silica
    }

    if !shelf {
        respire_dissolved(col, p.production_scale
                          * (load * p.past_load).powf(DISSOLVED_LOAD_POWER)
                          * (0.8 + 0.87 * f.decay), dt);
    }

    // --- Primary production (carbon, umol/kg/yr) ---
    // Light attenuation 0.16 /m (turbid shelf), 0.075 /m (basin).
    let light = if shelf { &col.grid.shape.light_shelf } else { &col.grid.shape.light_basin };
    let pmax = if shelf { 3400.0 } else { 5000.0 } * p.production_scale;
    let mut prod = vec![0.0; n];
    let mut export_flux = 0.0; // mmol C/m2/yr leaving the euphotic zone
    let mut export_p = 0.0;    // phosphorus carried by that flux
    // Mnemiopsis grazing release: comb jellies crop zooplankton and
    // fish larvae, so less production is grazed/recycled in the
    // surface layer and more sinks as export (1980s anchovy crash).
    // Zooplankton grazing recycles production in the surface layer
    // (less export); Mnemiopsis crops the zooplankton, releasing
    // export. Diatoms (silica-replete, spring) sink fast.
    let zoo_surf = col.zoo[0];
    let grazing = zoo_surf / (zoo_surf + 1.5);
    let diatom_frac = (col.si[0] / (col.si[0] + 2.5))
        * (0.35 + 0.65 * f.bloom);
    let export_frac = ((if shelf { 0.45 } else { 0.52 })
        + 0.22 * p.mnemiopsis.clamp(0.0, 1.0)
        - 0.18 * grazing
        + 0.14 * diatom_frac).clamp(0.08, 0.9);
    for i in 0..n {
        let z = col.grid.z[i];
        if z > 90.0 { break; }
        let din = col.no3[i] + col.nh4[i];
        let lim_n = din / (din + 1.2);
        let lim_p = col.po4[i] / (col.po4[i] + 0.02);
        let temp_fac = 2.0f64.powf((col.temp[i] - 15.0) / 10.0).clamp(0.35, 2.2);
        let bloom_boost = 1.0 + 1.3 * f.bloom;
        prod[i] = pmax * f.light * bloom_boost * light[i]
            * lim_n.min(lim_p) * temp_fac;
        // Cannot consume more nutrient than present this step.
        let max_by_n = din / (N_PER_C * dt) * 0.9;
        let quota = p_quota(col.po4[i]);
        let max_by_p = col.po4[i] / (quota * dt) * 0.9;
        prod[i] = prod[i].min(max_by_n).min(max_by_p);
        export_flux += export_frac * prod[i] * col.grid.dz[i];
        export_p += export_frac * prod[i] * quota * col.grid.dz[i];
    }
    // P:C of sinking material.
    let export_p_c = if export_flux > 0.0 { export_p / export_flux } else { P_PER_C };
    // The pycnocline bump redistributes the Martin flux; it must not
    // create carbon. Scale it so the layer above BUMP_REACH_M
    // remineralises exactly the flux a plain Martin curve loses there.
    // Scaling the whole column would starve the deep water, and with it
    // the stores of sulfide, ammonium and phosphate, over millennia.
    let martin = |i: usize| p.martin_b / col.grid.z[i]
        * (-p.martin_b * col.grid.shape.ln_z50[i]).exp();
    let bed_reach = (col.grid.depth_max / 50.0).max(1.0).powf(-p.martin_b);
    let bump_norm = if shelf { 1.0 } else {
        let mut total = 0.0;
        let mut lower_edge = 50.0;
        for i in 0..n {
            let z = col.grid.z[i];
            if z <= 50.0 || z >= BUMP_REACH_M { continue; }
            total += martin(i) * (1.0 + PYCNOCLINE_BUMP * col.grid.shape.pycnocline[i])
                * col.grid.dz[i];
            lower_edge = z + 0.5 * col.grid.dz[i];
        }
        let left = (lower_edge / 50.0).powf(-p.martin_b);
        if total > 0.0 { (1.0 - left) / total } else { 1.0 }
    };

    for i in 0..n {
        let z = col.grid.z[i];
        // N2 fixation: diazotrophs fill the gap when phosphate is left
        // over in warm, nitrogen-poor surface water.
        if prod[i] > 0.0 && !shelf {
            let din = col.no3[i] + col.nh4[i];
            let excess_p = (col.po4[i] - din / 16.0).max(0.0);
            let fix = N2_FIXATION * light[i] * f.light * (excess_p / (excess_p + 0.3))
                * (1.2 / (din + 1.2)) * ((col.temp[i] - 8.0) / 12.0).clamp(0.0, 1.0);
            col.nh4[i] += fix * dt;
            col.alk[i] += fix * dt;
        }
        if prod[i] > 0.0 {
            // Nutrient uptake: nitrate first, then ammonium.
            let n_uptake = prod[i] * N_PER_C * dt;
            let quota = p_quota(col.po4[i]);
            let from_no3 = n_uptake.min(col.no3[i]);
            col.no3[i] -= from_no3;
            col.nh4[i] = (col.nh4[i] - (n_uptake - from_no3)).max(0.0);
            col.po4[i] = (col.po4[i] - prod[i] * quota * dt).max(0.0);
            col.o2[i] += prod[i] * O2_PER_C * dt;
            // Carbon uptake; alkalinity rises on nitrate uptake,
            // falls on ammonium uptake.
            col.dic[i] -= prod[i] * dt;
            col.alk[i] += 2.0 * from_no3 - n_uptake;
            // Local (euphotic) respiration of the non-exported fraction.
            let resp = (1.0 - export_frac) * prod[i];
            col.o2[i] -= resp * O2_PER_C * dt * (col.o2[i] / (col.o2[i] + 3.0));
            col.nh4[i] += resp * N_PER_C * dt;
            col.po4[i] += resp * quota * dt;
            col.alk[i] += resp * N_PER_C * dt; // NH3 release takes up H+
            col.dic[i] += resp * dt;
            // Silica uptake by diatoms; zooplankton growth on
            // production, mortality + Mnemiopsis predation.
            let si_uptake = prod[i] * 0.13 * diatom_frac * dt;
            col.si[i] = (col.si[i] - si_uptake.min(col.si[i])).max(0.0);
        }

        // Zooplankton: logistic growth on seasonal food supply
        // (bloom phenology), cropped by Mnemiopsis.
        if z < 60.0 {
            let food = f.light * (0.35 + 0.65 * f.bloom)
                * (0.65 + 0.35 * (prod[i] / 800.0).min(1.0));
            let growth = 4.5 * food * col.zoo[i].max(0.02)
                * (1.0 - col.zoo[i] / 2.5).max(0.0);
            let loss = (0.35 + 0.5 * p.mnemiopsis.clamp(0.0, 1.0))
                * col.zoo[i];
            col.zoo[i] = (col.zoo[i] + (growth - loss) * dt).clamp(0.0, 4.0);
        }

        // --- Remineralisation of sinking POC (Martin curve) ---
        // Flux F(z) = F50 (z/50)^-b, b = p.martin_b (0.62 nominal); volumetric remineralisation
        // is -dF/dz. On the shelf the flux instead hits the sediment.
        let remin_c = if z > 50.0 && !shelf {
            // Particles accumulate at the pycnocline; the seasonal
            // factor averages 1 over the year.
            export_flux * martin(i) * (0.8 + 0.87 * f.decay)
                * if z < BUMP_REACH_M {
                    (1.0 + PYCNOCLINE_BUMP * col.grid.shape.pycnocline[i]) * bump_norm
                } else { 1.0 }
        } else if shelf && z > 30.0 {
            // Shelf: sinking material remineralises through the lower
            // water column, peaking near the bottom in summer.
            export_flux / 45.0 * col.grid.shape.shelf_remin[i] * (0.4 + 1.1 * f.decay)
        } else { 0.0 };
        if remin_c > 0.0 {
            // Partition along the redox ladder by oxidant availability.
            let f_aerobic = col.o2[i] / (col.o2[i] + O2_SWITCH);
            let rest = 1.0 - f_aerobic;
            // Nitrate goes first: sulfate reduction waits until it is
            // nearly gone (free-energy order of the oxidants).
            let f_denit = rest * (col.no3[i] / (col.no3[i] + 0.35));
            // Sulfate reduction needs sulfate: seawater ~28 mmol/kg
            // at S=35, a freshwater lake has almost none. Scale by
            // salinity so the lake phase cannot go euxinic.
            let f_sulfate = (rest - f_denit) * (col.sal[i] / 12.0).min(1.0).powi(2);
            col.o2[i] -= remin_c * f_aerobic * O2_PER_C * dt;
            col.no3[i] -= remin_c * f_denit * 0.8 * dt; // 5C : 4NO3
            col.h2s[i] += remin_c * f_sulfate * 0.5 * dt; // 2C : 1H2S
            col.nh4[i] += remin_c * N_PER_C * dt;
            col.po4[i] += remin_c * export_p_c * dt;
            // Carbonate bookkeeping: remineralisation adds DIC;
            // denitrification and sulfate reduction generate
            // alkalinity (+1 per NO3, +2 per H2S). On every pathway
            // NH3 release takes up a proton and phosphate releases
            // one; nitrification below takes its own share back.
            col.dic[i] += remin_c * dt;
            col.alk[i] += dt * remin_c * (0.8 * f_denit + 1.0 * f_sulfate
                                          + N_PER_C - export_p_c);
        }

        // Shared oxygen-inhibition exponentials (one exp per cell,
        // powers for the /3, /5, /6 scales; identical maths).
        let eo = (-col.o2[i] / 30.0).exp();
        let eo3 = eo.powi(10);
        let eo5 = eo.powi(6);
        let eo6 = eo.powi(5);

        // --- Nitrification: NH4 + 2 O2 -> NO3 (suboxic-layer sink) ---
        // Where sulfide is present both go for the same traces of oxygen, and
        // these are gone within one step. Each then gets the share that its
        // rate gives it; taking turns would make the result depend on the
        // time step (D103).
        let wants = 2.0 * NITRIFICATION * col.nh4[i] / (col.o2[i] + NITRIFICATION_O2);
        let sulfide_wants = O2_PER_H2S * SULFIDE_BY_O2 * col.h2s[i] / (col.o2[i] + SULFIDE_O2);
        let share = if wants > 0.0 { wants / (wants + sulfide_wants) } else { 0.0 };
        let nit = NITRIFICATION * col.nh4[i] * (col.o2[i] / (col.o2[i] + NITRIFICATION_O2));
        let nit = nit.min(col.nh4[i] / dt).min(share * col.o2[i] / (2.0 * dt));
        col.nh4[i] -= nit * dt;
        col.no3[i] += nit * dt;
        col.o2[i] -= 2.0 * nit * dt;
        col.alk[i] -= 2.0 * nit * dt; // NH4 + 2O2 -> NO3 + 2H+

        // --- Anammox / denitrification in the suboxic layer ---
        let suboxic = (-col.o2[i] / ANAMMOX_O2).exp() * (1.0 - (-col.h2s[i] / 3.0).exp().min(1.0) * 0.4);
        let anam = 1.3 * col.nh4[i].min(col.no3[i]) * suboxic;
        let anam = anam.min(col.nh4[i] / dt).min(col.no3[i] / dt);
        col.nh4[i] -= anam * dt;
        col.no3[i] -= anam * dt;

        // --- Sulfide oxidation: by O2, and by nitrate at the interface ---
        let ox_o2 = SULFIDE_BY_O2 * col.h2s[i] * (col.o2[i] / (col.o2[i] + SULFIDE_O2));
        // 65% stops at S0 (H2S + O2/2 -> S0 + H2O, no acid), 35% goes
        // to sulfate (H2S + 2O2 -> SO4 + 2H+).
        let ox_o2 = ox_o2.min(col.h2s[i] / dt).min(col.o2[i] / (O2_PER_H2S * dt));
        col.h2s[i] -= ox_o2 * dt;
        col.o2[i] -= O2_PER_H2S * ox_o2 * dt;
        col.alk[i] -= 0.7 * ox_o2 * dt;
        col.s0[i] += 0.65 * ox_o2 * dt; // partial oxidation to S0/S2O3 pool
        let ox_no3 = 20.0 * col.h2s[i] * (col.no3[i] / (col.no3[i] + 2.0)) * eo6;
        let ox_no3 = ox_no3.min(col.h2s[i] / dt).min(col.no3[i] / (0.64 * dt));
        // 80% to S0 (0.4 NO3, +0.4 TA), 20% to sulfate (1.6 NO3, -0.4 TA).
        col.h2s[i] -= ox_no3 * dt;
        col.no3[i] -= 0.64 * ox_no3 * dt;
        col.alk[i] += 0.24 * ox_no3 * dt;
        col.s0[i] += 0.8 * ox_no3 * dt;

        // --- Mn/Fe redox shuttle ---
        // Dissolved Mn(II)/Fe(II) diffusing up from anoxic water are
        // oxidised (by O2, and Mn(II) also by nitrate in the suboxic
        // layer: Oguz et al. 2001) to particulate oxides that sink
        // back down and oxidise sulfide/ammonium — the mechanism
        // that keeps O2 and H2S from touching. Fe cycles faster and
        // shallower; Fe(II) is capped by FeS precipitation.
        let r = (6.0 * col.mn2[i] * (col.o2[i] / (col.o2[i] + 4.0)))
            .min(col.mn2[i] / dt).min(col.o2[i] / (0.5 * dt));
        col.mn2[i] -= r * dt; col.mno2[i] += r * dt;
        col.o2[i] -= 0.5 * r * dt; col.alk[i] -= 2.0 * r * dt;
        let r = (0.5 * col.mn2[i] * (col.no3[i] / (col.no3[i] + 2.0))
                 * eo6)
            .min(col.mn2[i] / dt).min(col.no3[i] / (0.4 * dt));
        col.mn2[i] -= r * dt; col.mno2[i] += r * dt;
        col.no3[i] -= 0.4 * r * dt; col.alk[i] -= 1.6 * r * dt;
        // H2S + MnO2 -> S0 + Mn2+ + 2OH- (S0 fate implicit)
        let r = (29.0 * col.mno2[i] * (col.h2s[i] / (col.h2s[i] + 2.0)))
            .min(col.mno2[i] / dt).min(col.h2s[i] / dt);
        col.mno2[i] -= r * dt; col.mn2[i] += r * dt;
        col.h2s[i] -= r * dt; col.alk[i] += 2.0 * r * dt;
        col.s0[i] += r * dt; // H2S + MnO2 -> S0 explicit now
        // 2NH4 + 3MnO2 + 4H+ -> N2 + 3Mn2+ + 6H2O
        let r = (0.8 * col.mno2[i] * (col.nh4[i] / (col.nh4[i] + 3.0))
                 * eo5)
            .min(col.mno2[i] / dt).min(col.nh4[i] / (0.67 * dt));
        col.mno2[i] -= r * dt; col.mn2[i] += r * dt;
        col.nh4[i] -= 0.67 * r * dt; col.alk[i] += 1.33 * r * dt;
        // Fe(II) oxidation (fast) and Fe(III) reduction by sulfide.
        let r = (6.0 * col.fe2[i] * (col.o2[i] / (col.o2[i] + 3.0)))
            .min(col.fe2[i] / dt).min(col.o2[i] / (0.25 * dt));
        col.fe2[i] -= r * dt; col.feox[i] += r * dt;
        col.o2[i] -= 0.25 * r * dt; col.alk[i] -= 2.0 * r * dt;
        let r = (2.0 * col.feox[i] * (col.h2s[i] / (col.h2s[i] + 2.0)))
            .min(col.feox[i] / dt).min(col.h2s[i] / (0.5 * dt));
        col.feox[i] -= r * dt; col.fe2[i] += r * dt;
        col.h2s[i] -= 0.5 * r * dt; col.alk[i] += 2.0 * r * dt;
        col.s0[i] += 0.5 * r * dt;
        // FeS precipitation in sulfidic water (burial sink).
        let r = (0.05 * col.fe2[i] * (col.h2s[i] / (col.h2s[i] + 10.0)))
            .min(col.fe2[i] / dt).min(col.h2s[i] / dt);
        col.fe2[i] -= r * dt; col.h2s[i] -= r * dt;
        col.alk[i] -= 2.0 * r * dt; // Fe2+ + H2S -> FeS + 2H+
        // --- Sulfur speciation: S0 pool fate ---
        // S0 oxidation by O2, and disproportionation to sulfide and
        // sulfate in anoxic water (cryptic sulfur cycling).
        let r = (2.7 * col.s0[i] * (col.o2[i] / (col.o2[i] + 5.0)))
            .min(col.s0[i] / dt).min(col.o2[i] / (1.5 * dt));
        // S0 + 3/2 O2 + H2O -> SO4 + 2H+
        col.s0[i] -= r * dt; col.alk[i] -= 2.0 * r * dt;
        col.o2[i] -= 1.5 * r * dt;
        let r = (2.3 * col.s0[i] * eo3
                 * (col.sal[i] / 12.0).min(1.0))
            .min(col.s0[i] / dt);
        col.s0[i] -= r * dt; col.h2s[i] += SULFIDE_PER_S0 * r * dt;
        col.alk[i] -= 2.0 * (1.0 - SULFIDE_PER_S0) * r * dt;
        // --- Methane cycle ---
        // Aerobic oxidation near chemocline; anaerobic oxidation
        // (AOM, sulfate-coupled) in anoxic water produces sulfide.
        let r = (1.2 * col.ch4[i] * (col.o2[i] / (col.o2[i] + 6.0)))
            .min(col.ch4[i] / dt).min(col.o2[i] / (2.0 * dt));
        col.ch4[i] -= r * dt; col.o2[i] -= 2.0 * r * dt;
        col.dic[i] += r * dt;
        let r = (0.08 * col.ch4[i] * eo3
                 * (col.h2s[i] / (col.h2s[i] + 20.0))
                 * (col.sal[i] / 12.0).min(1.0).powi(2)) // AOM needs sulfate
            .min(col.ch4[i] / dt);
        col.ch4[i] -= r * dt; col.h2s[i] += r * dt;
        col.dic[i] += r * dt; col.alk[i] += 2.0 * r * dt;
        // MnCO3 precipitation caps deep dissolved Mn.
        if col.mn2[i] > 9.0 {
            let precip = 0.30 * (col.mn2[i] - 9.0);
            col.mn2[i] -= precip * dt;
            col.alk[i] -= 2.0 * precip * dt;
            col.dic[i] -= precip * dt;
        }
    }
    // Biogenic silica dissolution (deep source) + sediment Si flux.
    for i in 0..n {
        if col.grid.z[i] > 80.0 {
            col.si[i] += dt * 0.9 * (1.0 - col.si[i] / 110.0).max(0.0);
        }
    }
    // Particulate oxides sink (fine-particle layer speeds).
    sink(&mut col.mno2, &col.grid.dz, MNO2_SINKING, dt);
    sink(&mut col.feox, &col.grid.dz, FEOX_SINKING, dt);

    // --- Sediment diagenesis ---
    // Reactive pools: organic C deposited from export, decayed
    // (oxic on shelf, sulfate/methanogenesis at depth), P released
    // preferentially under hypoxia (internal loading feedback),
    // FeS burial removes sulfide. Sapropel = sed_c accumulation
    // when deposition outruns decay under anoxia.
    {
        let reach = if shelf { 0.55 }
            else { bed_reach };
        let deposition = export_flux * reach * 1.0e-3; // mol C/m2/yr (model units)
        let anoxic = (-col.o2[n - 1] / 10.0).exp();
        let decay_rate = (if shelf { 0.10 } else { 0.012 })
            * (1.0 - 0.55 * anoxic) * p.sediment_scale;
        let decay = decay_rate * col.sed_c;
        col.sed_c = (col.sed_c + (deposition - decay
            - 0.004 * col.sed_c) * dt).max(0.0); // burial 0.4%/yr
        // Diagenetic efflux to bottom water.
        let dzb = col.grid.dz[n - 1];
        let conv = 1000.0 / dzb; // mol/m2/yr -> umol/kg/yr in bottom cell
        col.nh4[n - 1] += dt * decay * N_PER_C * conv * 0.25;
        // Internal P loading is a marine-sediment feedback (Fe-bound
        // P release); gate by salinity so the freshwater lake does
        // not self-fertilise into unrealistic export/burial.
        let marine = (col.sal[n - 1] / 10.0).min(1.0);
        if shelf {
            col.po4[n - 1] += dt * decay * P_PER_C * conv
                * (0.5 + 2.0 * anoxic * marine) * 0.25;
        } else {
            // Sulfidic mud keeps little phosphorus, oxic mud binds it to
            // iron. sed_p is that iron-bound store (mol/m2): it fills
            // under oxic water and empties once sulfide reaches it.
            let settling = export_p * bed_reach * BED_P_RETURNED * (0.3 + 0.7 * anoxic);
            let release = 1000.0 * col.sed_p * anoxic * marine / LAKE_P_RELEASE_YR;
            col.po4[n - 1] += dt * (settling + release) / dzb;
            col.sed_p -= dt * release / 1000.0;
        }
        col.dic[n - 1] += dt * decay * conv * 0.10;
        if anoxic > 0.4 {
            // Sulfate reduction + methanogenesis in sediment.
            col.h2s[n - 1] += dt * decay * 0.5 * conv * 0.10
                * (col.sal[n - 1] / 12.0).min(1.0).powi(2);
            col.ch4[n - 1] += dt * decay * 0.25 * conv * 0.10;
            // FeS precipitation/burial sink for sulfide.
            let fes = 0.02 * col.h2s[n - 1] * (col.fe2[n - 1] / (col.fe2[n - 1] + 0.5));
            col.h2s[n - 1] -= dt * fes.min(col.h2s[n - 1] / dt);
            col.sed_fes += dt * fes * dzb / 1000.0;
        }
        col.sed_fes *= 1.0 - 0.002 * dt; // pyrite burial
    }

    // --- Sediment fluxes ---
    let last = n - 1;
    let dzb = col.grid.dz[last];
    if shelf {
        // Sediment oxygen demand + nutrient efflux + sediment
        // denitrification; stronger in summer, scales with load.
        let sod = 1.45 * load * (0.55 + 0.85 * f.summer) * p.sediment_scale; // mol O2/m2/yr
        col.o2[last] -= dt * sod * 1000.0 / dzb * (col.o2[last] / (col.o2[last] + 12.0));
        col.nh4[last] += dt * 0.10 * load * 1000.0 / dzb * 0.16;
        col.po4[last] += dt * 0.10 * load * 1000.0 / dzb * 0.012;
        let den = 0.25 * col.no3[last] * (0.5 + 0.5 * f.summer);
        col.no3[last] -= dt * den.min(col.no3[last] / dt);
        // Sulfate reduction in shelf sediment when bottom water is hypoxic.
        if col.o2[last] < 25.0 {
            col.h2s[last] += dt * 14.0 * load * (1.0 - col.o2[last] / 25.0)
                * (col.sal[last] / 12.0).min(1.0).powi(2);
            // Reductive dissolution: Mn/Fe efflux from shelf sediment.
            let hyp = 1.0 - col.o2[last] / 25.0;
            col.mn2[last] += dt * 6.0 * load * hyp;
            col.fe2[last] += dt * 1.5 * load * hyp;
        }
        // Carbonate dissolution / alkalinity efflux from shelf sediment.
        col.alk[last] += dt * 26.0 * load * p.sediment_scale;
        col.dic[last] += dt * 20.0 * load * p.sediment_scale;
    } else {
        // Abyssal sediment: slow sulfide/ammonium source and
        // CaCO3 dissolution below the lysocline (DIC + 2x alkalinity).
        // The mud holds centuries of carbon, so its fluxes do not follow
        // this year's river load.
        col.ch4[last] += dt * 4.0 * p.sediment_scale; // methanogenesis
        col.h2s[last] += dt * 1.2 * p.sediment_scale
            * (col.sal[last] / 12.0).min(1.0).powi(2);
        col.nh4[last] += dt * 0.3;
        col.fe2[last] += dt * 0.06 * p.sediment_scale;
        col.dic[last] += dt * 3.0 * p.sediment_scale;
        col.alk[last] += dt * 6.0 * p.sediment_scale;
    }
    let sulfidic = (0..n).find(|&i| col.h2s[i] > OXIDE_P_SULFIDE);
    let top = sulfidic.unwrap_or(n);
    let mut scavenged = 0.0; // phosphate taken up by oxides, umol/kg * m
    for i in 0..n {
        // CaCO3 precipitation in supersaturated surface water: the
        // long-term alkalinity sink that balances river/sediment
        // input over millennia (coccolithophore calcite).
        // Skip deep solve when alkalinity too low for supersaturation.
        if col.grid.z[i] < 25.0
            || (col.grid.z[i] > 500.0 && col.alk[i] > 4100.0) {
            let carb = crate::carbonate::solve(col.dic[i], col.alk[i],
                col.temp[i], col.sal[i], col.h2s[i], col.nh4[i]);
            // Surface calcite precipitation (omega>3) plus deep
            // carbonate compensation: slow precipitation wherever
            // deep water is supersaturated, the millennial sink
            // balancing alkalinity generation (prevents 10-kyr
            // DIC/alk drift to the clamps in paleo runs).
            let thresh = if col.grid.z[i] < 25.0 { 3.0 } else { 1.15 };
            let coeff = if col.grid.z[i] < 25.0 { 10.0 } else { 2.5 };
            if carb.omega_aragonite > thresh {
                let r = coeff * (carb.omega_aragonite - thresh);
                col.dic[i] -= r * dt;
                col.alk[i] -= 2.0 * r * dt;
            }
        }
        // Phosphate adsorption onto Mn/Fe oxide particles — now tied
        // to the actual oxide fields (the phosphate dipole at the
        // redoxcline) instead of an oxygen threshold.
        // Below the sulfide onset the oxides dissolve instead. On the shelf
        // the bed is near and gives the phosphate straight back.
        if shelf || i >= top { continue; }
        let oxides = col.mno2[i] + col.feox[i];
        let scav = dt * OXIDE_P_UPTAKE * (oxides / (oxides + OXIDE_P_HALF)) * col.po4[i];
        col.po4[i] -= scav;
        scavenged += scav * col.grid.dz[i];
    }
    // The oxides dissolve on meeting sulfide and hand most of their
    // phosphate back, fading out below the sulfide onset. The rest reaches
    // the bed: part is buried there as Fe/Ca phosphate, part is released into
    // the sulfidic water, evenly because the basin's sides slope down through
    // all of it. Without a sulfidic layer the particles reach the bed and
    // join its iron-bound store.
    if sulfidic.is_some() {
        let fade = |i: usize| (-(col.grid.z[i] - col.grid.z[top]) / OXIDE_P_FADE_M).exp();
        let total: f64 = (top..n).map(|i| fade(i) * col.grid.dz[i]).sum();
        let below: f64 = col.grid.dz[top..].iter().sum();
        let from_bed = (1.0 - OXIDE_P_RETURNED) * BED_P_RETURNED * scavenged / below;
        for i in top..n {
            col.po4[i] += OXIDE_P_RETURNED * scavenged * fade(i) / total + from_bed;
            if !shelf { col.mn2[i] += dt * DEEP_MN_SUPPLY * p.sediment_scale / below; }
        }
    } else if !shelf {
        col.sed_p += scavenged / 1000.0;
    }
    clamp_nonnegative(col);
    export_flux
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Splitting elemental sulfur moves electrons between sulfur atoms and
    /// makes none: S0 to H2S takes 2, S0 to SO4 gives 6 (D107).
    #[test]
    fn splitting_sulfur_makes_no_electrons() {
        let p = Params::default();
        let f = Forcing::at(2000.0, 0.0);
        let mut without = Column::basin_modern();
        let i = without.grid.index_at(1000.0);
        without.s0[i] = 0.0;
        let mut with = without.clone();
        with.s0[i] = 10.0;
        for c in [&mut without, &mut with] { step(c, &f, &p, 2.0 / 365.25, ColumnKind::Basin); }
        let split = 10.0 - (with.s0[i] - without.s0[i]);
        let sulfide = with.h2s[i] - without.h2s[i];
        assert!(split > 0.05, "nothing happened: {split}");
        assert!((2.0 * sulfide - 6.0 * (split - sulfide)).abs() < 1e-6 * split.max(1.0),
                "{split} S0 gave {sulfide} H2S");
    }
}
