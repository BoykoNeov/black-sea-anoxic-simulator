//! Parameters, scenarios, seasonal forcing, and the 1950-2100 timeline.
//!
//! All rates in the model are per year unless a name says otherwise;
//! concentrations are umol/kg (~uM), temperature degC, salinity PSU.

#[derive(Debug, Clone, Copy)]
pub struct Params {
    /// Danube nutrient load multiplier (1 = ~2020).
    pub nutrient: f64,
    /// River load `OPEN_SEA_LAG_YR` years ago relative to today's (1 = steady).
    /// The timeline sets it; the open sea's dissolved carbon follows it.
    pub past_load: f64,
    /// Winter convection / wind-mixing multiplier.
    pub mixing: f64,
    /// Bosphorus lower-layer inflow multiplier (1 = ~310 km3/yr).
    pub bosphorus: f64,
    /// Surface warming offset, degC, relative to the seasonal climatology.
    pub warming: f64,
    /// Cold water formed this winter relative to today; None = the mean
    /// that belongs to `warming`. The timeline sets it from the record.
    pub cold_formed: Option<f64>,
    /// Rim Current / eddy exchange multiplier.
    pub rim: f64,
    /// Share of the eddy renewal of oxygen that goes on without any cold
    /// water, in winters milder than today's.
    pub winterless_share: f64,
    /// Interior vertical diffusivity scale.
    pub kz_scale: f64,
    /// Primary-production (pmax) scale.
    pub production_scale: f64,
    /// Martin-curve particle-flux attenuation exponent b.
    pub martin_b: f64,
    /// Sediment flux scale (shelf oxygen demand, abyssal sulfide).
    pub sediment_scale: f64,
    /// Atmospheric CO2, ppm (drives air-sea CO2 flux / acidification).
    pub co2_ppm: f64,
    /// Basin surface salinity target (freshwater balance); shelf is
    /// ~1.9 lower. Paleo mode ramps this from lake to modern.
    pub surface_sal: f64,
    /// Depth the halocline is held at, m (salinity 20.5); None = it finds
    /// its own balance. The timeline sets it from the record.
    pub halocline_m: Option<f64>,
    /// The same for the top of the halocline (salinity 19.0).
    pub halocline_top_m: Option<f64>,
    /// Mnemiopsis leidyi abundance 0-1 (0 = absent, 1 = late-1980s
    /// outbreak peak). Grazing release raises export fraction.
    pub mnemiopsis: f64,
    /// Bosphorus sill depth (m) and strait width (m) for hydraulic
    /// control of two-layer exchange. Modern: ~35 m sill, ~700 m
    /// narrowest width. Exchange scales as width * sill^1.5 *
    /// sqrt(reduced gravity) (maximal exchange, Farmer & Armi).
    pub sill_depth_m: f64,
    pub strait_width_m: f64,
}

/// Share of the eddy renewal that goes on however warm the winter is: the
/// eddies then stir down whatever oxygen the water above still has.
/// It counts for winters milder than today's: oxygen on density layers,
/// nitrate and the sulfide depth since 2010 fix it (D92, refitted D107, D108). D114
/// raised it to 0.30 for the oxygen of 2020-2024, which the salt explains (D115, D116).
const WINTERLESS_SHARE: f64 = 0.28;

impl Default for Params {
    fn default() -> Self {
        Params {
            nutrient: 1.0, past_load: 1.0, mixing: 1.0, bosphorus: 1.0, warming: 0.0, cold_formed: None, rim: 1.0,
            winterless_share: WINTERLESS_SHARE,
            kz_scale: 1.0, production_scale: 1.0, martin_b: 0.62, sediment_scale: 1.0,
            co2_ppm: 420.0,
            surface_sal: 18.1,
            halocline_m: None,
            halocline_top_m: None,
            mnemiopsis: 0.0,
            sill_depth_m: 35.0,
            strait_width_m: 700.0,
        }
    }
}

/// Parameter uncertainty for ensemble runs: multipliers/offsets
/// applied on top of the scenario or timeline forcing at every step.
/// The identity value reproduces the deterministic model exactly.
#[derive(Debug, Clone, Copy)]
pub struct Uncertain {
    pub nutrient_scale: f64,
    pub mixing_scale: f64,
    pub bosphorus_scale: f64,
    pub rim_scale: f64,
    pub warming_offset: f64,
    pub kz_scale: f64,
    pub production_scale: f64,
    pub martin_b: f64,
    pub sediment_scale: f64,
    pub winterless_share: f64,
    /// Change of the halocline depth that is complete in 2050, m
    /// (timelines only; + is deeper).
    pub halocline_shift_m: f64,
}

