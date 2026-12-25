//! Batteries of wireless devices, as `smooth --devices` prints them.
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

/// `None` when this is not what the reader prints.
pub fn parse(json: &str) -> Option<Vec<Device>> {
    serde_json::from_str(json.trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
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
