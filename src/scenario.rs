//! Scenario save/load: one serialisation shared by CLI, GUI,
//! browser space and shareable URLs, so surfaces cannot drift.
//!
//! Format v1 (JSON): {"format":"black-sea-scenario","version":1,
//! "name":..., "nutrient":..., "mixing":..., "bosphorus":...,
//! "warming":..., "rim":..., "co2":..., "mnemiopsis":...,
//! "variability":..., "seed":..., "years":...}
//! URL form: name=...&nutrient=...&... (percent-encoded name).
//! Unknown fields are ignored on load (forward compatibility);
//! missing fields take modern defaults; values are clamped to
//! the same ranges the WASM interface accepts.

use crate::config::Params;

#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioState {
    pub name: String,
    pub nutrient: f64,
    pub mixing: f64,
    pub bosphorus: f64,
    pub warming: f64,
    pub rim: f64,
    pub co2_ppm: f64,
    pub mnemiopsis: f64,
    pub variability: f64,
    pub seed: u64,
    pub years: f64,
}

impl Default for ScenarioState {
    fn default() -> Self {
        ScenarioState {
            name: "Modern".to_string(),
            nutrient: 1.0, mixing: 1.0, bosphorus: 1.0, warming: 0.0,
            rim: 1.0, co2_ppm: 420.0, mnemiopsis: 0.0,
            variability: 0.0, seed: 42, years: 60.0,
        }
    }
}

impl ScenarioState {
    pub fn clamped(mut self) -> Self {
        // NaN survives clamp(); fall back to the default instead.
        let d = ScenarioState::default();
        for (v, fallback) in [
            (&mut self.nutrient, d.nutrient), (&mut self.mixing, d.mixing),
            (&mut self.bosphorus, d.bosphorus), (&mut self.warming, d.warming),
            (&mut self.rim, d.rim), (&mut self.co2_ppm, d.co2_ppm),
            (&mut self.mnemiopsis, d.mnemiopsis),
            (&mut self.variability, d.variability), (&mut self.years, d.years),
        ] {
            if v.is_nan() { *v = fallback; }
        }
        self.nutrient = self.nutrient.clamp(0.0, 4.0);
        self.mixing = self.mixing.clamp(0.0, 4.0);
        self.bosphorus = self.bosphorus.clamp(0.0, 4.0);
        self.warming = self.warming.clamp(-2.0, 6.0);
        self.rim = self.rim.clamp(0.0, 4.0);
        self.co2_ppm = self.co2_ppm.clamp(200.0, 1200.0);
        self.mnemiopsis = self.mnemiopsis.clamp(0.0, 1.0);
        self.variability = self.variability.clamp(0.0, 2.0);
        self.years = self.years.clamp(1.0, 300.0);
        if self.name.is_empty() { self.name = "Scenario".to_string(); }
        if let Some((end, _)) = self.name.char_indices().nth(80) {
            self.name.truncate(end);
        }
        self
    }