impl Default for Uncertain {
    fn default() -> Self {
        Uncertain {
            nutrient_scale: 1.0, mixing_scale: 1.0, bosphorus_scale: 1.0,
            rim_scale: 1.0, warming_offset: 0.0, kz_scale: 1.0,
            production_scale: 1.0, martin_b: 0.62, sediment_scale: 1.0,
            winterless_share: WINTERLESS_SHARE, halocline_shift_m: 0.0,
        }
    }
}

impl Uncertain {
    /// Effective parameters for one step, given the base forcing.
    pub fn apply(&self, base: Params) -> Params {
        Params {
            nutrient: base.nutrient * self.nutrient_scale,
            past_load: base.past_load,
            mixing: base.mixing * self.mixing_scale,
            bosphorus: base.bosphorus * self.bosphorus_scale,
            warming: base.warming + self.warming_offset,
            cold_formed: base.cold_formed,
            rim: base.rim * self.rim_scale,
            winterless_share: self.winterless_share,
            kz_scale: self.kz_scale,
            production_scale: self.production_scale,
            martin_b: self.martin_b,
            sediment_scale: self.sediment_scale,
            co2_ppm: base.co2_ppm,
            surface_sal: base.surface_sal,
            halocline_m: base.halocline_m,
            halocline_top_m: base.halocline_top_m,
            mnemiopsis: base.mnemiopsis,
            sill_depth_m: base.sill_depth_m,
            strait_width_m: base.strait_width_m,
        }
    }

    /// Relative application for paleo forcing: sampled scales
    /// multiply the time-varying paleo values instead of replacing
    /// them. Critical for kz_scale, whose paleo ramp (lake ~25x to
    /// modern 1x) must survive ensemble perturbation; identity
    /// uncertain reproduces the deterministic paleo run exactly.
    pub fn apply_relative(&self, base: Params) -> Params {
        Params {
            nutrient: base.nutrient * self.nutrient_scale,
            past_load: base.past_load,
            mixing: base.mixing * self.mixing_scale,
            bosphorus: base.bosphorus * self.bosphorus_scale,
            warming: base.warming + self.warming_offset,
            cold_formed: base.cold_formed,
            rim: base.rim * self.rim_scale,
            winterless_share: self.winterless_share,
            kz_scale: base.kz_scale * self.kz_scale,
            production_scale: base.production_scale * self.production_scale,
            martin_b: base.martin_b + (self.martin_b - 0.62),
            sediment_scale: base.sediment_scale * self.sediment_scale,
            ..base
        }
    }

    /// What is uncertain only about the future of a timeline, on top of
    /// `apply`. `base` is the forcing without uncertainty. The record of
    /// winters ends in 2026 and that of the halocline in 2022, so nothing
    /// changes before.
    pub fn apply_future(&self, p: &mut Params, base: &Params, calendar_year: f64) {
        if winter_of(calendar_year) > COLD_CONTENT_LAST {
            let formed = crate::physics::cold_water_formation;
            let ratio = formed(base.warming + self.warming_offset) / formed(base.warming);
            p.cold_formed = p.cold_formed.map(|c| c * ratio);
        }
        let done = ((calendar_year - HALOCLINE_LAST) / (2050.0 - HALOCLINE_LAST)).clamp(0.0, 1.0);
        let shift = done * self.halocline_shift_m;
        p.halocline_m = p.halocline_m.map(|z| z + shift);
        p.halocline_top_m = p.halocline_top_m.map(|z| z + shift);
    }

    /// Number of uncertain parameters.
    pub const N: usize = 11;

