//! Paleo mode: Holocene reconnection, 10,000 BP to present.
//!
//! The Black Sea starts as a weakly stratified freshwater lake.
//! Mediterranean water begins spilling through the Bosphorus at
//! ~9.0 ka BP (initial marine inflow; Soulet et al. 2011), salinising
//! the deep basin over millennia; water-column anoxia and sapropel
//! (Unit II) deposition begin ~7.5-7.8 ka BP (Arthur & Dean 1998),
//! and surface salinity nears today's value about 4 ka BP, before the
//! coccolith ooze (Emiliania huxleyi, Unit I) begins.
//!
//! Two reconnection styles are offered: gradual (inflow ramps up
//! over ~2 kyr, peaking during basin filling) and catastrophic
//! (Ryan et al. flood hypothesis: near-zero inflow, then a sharp
//! pulse at 7.6 ka BP). Forcing shapes are stylised from the
//! literature, like the 1950-2100 timeline — this is a process
//! model of the transition, not a data-assimilated hindcast.
//!
//! Long-run performance: paleo runs use dt = 1 month (seasonal cycle
//! still resolved; validated against dt = 2 days on modern anchors),
//! so 10,000 years is 1.2e5 steps, under a minute of CPU.

use crate::config::{Params, Uncertain};
use crate::ensemble::{band, latin_hypercube, spearman};
use crate::diagnostics::Diagnostics;
use crate::model::Model;

#[derive(Debug, Clone, Copy)]
pub struct PaleoSample {
    pub bp: f64,
    pub surface_sal: f64,
    pub deep_sal: f64,
    pub chemocline_m: f64,
    pub bottom_h2s: f64,
    pub anoxic_pct: f64,
    pub deep_o2: f64,
    /// Sapropel proxy: export production x preservation (anoxic
    /// fraction), normalised so the modern value is ~1.
    pub burial_index: f64,
    pub surface_ph: f64,
    pub deep_mn2: f64,
}

fn interp(table: &[(f64, f64)], bp: f64) -> f64 {
    // Table ordered by decreasing BP (oldest first).
    if bp >= table[0].0 { return table[0].1; }
    for w in table.windows(2) {
        if bp <= w[0].0 && bp >= w[1].0 {
            let f = (w[0].0 - bp) / (w[0].0 - w[1].0);
            return w[0].1 + f * (w[1].1 - w[0].1);
        }
    }
    table[table.len() - 1].1
}

/// Forcing at a given age (years BP). `catastrophic` selects the
/// Ryan-style flood pulse; `inflow_scale` multiplies Bosphorus inflow.
pub fn paleo_params(bp: f64, catastrophic: bool, inflow_scale: f64) -> Params {
    let bosphorus = if catastrophic {
        // Sealed lake, then a flood pulse at 7.6 ka, relaxing to modern.
        interp(&[(10000.0, 0.0), (7650.0, 0.0), (7550.0, 3.2),
                 (7000.0, 1.6), (5000.0, 1.15), (0.0, 1.0)], bp)
    } else {
        // Gradual spillover from 9.0 ka, peak during filling
        // (7.0-5.5 ka), relaxing to modern exchange.
        interp(&[(10000.0, 0.0), (9000.0, 0.02), (8500.0, 0.35),
                 (8000.0, 0.7), (7500.0, 1.05), (6500.0, 1.45),
                 (5500.0, 1.35), (4000.0, 1.15), (2000.0, 1.05),
                 (0.0, 1.0)], bp)
    } * inflow_scale;
    // Productivity: modest lake, sapropel-era burst as nutrient trap
    // establishes, late-Holocene decline to pre-industrial.
    let nutrient = interp(&[(10000.0, 0.45), (9000.0, 0.5), (8000.0, 0.95),
                            (7500.0, 1.35), (6000.0, 1.25), (4500.0, 0.95),
                            (3000.0, 0.8), (0.0, 0.7)], bp);
    // Climate: cool early Holocene, optimum ~6 ka, slight late cooling.
    let warming = interp(&[(10000.0, -1.6), (9000.0, -1.0), (7000.0, 0.2),
                           (6000.0, 0.5), (3000.0, 0.1), (0.0, -0.2)], bp);
    // Lake mixes deeply (no halocline); mixing weakens as salt wedge forms.
    let mixing = interp(&[(10000.0, 2.6), (9000.0, 2.4), (8000.0, 1.5),
                          (7000.0, 1.05), (0.0, 1.0)], bp);
    let co2_ppm = interp(&[(10000.0, 265.0), (6000.0, 275.0), (0.0, 280.0)], bp);
    // Surface salinity lags deep salinisation: lake ~1.5, near today's
    // value by ~4.1 ka (dinocyst record, Mertens et al. 2012). Deep
    // salinity follows the surface some 2 kyr later, through plume
    // entrainment.
    let surface_sal = if catastrophic {
        interp(&[(10000.0, 1.5), (7650.0, 1.6), (7500.0, 5.0),
                 (6500.0, 8.0), (5500.0, 10.0),
                 (5100.0, 13.5), (4100.0, 16.5), (3100.0, 18.1), (0.0, 18.1)], bp)
    } else {
        interp(&[(10000.0, 1.5), (9000.0, 1.8), (8000.0, 3.5),
                 (7000.0, 6.0), (5500.0, 9.5),
                 (5100.0, 13.5), (4100.0, 16.5), (3100.0, 18.1), (0.0, 18.1)], bp)
    };
    // The lake is weakly stratified and ventilates deeply; interior
    // diffusivity collapses as the halocline establishes.
    let kz_scale = interp(&[(10000.0, 25.0), (9000.0, 20.0), (8500.0, 6.0),
                            (8000.0, 2.0), (7500.0, 1.3), (6500.0, 1.0),
                            (0.0, 1.0)], bp);
    Params {
        kz_scale,
        surface_sal,
        nutrient,
        mixing,
        bosphorus,
        warming,
        rim: 0.7 + 0.3 * (1.0 - (bp / 9000.0).min(1.0)),
        co2_ppm,
        ..Params::default()
    }
}

