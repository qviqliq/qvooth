//! Batteries of wireless devices, as `qvoosth --devices` prints them.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Device {
    pub name: String,
    /// "mouse", "headset", "keyboard", "gamepad", "phone" or "other".
    pub kind: String,
    /// 0–100, below zero when the device does not say.
    pub percent: i32,
    pub charging: bool,
    pub full: bool,
    pub asleep: bool,
    pub connected: bool,
}
impl Device {
    pub fn known(&self) -> Option<u32> {
        (0..=100).contains(&self.percent).then_some(self.percent as u32)
    }
    pub fn low(&self) -> bool {
        !self.charging && self.known().is_some_and(|p| p <= 20)
    }
}

/// The devices that have just run low: each is told once, and again only after it was charged.
pub fn newly_low(list: &[Device], limit: u8, told: &mut Vec<String>) -> Vec<(String, u32)> {
    let mut out = vec![];
    for d in list.iter().filter(|d| d.connected) {
        let Some(p) = d.known() else { continue };
        let was = told.contains(&d.name);
        if d.charging || p > limit as u32 + 5 {
            told.retain(|n| *n != d.name);
        } else if !was && limit > 0 && p <= limit as u32 {
            told.push(d.name.clone());
            out.push((d.name.clone(), p));
        }
    }
    out
}

/// `None` when this is not what the reader prints.
pub fn parse(json: &str) -> Option<Vec<Device>> {
    serde_json::from_str(json.trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_once_that_one_runs_low() {
        let d = |percent, charging| vec![Device { name: "X".into(), percent, charging, connected: true, ..Default::default() }];
        let mut told = vec![];
        assert!(newly_low(&d(50, false), 20, &mut told).is_empty());
        assert_eq!(newly_low(&d(19, false), 20, &mut told), [("X".to_string(), 19)]);
        assert!(newly_low(&d(18, false), 20, &mut told).is_empty());
        assert!(newly_low(&d(22, false), 20, &mut told).is_empty() && newly_low(&d(20, false), 20, &mut told).is_empty());
        newly_low(&d(19, true), 20, &mut told);
        assert_eq!(newly_low(&d(19, false), 20, &mut told).len(), 1);
        assert!(newly_low(&d(5, false), 0, &mut vec![]).is_empty());
    }
    #[test]
    fn reads_the_reader() {
        let v = parse(r#"[{"key":"k","name":"X5","kind":"mouse","percent":15,"charging":false,"connected":true,"measuredAt":null}]
"#)
        .unwrap();
        assert_eq!((v[0].name.as_str(), v[0].known(), v[0].low()), ("X5", Some(15), true));
        assert_eq!(parse("[]"), Some(vec![]));
        assert_eq!(parse("boom"), None);
    }
}