    /// (name, low, high, log-uniform?) sampling ranges. Judgement-based
    /// plausible ranges from the literature spread, not posteriors:
    /// Martin b from trap compilations, loads/fluxes from budget
    /// uncertainties. Kz is the exception (D96, D106, D114): outside its range the
    /// suboxic layer or the sulfide depth misses the casts of 1955-2024,
    /// whatever the other parameters are. The last two (D95): outside
    /// its range the share misses sulfide, nitrate or oxygen since 2010; the
    /// halocline rose 16 m in the 20 years to 2022, which is undone or
    /// happens once more.
    pub const RANGES: [(&'static str, f64, f64, bool); Self::N] = [
        ("nutrient_scale", 0.7, 1.4, true),
        ("mixing_scale", 0.7, 1.3, false),
        ("bosphorus_scale", 0.6, 1.6, true),
        ("rim_scale", 0.5, 1.8, true),
        ("warming_offset", -0.5, 0.5, false),
        ("kz_scale", 0.78, 1.35, true),
        ("production_scale", 0.7, 1.4, false),
        ("martin_b", 0.45, 0.85, false),
        ("sediment_scale", 0.5, 2.0, true),
        ("winterless_share", 0.15, 0.5, false),
        ("halocline_shift_m", -15.0, 15.0, false),
    ];

    pub fn from_unit(u: [f64; Self::N]) -> Self {
        let mut v = [0.0; Self::N];
        for (v, ((_, lo, hi, log), x)) in v.iter_mut().zip(Self::RANGES.iter().zip(u)) {
            *v = if *log { (lo.ln() + x * (hi.ln() - lo.ln())).exp() } else { lo + x * (hi - lo) };
        }
        Self::from_values(v)
    }

    /// Inverse of `values`: one number per entry of `RANGES`.
    pub fn from_values(v: [f64; Self::N]) -> Self {
        Uncertain {
            nutrient_scale: v[0], mixing_scale: v[1], bosphorus_scale: v[2],
            rim_scale: v[3], warming_offset: v[4], kz_scale: v[5],
            production_scale: v[6], martin_b: v[7], sediment_scale: v[8],
            winterless_share: v[9], halocline_shift_m: v[10],
        }
    }

    pub fn values(&self) -> [f64; Self::N] {
        [self.nutrient_scale, self.mixing_scale, self.bosphorus_scale,
         self.rim_scale, self.warming_offset, self.kz_scale,
         self.production_scale, self.martin_b, self.sediment_scale,
         self.winterless_share, self.halocline_shift_m]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    Modern,
    Eutrophication1970s,
    PreIndustrial,
    Warming3,
    OpenStrait,
    ClosedStrait,
}

impl Scenario {
    pub fn params(&self) -> Params {
        let d = Params::default();
        match self {
            Scenario::Modern => d,
            Scenario::Eutrophication1970s => Params { nutrient: 2.3, co2_ppm: 335.0, ..d },
            Scenario::PreIndustrial => Params { nutrient: 0.45, mixing: 1.1, warming: -0.5, co2_ppm: 280.0, ..d },
            Scenario::Warming3 => Params { nutrient: 1.2, mixing: 0.65, warming: 3.0, co2_ppm: 650.0, ..d },
            Scenario::OpenStrait => Params { mixing: 1.5, sill_depth_m: 60.0, strait_width_m: 1400.0, ..d },
            Scenario::ClosedStrait => Params { mixing: 0.9, sill_depth_m: 8.0, strait_width_m: 300.0, ..d },
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "modern" => Some(Self::Modern),
            "eutrophication" | "1970s" => Some(Self::Eutrophication1970s),
            "preindustrial" | "pre-industrial" => Some(Self::PreIndustrial),
            "warming3" | "warming" => Some(Self::Warming3),
            "open-strait" => Some(Self::OpenStrait),
            "closed-strait" => Some(Self::ClosedStrait),
            _ => None,
        }
    }
    pub const NAMES: &'static str =
        "modern | eutrophication | preindustrial | warming3 | open-strait | closed-strait";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelinePath {
    Recovery,
    Middle,
    Fossil,
}

impl TimelinePath {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "recovery" => Some(Self::Recovery),
            "middle" => Some(Self::Middle),
            "fossil" => Some(Self::Fossil),
            _ => None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Self::Recovery => "Recovery",
            Self::Middle => "Middle road",
            Self::Fossil => "Fossil & fertiliser",
        }
    }
    pub const ALL: [TimelinePath; 3] = [Self::Recovery, Self::Middle, Self::Fossil];
}

fn interp(pts: &[(f64, f64)], x: f64) -> f64 {
    if x <= pts[0].0 { return pts[0].1; }
    for w in pts.windows(2) {
        if x <= w[1].0 {
            let t = (x - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + t * (w[1].1 - w[0].1);
        }
    }
    pts[pts.len() - 1].1
}

/// Cold content of the Cold Intermediate Layer each year from 1956,
/// MJ/m2: composite of ship casts, Argo floats, a 3-D model and winter air
/// temperature (Capet et al. 2020, doi 10.5281/zenodo.3691960, CC BY 4.0).
/// From 2020 the same quantity from Argo floats (docs/OBSERVED.md, D114).
/// Cold content cannot fall below zero, but the core can go on warming.
/// Negative values are such winters: the straight line between
/// core temperature and cold content of 2010-2019, continued.
const COLD_CONTENT: [f64; 71] = [
    291.6, 352.9, 203.8, 265.9, 239.6, 115.7, 26.4, 132.7, 304.4, 203.8,
    40.7, 111.7, 134.4, 256.7, 100.3, 94.7, 224.8, 255.5, 248.2, 147.8,
    378.2, 203.9, 186.3, 176.4, 242.7, 96.4, 151.2, 215.3, 132.2, 410.4,
    305.4, 438.2, 334.9, 304.9, 249.4, 277.2, 391.6, 506.2, 410.2, 249.8,
    353.7, 294.1, 307.0, 196.8, 225.0, 78.3, 106.1, 295.5, 236.0, 174.3,
    245.5, 140.4, 132.8, 80.5, 30.3, 49.6, 218.7, 71.1, 21.3, 18.8,
    16.1, 126.7, 23.3, 4.9, -30.0, -42.0, 27.7, -18.0, -69.0, -43.0,
    -57.0,
];
const COLD_CONTENT_FROM: i64 = 1956;
const COLD_CONTENT_LAST: i64 = COLD_CONTENT_FROM + COLD_CONTENT.len() as i64 - 1;
/// Cold content that goes with zero warming, MJ/m2: the record then has the
/// mean that `cold_water_formation` gives for the same years.
pub const COLD_CONTENT_TODAY: f64 = 182.0;

/// The year that a winter opens; it starts in the last weeks before.
fn winter_of(calendar_year: f64) -> i64 { (calendar_year + 0.15).floor() as i64 }

/// Cold water formed in the winter that opens `year`, relative to today.
/// Before the record: the mean of its first regime, 1956-1984. After it:
/// winters stay as mild as in 2009-2026, or get milder with the warming.
pub fn historical_cold_water(year: i64, warming: f64) -> f64 {
    let mean = |a: i64, b: i64| {
        let w = &COLD_CONTENT[(a - COLD_CONTENT_FROM) as usize..=(b - COLD_CONTENT_FROM) as usize];
        w.iter().map(|c| c.max(0.0)).sum::<f64>() / w.len() as f64 / COLD_CONTENT_TODAY
    };
    let last = COLD_CONTENT_LAST;
    if year < COLD_CONTENT_FROM {
        mean(1956, 1984)
    } else if year <= last {
        COLD_CONTENT[(year - COLD_CONTENT_FROM) as usize] / COLD_CONTENT_TODAY
    } else {
        mean(2009, last).min(crate::physics::cold_water_formation(warming))
    }
}

/// Depth of salinity 20.5 in the deep basin, m, five-year means from 42,000
/// casts of the World Ocean Database, corrected for where and in which month
/// they were taken; 2025-2026 from 693 float profiles (docs/OBSERVED.md, D115).
/// No projection exists, so the last value is kept.
const HALOCLINE: &[(f64, f64)] = &[
    (1957.5, 132.0), (1962.5, 132.0), (1967.5, 124.0), (1972.5, 133.0),
    (1977.5, 132.0), (1982.5, 131.0), (1987.5, 120.0), (1992.5, 115.0),
    (1997.5, 115.0), (2002.5, 115.5), (2007.5, 114.5), (2012.5, 108.0),
    (2017.5, 107.0), (2022.5, 99.0), (2026.0, 96.0),
];

/// Middle of the last period of both halocline records.
const HALOCLINE_LAST: f64 = 2026.0;

/// The same for salinity 19.0, the top of the halocline (D94).
const HALOCLINE_TOP: &[(f64, f64)] = &[
    (1957.5, 71.0), (1962.5, 72.0), (1967.5, 68.0), (1972.5, 77.0),
    (1977.5, 75.0), (1982.5, 77.0), (1987.5, 73.0), (1992.5, 70.0),
    (1997.5, 69.0), (2002.5, 73.0), (2007.5, 70.0), (2012.5, 66.0),
    (2017.5, 66.0), (2022.5, 56.0), (2026.0, 49.0),
];

/// Salinity at 10 m in the deep basin from the same casts (D94). The last
/// value is kept here too.
const SURFACE_SALINITY: &[(f64, f64)] = &[
    (1957.5, 18.23), (1962.5, 18.18), (1967.5, 18.23), (1972.5, 18.30),
    (1977.5, 18.29), (1982.5, 18.02), (1987.5, 18.07), (1992.5, 18.07),
    (1997.5, 18.11), (2002.5, 17.93), (2007.5, 17.96), (2012.5, 18.08),
    (2017.5, 18.30), (2022.5, 18.60), (2026.0, 18.79),
];
/// The model's water at 10 m is this much fresher than `Params::surface_sal`.
const SURFACE_SALINITY_OFFSET: f64 = 0.06;

/// Years by which the open sea lags the river load. Its plankton and nitrogen
/// imply about 9 (Mikaelyan et al. 2013); the oxygen record gives 8.7 (D91).
const OPEN_SEA_LAG_YR: f64 = 9.0;

/// Stylised historical forcing: Danube nutrient load rising to a late-1980s
/// peak then collapsing after 1989; Black Sea warming; three futures.
/// (Shape from the literature; not a data-assimilated hindcast.)
pub fn timeline_params(path: TimelinePath, calendar_year: f64, rim: f64) -> Params {
    // Danube nutrient load index (2025 = 1) from published emissions
    // history: N ~400->900 kt/yr, P ~40->>100 kt/yr 1950s->1980s,
    // sharp post-1990 decline. See docs/OBSERVED.md.
    const NUT_HIST: &[(f64, f64)] = &[
        (1950.0, 0.50), (1960.0, 0.62), (1970.0, 0.95), (1980.0, 1.55),
        (1988.0, 1.85), (1990.0, 1.80), (1995.0, 1.25), (2000.0, 1.12),
        (2005.0, 1.05), (2015.0, 1.0), (2025.0, 1.0),
    ];
    const WARM_HIST: &[(f64, f64)] = &[
        (1950.0, -0.9), (1970.0, -0.55), (1990.0, -0.1), (2010.0, 0.3), (2025.0, 0.6),
    ];
    let (nut_fut, warm_fut): (&[(f64, f64)], &[(f64, f64)]) = match path {
        TimelinePath::Recovery => (&[(2050.0, 0.7), (2100.0, 0.55)], &[(2050.0, 1.0), (2100.0, 1.2)]),
        TimelinePath::Middle => (&[(2050.0, 1.05), (2100.0, 1.1)], &[(2050.0, 1.6), (2100.0, 2.6)]),
        TimelinePath::Fossil => (&[(2050.0, 1.5), (2100.0, 1.9)], &[(2050.0, 2.2), (2100.0, 4.2)]),
    };
    // Interpolate over history+future anchors without allocating:
    // this runs every time step.
    fn interp2(hist: &[(f64, f64)], fut: &[(f64, f64)], x: f64) -> f64 {
        let (hx, hy) = hist[hist.len() - 1];
        if x <= hx {
            interp(hist, x)
        } else if x >= fut[0].0 {
            interp(fut, x)
        } else {
            // Bridge segment: last history anchor to first future anchor.
            hy + (x - hx) / (fut[0].0 - hx) * (fut[0].1 - hy)
        }
    }
    let nutrient = interp2(NUT_HIST, nut_fut, calendar_year);
    let warming = interp2(WARM_HIST, warm_fut, calendar_year);
    const CO2_HIST: &[(f64, f64)] = &[
        (1950.0, 310.0), (1970.0, 325.0), (1990.0, 355.0),
        (2010.0, 390.0), (2025.0, 425.0),
    ];
    let co2_fut: &[(f64, f64)] = match path {
        TimelinePath::Recovery => &[(2050.0, 450.0), (2100.0, 430.0)],
        TimelinePath::Middle => &[(2050.0, 500.0), (2100.0, 600.0)],
        TimelinePath::Fossil => &[(2050.0, 550.0), (2100.0, 850.0)],
    };
    let co2_ppm = interp2(CO2_HIST, co2_fut, calendar_year);
    // Mnemiopsis invasion: introduced ~1982, outbreak 1988-92
    // (anchovy crash), partial control after Beroe ovata arrived
    // ~1997; persists at moderate abundance in all futures.
    const MNEM: &[(f64, f64)] = &[
        (1950.0, 0.0), (1982.0, 0.0), (1988.0, 0.9), (1990.0, 1.0),
        (1995.0, 0.75), (2000.0, 0.45), (2025.0, 0.35), (2100.0, 0.35),
    ];
    let mnemiopsis = interp(MNEM, calendar_year);
    let halocline = interp(HALOCLINE, calendar_year);
    let past = interp2(NUT_HIST, nut_fut, calendar_year - OPEN_SEA_LAG_YR);
    Params {
        past_load: past / nutrient,
        mnemiopsis,
        nutrient,
        warming,
        cold_formed: Some(historical_cold_water(winter_of(calendar_year), warming)),
        mixing: (1.0 - 0.07 * warming.max(0.0)).max(0.45),
        halocline_m: Some(halocline),
        halocline_top_m: Some(interp(HALOCLINE_TOP, calendar_year)),
        surface_sal: interp(SURFACE_SALINITY, calendar_year) + SURFACE_SALINITY_OFFSET,
        bosphorus: 1.0,
        rim,
        co2_ppm,
        ..Params::default()
    }
}

/// Seasonal forcing at a fractional year (0.0 = 1 January).
#[derive(Debug, Clone, Copy)]
pub struct Forcing {
    pub frac: f64,
    /// 0..1, peaks mid-January.
    pub winter: f64,
    /// 0..1, peaks late July.
    pub summer: f64,
    /// Sea-surface temperature target, degC (includes warming offset).
    pub sst: f64,
    /// Spring-bloom envelope 0..1, peaks late April.
    pub bloom: f64,
    /// Relative photosynthetically active radiation 0..~1.1.
    pub light: f64,
    /// Danube discharge / nutrient-delivery seasonal factor.
    pub danube: f64,
    /// Sinking-bloom remineralisation envelope, peaks early July.
    pub decay: f64,
    /// Wind speed, m/s (stormier in winter).
    pub wind: f64,
}

impl Forcing {
    pub fn at(year: f64, warming: f64) -> Self {
        use std::f64::consts::PI;
        let f = year.rem_euclid(1.0);
        let winter = (2.0 * PI * (f - 0.04)).cos().max(0.0).powi(4);
        let summer = (2.0 * PI * (f - 0.58)).cos().max(0.0).powi(2);
        Forcing {
            frac: f,
            winter,
            summer,
            sst: 14.5 + warming + 7.5 * (2.0 * PI * (f - 0.58)).cos(),
            bloom: (-((f - 0.33) / 0.075).powi(2)).exp(),
            light: (0.5 + 0.62 * (2.0 * PI * (f - 0.47)).cos()).max(0.06),
            danube: 1.0 + 0.5 * (2.0 * PI * (f - 0.38)).cos(),
            decay: (-((f - 0.52) / 0.13).powi(2)).exp(),
            wind: 6.0 + 3.0 * winter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_winters_average_to_the_same_cold_as_the_formula() {
        let (mut record, mut formula) = (0.0, 0.0);
        for year in 1956..=2019 {
            let p = timeline_params(TimelinePath::Middle, year as f64 + 0.1, 1.0);
            record += p.cold_formed.unwrap();
            formula += crate::physics::cold_water_formation(p.warming);
        }
        assert!((record / formula - 1.0).abs() < 0.03, "{record} {formula}");
        let next = timeline_params(TimelinePath::Middle, 2027.5, 1.0).cold_formed.unwrap();
        assert!((0.2..0.5).contains(&next), "after the record {next}");
    }

    #[test]
    fn winters_since_2020_form_little_cold_water() {
        let formed = |year: i32| crate::physics::cold_formed(
            &timeline_params(TimelinePath::Middle, year as f64 + 0.1, 1.0));
        let recent = (2020..=2026).map(formed).sum::<f64>() / 7.0;
        assert!((0.0..0.05).contains(&recent), "2020-2026: {recent}");
        // The warmest of them still differ in temperature.
        let offset = |year: i32| crate::physics::winter_offset(
            timeline_params(TimelinePath::Middle, year as f64 + 0.1, 1.0).cold_formed.unwrap());
        assert!(offset(2024) > offset(2022) + 0.5, "{} {}", offset(2024), offset(2022));
    }
}