/// Run 10,000 BP -> present. Returns samples every 50 years, the
/// final model, and the anoxia-onset age (first BP where bottom
/// H2S > 50 umol/kg and chemocline < 400 m, sustained to present).
pub fn run_paleo(catastrophic: bool, inflow_scale: f64)
    -> (Vec<PaleoSample>, Model, Option<f64>)
{
    run_paleo_uncertain(catastrophic, inflow_scale, Uncertain::default())
}

/// Paleo run with ensemble parameter perturbation applied
/// relatively to the time-varying forcing (identity = run_paleo).
pub fn run_paleo_uncertain(catastrophic: bool, inflow_scale: f64,
                           uncertain: Uncertain)
    -> (Vec<PaleoSample>, Model, Option<f64>)
{
    run_paleo_inner(catastrophic, inflow_scale, uncertain, false)
}

fn run_paleo_inner(catastrophic: bool, inflow_scale: f64,
                   uncertain: Uncertain, parallel_columns: bool)
    -> (Vec<PaleoSample>, Model, Option<f64>)
{
    let mut m = Model::new(paleo_params(10000.0, catastrophic, inflow_scale));
    m.uncertain = uncertain;
    m.uncertain_relative = true;
    m.parallel_columns = parallel_columns;
    m.basin = crate::state::Column::basin_lake();
    m.shelf = crate::state::Column::shelf_lake();
    m.coast = crate::state::Column::coast_lake();
    // Whole months, so every year has 12 steps and samples always fall
    // in September (start and stay at year fraction 0.70).
    m.dt = 1.0 / 12.0;
    m.year = 0.70;
    let mut samples = Vec::new();
    let mut export_acc = 0.0;
    let mut export_n = 0u32;
    for yr in 0..10000 {
        let bp = 10000.0 - yr as f64;
        m.params = paleo_params(bp, catastrophic, inflow_scale);
        // One year of monthly steps, accumulating export for the
        // burial proxy (annual mean, not a September snapshot).
        let target = m.year + 1.0;
        while m.year < target - 1e-9 {
            m.step();
            export_acc += m.export_basin;
            export_n += 1;
        }
        if yr % 50 == 0 || yr == 9999 {
            let d = Diagnostics::of(&m);
            let export_mean = export_acc / export_n.max(1) as f64;
            samples.push(PaleoSample {
                bp: 10000.0 - (yr + 1) as f64,
                surface_sal: m.basin.sal[0],
                deep_sal: d.deep_sal,
                chemocline_m: d.chemocline_m,
                bottom_h2s: d.bottom_h2s,
                anoxic_pct: 100.0 * d.anoxic_volume_fraction,
                deep_o2: *m.basin.o2.last().unwrap(),
                // Scaled so the modern sea gives an index near 1.
                // Preservation-weighted export; lake-phase export
                // spikes are discounted by low anoxic fraction and
                // oxygenated bottom water (sapropel needs both
                // production AND preservation).
                burial_index: export_mean / 340.0
                    * (0.05 + 0.95 * d.anoxic_volume_fraction.powi(2)),
                surface_ph: d.surface_ph,
                deep_mn2: d.deep_mn2,
            });
            export_acc = 0.0;
            export_n = 0;
        }
    }
    // Onset: oldest sample after which anoxia never disappears.
    let mut onset = None;
    for s in samples.iter().rev() {
        if s.bottom_h2s > 50.0 && s.chemocline_m < 400.0 {
            onset = Some(s.bp);
        } else {
            break;
        }
    }
    (samples, m, onset)
}