    pub fn params(&self) -> Params {
        Params {
            nutrient: self.nutrient,
            mixing: self.mixing,
            bosphorus: self.bosphorus,
            warming: self.warming,
            rim: self.rim,
            co2_ppm: self.co2_ppm,
            mnemiopsis: self.mnemiopsis,
            ..Params::default()
        }
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"format\": \"black-sea-scenario\",\n  \"version\": 1,\n  \"name\": {},\n  \"nutrient\": {},\n  \"mixing\": {},\n  \"bosphorus\": {},\n  \"warming\": {},\n  \"rim\": {},\n  \"co2\": {},\n  \"mnemiopsis\": {},\n  \"variability\": {},\n  \"seed\": {},\n  \"years\": {}\n}}\n",
            json_string(&self.name), num(self.nutrient), num(self.mixing),
            num(self.bosphorus), num(self.warming), num(self.rim),
            num(self.co2_ppm), num(self.mnemiopsis),
            num(self.variability), self.seed, num(self.years))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        if !text.contains("black-sea-scenario") && !text.contains("nutrient") {
            return Err("not a black-sea scenario file".to_string());
        }
        let mut s = ScenarioState::default();
        if let Some(v) = json_str(text, "name") { s.name = v; }
        let get = |key: &str, dst: &mut f64| {
            if let Some(v) = json_num(text, key) { *dst = v; }
        };
        get("nutrient", &mut s.nutrient);
        get("mixing", &mut s.mixing);
        get("bosphorus", &mut s.bosphorus);
        get("warming", &mut s.warming);
        get("rim", &mut s.rim);
        get("co2", &mut s.co2_ppm);
        get("mnemiopsis", &mut s.mnemiopsis);
        get("variability", &mut s.variability);
        get("years", &mut s.years);
        if let Some(v) = json_num(text, "seed") { s.seed = v as u64; }
        Ok(s.clamped())
    }

    pub fn to_query(&self) -> String {
        format!("name={}&nutrient={}&mixing={}&bosphorus={}&warming={}&rim={}&co2={}&mnemiopsis={}&variability={}&seed={}&years={}",
            pct_encode(&self.name), num(self.nutrient), num(self.mixing),
            num(self.bosphorus), num(self.warming), num(self.rim),
            num(self.co2_ppm), num(self.mnemiopsis),
            num(self.variability), self.seed, num(self.years))
    }

    pub fn from_query(query: &str) -> Self {
        let mut s = ScenarioState::default();
        for pair in query.trim_start_matches(['?', '#']).split('&') {
            let Some((k, v)) = pair.split_once('=') else { continue };
            let v = pct_decode(v);
            let num = v.parse::<f64>().ok();
            match (k, num) {
                ("name", _) => s.name = v,
                ("nutrient", Some(x)) => s.nutrient = x,
                ("mixing", Some(x)) => s.mixing = x,
                ("bosphorus", Some(x)) => s.bosphorus = x,
                ("warming", Some(x)) => s.warming = x,
                ("rim", Some(x)) => s.rim = x,
                ("co2", Some(x)) => s.co2_ppm = x,
                ("mnemiopsis", Some(x)) => s.mnemiopsis = x,
                ("variability", Some(x)) => s.variability = x,
                ("seed", Some(x)) => s.seed = x as u64,
                ("years", Some(x)) => s.years = x,
                _ => {}
            }
        }
        s.clamped()
    }
}

fn num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v:.6}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_num(text: &str, key: &str) -> Option<f64> {
    let pat = format!("\"{key}\"");
    let at = text.find(&pat)? + pat.len();
    let rest = text[at..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || ".-+eE".contains(c)))
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn json_str(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let at = text.find(&pat)? + pat.len();
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let hex = |c: &mut std::str::Chars| -> Option<u32> {
                        let s: String = c.by_ref().take(4).collect();
                        u32::from_str_radix(&s, 16).ok()
                    };
                    let mut code = hex(&mut chars)?;
                    // Surrogate pair for characters beyond the BMP.
                    if (0xD800..0xDC00).contains(&code) {
                        let mut ahead = chars.clone();
                        if ahead.next() == Some('\\') && ahead.next() == Some('u') {
                            if let Some(low) = hex(&mut ahead).filter(|l| (0xDC00..0xE000).contains(l)) {
                                code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                chars = ahead;
                            }
                        }
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                }
                Some(other) => out.push(other),
                None => return None,
            },
            c => out.push(c),
        }
    }
    None
}

fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn pct_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(
                std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_and_escaped_names_survive() {
        // Truncation must not cut a multi-byte character in half.
        let s = ScenarioState { name: "Черно море ".repeat(40), ..Default::default() };
        let c = s.clamped();
        assert!(c.name.starts_with("Черно"));
        let back = ScenarioState::from_json(&c.to_json()).unwrap();
        assert_eq!(back.name, c.name);
        let t = c.to_json().replace("Черно море", "\\u0427\\u0435");
        assert!(ScenarioState::from_json(&t).unwrap().name.starts_with("Че"));
    }
}
