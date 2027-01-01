//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Pl, Ru });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Devices,
    /// A button that minimises every window.
    Desktop,
    /// Islands of one's own with apps on them.
    Group1,
    Group2,
    Group3,
    Group4,
}

impl Island {
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper, Island::Devices, Island::Desktop, Island::Group1, Island::Group2, Island::Group3, Island::Group4];
    /// Which of the user's own islands this is, from 0.
    pub fn group(self) -> Option<usize> {
        [Island::Group1, Island::Group2, Island::Group3, Island::Group4].iter().position(|g| *g == self)
    }
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub animations: Animations,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// A set of mouse cursors from `qvooth-platform`; empty: Windows' own choice.
    pub cursors: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    pub magnify: bool,
    pub labels: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Whether the pill is there while nothing has been opened out of it.
    pub pill: bool,
    /// Which of those islands are folded into one button.
    pub folded: [bool; 4],
    /// Names of one's own for those islands; empty: the plain one.
    pub names: [String; 4],
    /// A sign in front of each: 0 none, else its place among the signs, from one.
    pub marks: [u8; 4],
    /// The screen an island is on, from one. An island that is not here is on all of them.
    pub screen_of: Vec<(Island, u8)>,
    /// Background icons in the order the user put them; those not named here come after.
    pub tray_order: Vec<String>,
    /// App ids on the islands of one's own.
    pub groups: [Vec<String>; 4],
}
impl Bar {
    /// Whether an app sits on an island that is on the bar, and so not among the other apps.
    pub fn grouped(&self, id: &str) -> bool {
        self.order.iter().filter_map(|i| i.group()).any(|g| self.groups[g].iter().any(|x| x == id))
    }
    /// A background icon numbered by its window used to be remembered by that number. Give such an
    /// entry its lasting name `key`, `bg:program|w|guid`, and drop the older numbers of the same icon.
    pub fn adopt(&mut self, key: &str) -> bool {
        let Some((program, guid)) = key.split_once("|w|") else { return false };
        let guid = guid.split('#').next().unwrap_or(guid);
        // Window numbers are large; the small ones a program chooses itself stay as they are.
        let old = |x: &str| {
            let n = x.strip_prefix(program).and_then(|r| r.strip_prefix('|')).and_then(|r| r.strip_suffix(guid)).and_then(|r| r.strip_suffix('|'));
            n.and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n > 0xFFFF)
        };
        let mut there = self.groups.iter().any(|g| g.iter().any(|x| x == key));
        let mut changed = false;
        for g in &mut self.groups {
            g.retain_mut(|x| {
                if !old(x) {
                    return true;
                }
                changed = true;
                let first = !std::mem::replace(&mut there, true);
                if first {
                    *x = key.to_string();
                }
                first
            });
        }
        changed
    }
    /// The background icon `key` takes the place of `target`; `shown` are those to be seen, as they
    /// stand now. Icons of programs that are not running keep their places.
    pub fn move_tray(&mut self, shown: &[String], key: &str, target: &str) {
        let at = |k: &str| shown.iter().position(|s| s == k);
        let (Some(from), Some(to)) = (at(key), at(target)) else { return };
        let mut now = shown.to_vec();
        let moved = now.remove(from);
        now.insert(to, moved);
        for k in shown {
            if !self.tray_order.contains(k) {
                self.tray_order.push(k.clone());
            }
        }
        let mut next = now.into_iter();
        for slot in self.tray_order.iter_mut().filter(|s| shown.contains(s)) {
            if let Some(k) = next.next() {
                *slot = k;
            }
        }
    }
    /// Which screen that island is on: 0 all.
    pub fn screen(&self, i: Island) -> u8 {
        self.screen_of.iter().find(|s| s.0 == i).map_or(0, |s| s.1)
    }
    pub fn set_screen(&mut self, i: Island, n: u8) {
        self.screen_of.retain(|s| s.0 != i);
        if n > 0 {
            self.screen_of.push((i, n));
        }
    }
    /// Whether the island is on screen `n` of `of`. A screen that is gone hides nothing.
    pub fn on_screen(&self, i: Island, n: usize, of: usize) -> bool {
        let s = self.screen(i) as usize;
        !self.all_screens || n == 0 || s == 0 || s > of || s == n
    }
    /// Puts an app on that island, or takes it off; it is never on two.
    pub fn toggle_group(&mut self, g: usize, id: &str) {
        let was = self.groups[g].iter().any(|x| x == id);
        for group in &mut self.groups {
            group.retain(|x| x != id);
        }
        if !was {
            self.groups[g].push(id.into());
        }
    }
    /// Puts an entry on that island where `target` is now, or at the end. It leaves any other island.
    pub fn place(&mut self, g: usize, id: &str, target: Option<&str>) {
        let at = target.and_then(|t| self.groups[g].iter().position(|x| x == t));
        // An entry that stays has nowhere to go when nothing is pointed at.
        if target.is_none() && self.groups[g].iter().any(|x| x == id) {
            return;
        }
        for group in &mut self.groups {
            group.retain(|x| x != id);
        }
        let at = at.unwrap_or(usize::MAX).min(self.groups[g].len());
        self.groups[g].insert(at, id.into());
    }
    /// Swaps an island with its neighbour: `-1` to the left, `1` to the right.
    pub fn shift(&mut self, i: Island, by: isize) {
        if let Some(at) = self.order.iter().position(|x| *x == i) {
            if let Some(to) = at.checked_add_signed(by).filter(|to| *to < self.order.len()) {
                self.order.swap(at, to);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    /// Say when a wireless device has this much left or less; 0 never.
    pub low_battery: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

/// Window animations; see the `qvooth-anim` crate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animations {
    pub on: bool,
    pub minimize: bool,
    pub restore: bool,
    pub close: bool,
    pub switch: bool,
    /// Also when a program hides its window to the notification area.
    pub tray: bool,
    pub fold: Fold,
    pub gone: Gone,
    pub pace: Pace,
}
impl Default for Animations {
    fn default() -> Self {
        Animations { on: false, minimize: true, restore: true, close: true, switch: true, tray: false, fold: Fold::Genie, gone: Gone::Shatter, pace: Pace::Usual }
    }
}

/// How a window leaves for the bar and comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fold {
    Genie,
    Shrink,
    Swell,
    Stripes,
}
impl Fold {
    pub const ALL: [Fold; 4] = [Fold::Genie, Fold::Shrink, Fold::Swell, Fold::Stripes];
}

/// How a closed window goes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gone {
    Shatter,
    Thanos,
    Tv,
    Melt,
}
impl Gone {
    pub const ALL: [Gone; 4] = [Gone::Shatter, Gone::Thanos, Gone::Tv, Gone::Melt];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pace {
    Fast,
    Usual,
    Slow,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true, cursors: String::new(),
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Devices, Ai, Desktop],
            all_screens: true,
            hide: Hide::Never,
            reserve_space: true,
            magnify: true,
            labels: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            groups: Default::default(),
            pill: true,
            folded: Default::default(),
            names: Default::default(),
            marks: Default::default(),
            screen_of: vec![],
            tray_order: Default::default(),
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![], low_battery: 20 }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            animations: section(&t, "animations"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        // The button in the corner has no place in the row, so it must not stand between two that have one.
        if let Some(at) = self.bar.order.iter().position(|i| *i == Island::Desktop) {
            let corner = self.bar.order.remove(at);
            self.bar.order.push(corner);
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        if !self.look.accent.is_empty() && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_animations_are_read_back() {
        let dir = std::env::temp_dir().join(format!("qvooth-anim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, "[animations]\non = true\ngone = \"tv\"\nfold = \"nonsense\"\n").unwrap();
        let a = Config::load(&file).animations;
        assert!(a.on && a.gone == Gone::Tv && a.fold == Fold::Genie);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn own_islands() {
        let mut c = Config::default();
        c.bar.toggle_group(0, "a");
        assert!(!c.bar.grouped("a"));
        c.bar.order.push(Island::Group1);
        c.bar.order.push(Island::Group2);
        assert!(c.bar.grouped("a"));
        c.bar.toggle_group(1, "a");
        c.repair();
        assert_eq!((c.bar.groups[0].len(), c.bar.groups[1].len()), (0, 1));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        let first = c.bar.order[0];
        c.bar.shift(first, -1);
        assert_eq!(c.bar.order[0], first);
        c.bar.shift(first, 1);
        assert_eq!(c.bar.order[1], first);
    }
    #[test]
    fn islands_on_screens() {
        let mut b = Bar { all_screens: true, ..Default::default() };
        b.set_screen(Island::Group1, 2);
        assert!(b.on_screen(Island::Group1, 2, 2) && !b.on_screen(Island::Group1, 1, 2));
        assert!(b.on_screen(Island::Group1, 1, 1), "the second screen was unplugged");
        assert!(b.on_screen(Island::Group2, 1, 2));
        b.set_screen(Island::Group1, 0);
        assert!(b.screen_of.is_empty());
    }
    #[test]
    fn entries_change_places() {
        let mut b = Bar::default();
        for id in ["a", "b", "c"] {
            b.place(0, id, None);
        }
        b.place(0, "a", Some("c"));
        assert_eq!(b.groups[0], ["b", "c", "a"]);
        b.place(0, "a", Some("b"));
        assert_eq!(b.groups[0], ["a", "b", "c"]);
        b.place(0, "b", None);
        assert_eq!(b.groups[0], ["a", "b", "c"]);
        b.place(1, "b", None);
        assert_eq!((b.groups[0].len(), b.groups[1].len()), (2, 1));
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("qvooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
    }
}

#[cfg(test)]
mod adopted {
    use super::Bar;
    #[test]
    fn an_icon_numbered_by_its_window_is_found_again() {
        let mut bar = Bar::default();
        bar.groups[0] = ["bg:a.exe|132204|0", "bg:b.exe|132204|0", "bg:a.exe|3|0", "bg:a.exe|786610|0"].map(String::from).to_vec();
        assert!(bar.adopt("bg:a.exe|w|0"));
        assert_eq!(bar.groups[0], ["bg:a.exe|w|0", "bg:b.exe|132204|0", "bg:a.exe|3|0"]);
        assert!(!bar.adopt("bg:a.exe|w|0"));
        assert!(!bar.adopt("bg:a.exe|3|0"));
    }
}

#[cfg(test)]
mod tray_order {
    use super::Bar;
    #[test]
    fn a_closed_program_keeps_its_place() {
        let mut bar = Bar::default();
        let all = ["a", "b", "c"].map(String::from);
        bar.move_tray(&all, "c", "a");
        assert_eq!(bar.tray_order, ["c", "a", "b"]);
        // Without "a" running the other two change places around it.
        bar.move_tray(&["c".into(), "b".into()], "b", "c");
        assert_eq!(bar.tray_order, ["b", "a", "c"]);
    }
}
