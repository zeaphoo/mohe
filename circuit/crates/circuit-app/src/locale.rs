//! Locale support: port of CirSim's loadLocale/LS mechanism.
//! Files use the circuitjs `"key"="value"` line format.
//!
//! Locale files are embedded at compile time (`include_str!`), so the same
//! code works natively and in the browser (no filesystem in wasm).

use std::collections::HashMap;

/// Embedded `assets/locale_zh.txt` (the only shipped locale besides English).
const LOCALE_ZH: &str = include_str!("../../../assets/locale_zh.txt");

pub struct Locale {
    map: HashMap<String, String>,
}

impl Locale {
    pub fn english() -> Self {
        Locale {
            map: HashMap::new(),
        }
    }

    // loads the embedded locale_<name>.txt; falls back to English on any error
    pub fn load(name: &str) -> Self {
        let mut loc = Locale::english();
        if name == "zh" {
            loc.map = parse_locale(LOCALE_ZH);
        }
        loc
    }

    // Java CirSim.LS: translate a string, falling back to the key itself
    pub fn tr(&self, key: &str) -> String {
        self.map
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }
}

// parse lines of the form "key"="value" (same format as circuitjs1's
// locale_*.txt files); other lines are ignored
fn parse_locale(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('"') else {
            continue;
        };
        let Some(end) = rest.find('"') else {
            continue;
        };
        let key = &rest[..end];
        let rest = rest[end + 1..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('"') else {
            continue;
        };
        let rest = rest.trim_end();
        let Some(value) = rest.strip_suffix('"') else {
            continue;
        };
        map.insert(key.to_string(), value.to_string());
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_locale_format() {
        let m = parse_locale(
            "\" bad connections\"=\" fehlerhafte Verbindungen\"\n\
             \"# of Inputs\"=\"# der Eingänge\"\n\
             not a line\n",
        );
        assert_eq!(m.get(" bad connections").unwrap(), " fehlerhafte Verbindungen");
        assert_eq!(m.get("# of Inputs").unwrap(), "# der Eingänge");
    }

    #[test]
    fn zh_locale_loads() {
        let loc = Locale::load("zh");
        assert_eq!(loc.tr("File"), "文件");
        assert_eq!(loc.tr("Resistor"), "电阻器");
        // unknown keys fall back to themselves
        assert_eq!(loc.tr("no such key"), "no such key");
    }
}
