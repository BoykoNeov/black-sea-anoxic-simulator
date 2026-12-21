//! Guided story mode chapter definitions (core-owned so CLI,
//! GUI and space tell the same story).

pub struct Chapter {
    pub title: &'static str,
    pub era: &'static str,
    pub text: &'static str,
    pub panel: &'static str, // space panel to open
    pub nutrient: f64,
    pub warming: f64,
    pub bosphorus: f64,
}

pub const CHAPTERS: &[Chapter] = &[
    Chapter { title: "The lake", era: "~9,000 BP",
        text: "After the last glaciation the Black Sea is a freshwater lake, ~100 m below today's level. Winter cooling mixes it top to bottom; no sulfide, no chemocline.",
        panel: "paleo", nutrient: 0.3, warming: -1.0, bosphorus: 0.0 },
    Chapter { title: "The flood", era: "~7,500 BP",
        text: "Mediterranean water breaches the Bosphorus sill. Dense salty water plunges in and pools at depth; the lake becomes a stratified sea within centuries.",
        panel: "paleo", nutrient: 0.5, warming: 0.0, bosphorus: 1.0 },
    Chapter { title: "Anoxia sets in", era: "~7,400 BP",
        text: "The salty deep layer stops mixing. Oxygen is consumed, sulfate reduction takes over, and H2S accumulates — the burial maximum in sediment cores marks the onset.",
        panel: "paleo", nutrient: 0.7, warming: 0.0, bosphorus: 1.0 },
    Chapter { title: "The shipwreck sea", era: "Antiquity to today",
        text: "Below ~150 m there is no oxygen and no wood-boring organisms. Byzantine ships off Sinop keep their timbers for 1,500 years; shelf wrecks vanish.",
        panel: "wrecks", nutrient: 1.0, warming: 0.0, bosphorus: 1.0 },
    Chapter { title: "Eutrophication", era: "1970s-1990",
        text: "Danube nutrient loads peak at 1.85x modern. The NW shelf dead zone reaches ~40,000 km2; Mnemiopsis invades and anchovy collapse.",
        panel: "timeline", nutrient: 1.85, warming: 0.0, bosphorus: 1.0 },
    Chapter { title: "Recovery, partial", era: "2000s-2025",
        text: "Loads fall, shelf oxygen recovers, but the chemocline stays shallow and Varna Lake still blooms in summer.",
        panel: "places", nutrient: 1.0, warming: 0.5, bosphorus: 1.0 },
    Chapter { title: "Futures", era: "2025-2100",
        text: "Warming shoals the chemocline; nutrient policy decides the shelf. Recovery, middle road, or fossil future — compare them.",
        panel: "compare", nutrient: 1.0, warming: 3.0, bosphorus: 1.0 },
];