/// One paleo-ensemble member: sampled parameters, headline
/// outcomes, and the 50-year sample series for band plotting.
#[derive(Debug, Clone)]
pub struct PaleoMember {
    pub uncertain: Uncertain,
    pub onset_bp: Option<f64>,
    pub present_chemocline_m: f64,
    pub present_bottom_h2s: f64,
    pub burial_max: f64,
    pub burial_max_bp: f64,
    pub samples: Vec<PaleoSample>,
}

/// Range of the Kz multiplier here: the scatter of microstructure
/// measurements. The narrower one of `Uncertain::RANGES` comes from casts
/// since 1955, which say nothing about mixing thousands of years ago (D96).
const PALEO_KZ: (f64, f64) = (0.35, 2.8);

/// Parameter set for ensemble member `index` of `members`
/// (seeded LHS; same set native and browser, any thread count).
pub fn paleo_member_params(members: usize, seed: u64, index: usize) -> Uncertain {
    let unit = latin_hypercube(members.max(1), seed)[index.min(members.max(1) - 1)];
    let (lo, hi) = PALEO_KZ;
    let dim = Uncertain::RANGES.iter().position(|r| r.0 == "kz_scale").unwrap();
    Uncertain { kz_scale: (lo.ln() + unit[dim] * (hi.ln() - lo.ln())).exp(),
                ..Uncertain::from_unit(unit) }
}

pub fn run_paleo_member(catastrophic: bool, members: usize,
                        seed: u64, index: usize) -> PaleoMember {
    let uncertain = paleo_member_params(members, seed, index);
    let (samples, _m, onset) = run_paleo_inner(catastrophic, 1.0, uncertain, false);
    let last = samples[samples.len() - 1];
    let (burial_max, burial_max_bp) = samples.iter()
        .map(|s| (s.burial_index, s.bp))
        .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
    PaleoMember {
        uncertain,
        onset_bp: onset,
        present_chemocline_m: last.chemocline_m,
        present_bottom_h2s: last.bottom_h2s,
        burial_max,
        burial_max_bp,
        samples,
    }
}

/// Whole paleo ensemble, members in parallel (main thread takes a
/// share, cap 8). UNCONSTRAINED by design: no history matching is
/// applied here or by default anywhere (Boyko's standing rule);
/// bands are parameter-uncertainty only, judgement ranges.
pub fn run_paleo_ensemble(catastrophic: bool, members: usize,
                          seed: u64) -> Vec<PaleoMember> {
    let members = members.clamp(1, 128);
    let threads = crate::par::threads().min(members);
    if threads <= 1 {
        return (0..members)
            .map(|i| run_paleo_member(catastrophic, members, seed, i))
            .collect();
    }
    // Strided assignment, main thread works too (D42).
    let mut groups: Vec<Vec<usize>> = (0..threads).map(|_| Vec::new()).collect();
    for i in 0..members { groups[i % threads].push(i); }
    let mut groups = groups.into_iter();
    let main_group = groups.next().unwrap();
    let mut out: Vec<(usize, PaleoMember)> = std::thread::scope(|scope| {
        let handles: Vec<_> = groups.map(|g| scope.spawn(move || {
            g.into_iter()
                .map(|i| (i, run_paleo_member(catastrophic, members, seed, i)))
                .collect::<Vec<_>>()
        })).collect();
        let mut mine: Vec<(usize, PaleoMember)> = main_group.into_iter()
            .map(|i| (i, run_paleo_member(catastrophic, members, seed, i)))
            .collect();
        for h in handles { mine.extend(h.join().unwrap()); }
        mine
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, m)| m).collect()
}

/// p10/p50/p90 of a member quantity (NaN onset excluded).
pub fn paleo_band(members: &[PaleoMember],
                  f: impl Fn(&PaleoMember) -> Option<f64>) -> (f64, f64, f64) {
    let vals: Vec<f64> = members.iter().filter_map(&f).collect();
    if vals.is_empty() { return (f64::NAN, f64::NAN, f64::NAN); }
    band(&vals)
}

/// Spearman sensitivities of a member quantity to the sampled
/// parameters, sorted by |rho| descending. The last one, the future
/// depth of the halocline, has no part in a paleo run.
pub fn paleo_sensitivities(members: &[PaleoMember],
                           f: impl Fn(&PaleoMember) -> Option<f64>)
    -> Vec<(&'static str, f64)>
{
    let pairs: Vec<(&PaleoMember, f64)> = members.iter()
        .filter_map(|m| f(m).map(|v| (m, v))).collect();
    if pairs.len() < 4 { return Vec::new(); }
    let y: Vec<f64> = pairs.iter().map(|p| p.1).collect();
    let mut out: Vec<(&'static str, f64)> = (0..Uncertain::N - 1).map(|dim| {
        let x: Vec<f64> = pairs.iter()
            .map(|p| p.0.uncertain.values()[dim]).collect();
        (Uncertain::RANGES[dim].0, spearman(&x, &y))
    }).collect();
    out.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    out
}
