//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{island_name, island_title, limit, utc, MARKS};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use qvooth_core::config::*;
use qvooth_downloads::Pref;
use qvooth_core::date::minutes;
use qvooth_core::i18n::{plural, tr};
use qvooth_core::release::Version;
use qvooth_core::usage::seats;
use qvooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::Downloads => (g::DOWNLOAD, tr("Downloads")),
        Page::Cursors => (g::MOUSE, tr("Cursors")),
        Page::Animations => (g::PLAY, tr("Animations")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(qvooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(37.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// The frame of one setting, with a control of width `ctl`; returns the place for it.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, 14.0, c.card);
        let q = r.inset(16.0, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(q)
    }
    /// An island with buttons that move it along the bar.
    fn order(&mut self, title: &str, i: Island, left: bool, right: bool) {
        if let Some(q) = self.row(title, "", 76.0) {
            for (x, on, glyph, label, by) in [(q.right() - 72.0, left, g::LEFT, tr("Move left"), -1), (q.right() - 34.0, right, g::RIGHT, tr("Move right"), 1)] {
                if on {
                    let act = Act::Set(Rc::new(move |c: &mut Config| c.bar.shift(i, by)));
                    self.ui.icon_button(rect(x, q.cy() - 16.0, 32.0, 32.0), glyph, label, act);
                    if let Some(s) = self.ui.out.spots.last_mut() {
                        s.detail = title.into();
                    }
                }
            }
        }
    }
    /// The sign of an island, one of a row or none.
    fn marks(&mut self, g: usize, now: u8) {
        let w = 34.0 * (MARKS.len() + 1) as f32;
        let Some(q) = self.row(tr("Sign of the island"), "", w) else { return };
        for n in 0..=MARKS.len() {
            let r = rect(q.right() - w + 34.0 * n as f32, q.cy() - 16.0, 32.0, 32.0);
            if n == now as usize {
                self.ui.p.fill(r, 10.0, self.ui.c.track);
            }
            let label = if n == 0 { tr("No sign").to_string() } else { format!("{} {n}", tr("Sign of the island")) };
            let act = Act::Set(Rc::new(move |c: &mut Config| c.bar.marks[g] = n as u8));
            let glyph = if n == 0 { g::CLOSE } else { MARKS[n - 1] };
            self.ui.icon_button(r, glyph, &label, act).role = Role::Radio(n == now as usize);
        }
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(q) = self.row(title, sub, 44.0) {
            self.ui.toggle(q, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        self.choose(title, sub, &v);
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 32.0) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A button with a picture of the cursors before it.
    fn cursor(&mut self, title: &str, sub: &str, id: &str, label: &str, act: Act) {
        const TILE: f32 = 166.0;
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        let Some(q) = self.row(title, sub, TILE + 10.0 + w) else { return };
        if let Some(picture) = self.ui.st.cursor_pictures.iter().find(|p| p.id == id) {
            let tile = rect(q.right() - w - 10.0 - TILE, q.cy() - 20.0, TILE, 40.0);
            // Neither black nor white cursors are lost on grey.
            self.ui.p.fill(tile, 11.0, qvooth_core::color::rgb(0x8d93a1));
            let strip = tile.center(160.0, 32.0);
            self.ui.p.image(&picture.strip, strip, 0.0, 1.0);
            if !picture.frames.is_empty() {
                static SINCE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                let frame = SINCE.get_or_init(std::time::Instant::now).elapsed().as_millis() / picture.ms.max(1) as u128;
                let at = rect(strip.x + 32.0 * qvooth_platform::cursors::WAITS as f32, strip.y, 32.0, 32.0);
                self.ui.p.image(&picture.frames[frame as usize % picture.frames.len()], at, 0.0, 1.0);
            }
        }
        self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 32.0) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "English" => Lang::En, "Polski" => Lang::Pl, "Русский" => Lang::Ru));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.toggle(tr("Show the pill"), tr("Without it music and notifications do not appear on the bar"), cfg.bar.pill, |c| c.bar.pill ^= true);
            l.note(tr("Drag islands along the bar to arrange them."));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed()) {
                let on = cfg.bar.order.contains(&i);
                l.switch(&island_title(st, i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            l.section(tr("Order of islands"));
            let row: Vec<_> = cfg.bar.order.iter().copied().filter(|i| *i != Island::Desktop).collect();
            for (at, i) in row.iter().copied().enumerate() {
                l.order(&island_title(st, i), i, at > 0, at + 1 < row.len());
            }
            for (g, island) in [Island::Group1, Island::Group2, Island::Group3, Island::Group4].into_iter().enumerate() {
                if !cfg.bar.order.contains(&island) {
                    continue;
                }
                l.section(&island_title(st, island));
                l.field(tr("Name of the island"), "", Field::Island(g as u8), island_name(island));
                l.marks(g, cfg.bar.marks[g]);
                l.note(tr("Apps of the quick access bar. What is switched on moves to this island."));
                let mut ids = st.pins().to_vec();
                ids.extend(cfg.bar.groups[g].iter().filter(|x| !st.pins().contains(x)).cloned());
                for id in ids {
                    let on = cfg.bar.groups[g].contains(&id);
                    let k = id.clone();
                    l.switch(&st.entry_name(&id), "", on, Act::Set(Rc::new(move |c| c.bar.toggle_group(g, &k))));
                }
            }
            if cfg.bar.all_screens {
                l.section(tr("Islands by screen"));
                let screens = st.screen_ids.len();
                if screens < 2 {
                    l.note(tr("There is one screen now. With a second one each island can have its own place."));
                } else {
                    for i in cfg.bar.order.iter().copied() {
                        let now = cfg.bar.screen(i);
                        let labels: Vec<String> = (0..=screens.min(4)).map(|n| if n == 0 { tr("All").to_string() } else { n.to_string() }).collect();
                        let items: Vec<Pick> = labels.iter().enumerate().map(|(n, s)| (s.as_str(), now == n as u8, Rc::new(move |c: &mut Config| c.bar.set_screen(i, n as u8)) as Change)).collect();
                        l.pick(&island_title(st, i), "", &items);
                    }
                }
            }
            l.section(tr("Apps"));
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
            l.pick(tr("Low battery of devices"), tr("Says once when a mouse or a headset runs low"), picks!(cfg.alerts.low_battery, alerts.low_battery; tr("Off") => 0, "10%" => 10, "20%" => 20, "30%" => 30));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { qvooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(qvooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::Downloads => downloading(l),
        Page::Cursors => pointing(l),
        Page::Animations => animating(l),
        Page::About => {
            l.section(qvooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Qvooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

fn downloading(l: &mut List) {
    let st = l.ui.st;
    let Some(p) = &st.prefs else {
        l.note(st.no_downloads.as_deref().unwrap_or(tr("Downloading is not running now")));
        return;
    };
    let flip = |l: &mut List, title: &str, sub: &str, on: bool, f: fn(bool) -> Pref| l.switch(title, sub, on, Act::Pref(f(!on)));
    let some = |items: &[(&str, u64)], now: u64, f: fn(u64) -> Pref| items.iter().map(|&(label, v)| (label.to_string(), v == now, Act::Pref(f(v)))).collect::<Vec<_>>();
    l.section(tr("From the browser"));
    flip(l, tr("Take over the browser's downloads"), tr("Needs the Prism extension in the browser"), p.capture, Pref::Capture);
    l.switch(tr("Download at once, without asking"), tr("A file of the same name is kept, the new one is numbered"), !p.ask, Act::Pref(Pref::Ask(!p.ask)));
    l.section(tr("Files"));
    l.button(tr("Folder for downloads"), &p.folder.to_string_lossy(), tr("Change"), Act::PickFolder);
    flip(l, tr("Sort into folders by kind"), tr("Video, music, documents and so on"), p.sort, Pref::Sort);
    l.section(tr("Speed"));
    l.choose(tr("Downloads at once"), "", &some(&[(tr("No limit"), 0), ("1", 1), ("3", 3), ("5", 5)], p.at_once.into(), |v| Pref::AtOnce(v as u32)));
    l.choose(tr("Connections per file"), "", &some(&[("4", 4), ("8", 8), ("16", 16), ("32", 32)], p.connections.into(), |v| Pref::Connections(v as u8)));
    l.choose(tr("Speed limit, MB/s"), "", &some(&[(tr("No limit"), 0), ("1", 1 << 20), ("5", 5 << 20), ("10", 10 << 20)], p.limit, Pref::Limit));
    l.section(tr("Queue timetable"));
    let hours = |list: &[u8], now: Option<u8>, off: &str, f: fn(Option<u8>) -> Pref| {
        std::iter::once(None).chain(list.iter().copied().map(Some)).map(|h| (h.map_or_else(|| off.to_string(), |h| format!("{h:02}:00")), h == now, Act::Pref(f(h)))).collect::<Vec<_>>()
    };
    l.choose(tr("Start the queue at"), tr("What was put off with “Later”"), &hours(&[0, 2, 23], p.start, tr("Off"), Pref::Start));
    l.choose(tr("Stop it at"), "", &hours(&[7, 9, 18], p.stop, tr("Never"), Pref::Stop));
    l.section(tr("Other"));
    flip(l, tr("Carry on with unfinished downloads at start"), "", p.resume, Pref::Resume);
    flip(l, tr("Notify about downloads"), "", p.notify, Pref::Notify);
}

fn animating(l: &mut List) {
    let st = l.ui.st;
    let a = &st.cfg.animations;
    l.toggle(tr("Window animations"), tr("Nothing is put into other programs, so games and anti-cheat are not touched"), a.on, |c| c.animations.on ^= true);
    if !a.on {
        return;
    }
    l.section(tr("What is animated"));
    l.toggle(tr("Minimising"), "", a.minimize, |c| c.animations.minimize ^= true);
    l.toggle(tr("Restoring"), "", a.restore, |c| c.animations.restore ^= true);
    l.toggle(tr("Closing"), "", a.close, |c| c.animations.close ^= true);
    l.toggle(tr("Switching with Alt+Tab"), "", a.switch, |c| c.animations.switch ^= true);
    l.toggle(tr("Hiding to the notification area"), "", a.tray, |c| c.animations.tray ^= true);
    l.section(tr("Style"));
    l.pick(tr("Minimise and restore"), "", picks!(a.fold, animations.fold; tr("Genie") => Fold::Genie, tr("Shrink") => Fold::Shrink, tr("Swell") => Fold::Swell, tr("Stripes") => Fold::Stripes));
    l.pick(tr("Closing effect"), "", picks!(a.gone, animations.gone; tr("Shatter") => Gone::Shatter, tr("Thanos snap") => Gone::Thanos, tr("Old TV") => Gone::Tv, tr("Melt") => Gone::Melt));
    l.pick(tr("Speed"), "", picks!(a.pace, animations.pace; tr("Fast") => Pace::Fast, tr("Usual") => Pace::Usual, tr("Slow") => Pace::Slow));
    l.note(tr("Games over the whole screen are not animated."));
}

/// Read once when the settings are opened.
pub fn cursor_pictures() -> Vec<CursorPicture> {
    use qvooth_platform::cursors::{self, CUSTOM, SETS};
    let root = qvooth_platform::util::data_dir().join("cursors");
    let own = cursors::own_preview(&root).map(|p| ("", p));
    let brought = cursors::custom_preview(&root).map(|p| (CUSTOM, p));
    let sets = SETS.iter().filter_map(|s| cursors::preview(s.id).map(|p| (s.id, p)));
    let bitmap = |p: qvooth_platform::image::Pixels| qvooth_compose::Bitmap::new(p.w, p.h, p.bgra);
    own.into_iter().chain(brought).chain(sets).map(|(id, p)| CursorPicture { id, strip: bitmap(p.strip), frames: p.frames.into_iter().map(bitmap).collect(), ms: p.ms }).collect()
}

fn pointing(l: &mut List) {
    let st = l.ui.st;
    let now = st.cfg.look.cursors.as_str();
    let root = qvooth_platform::util::data_dir().join("cursors");
    let chosen = |l: &mut List, title: &str, sub: &str, id: &str, here: bool| {
        if now == id {
            l.cursor(title, sub, id, tr("Chosen"), Act::None);
        } else {
            l.cursor(title, sub, id, if here { tr("Choose") } else { tr("Get it") }, Act::Cursors(id.into()));
        }
    };
    if let Some(e) = &st.cursor_error {
        l.note(e);
    }
    let own = qvooth_platform::cursors::own_name(&root);
    chosen(l, tr("My cursor"), &own, "", true);
    l.section(tr("Your set"));
    if qvooth_platform::cursors::have(&root, qvooth_platform::cursors::CUSTOM) {
        let name = qvooth_platform::cursors::custom_name(&root);
        chosen(l, tr("Your set"), &name, qvooth_platform::cursors::CUSTOM, true);
    }
    l.button(tr("From a folder"), tr("A folder with .cur and .ani files"), tr("Choose"), Act::CursorsFrom(true));
    l.button(tr("From an archive"), tr("A zip, 7z or rar file with cursors"), tr("Choose"), Act::CursorsFrom(false));
    l.section(tr("Sets"));
    for s in &qvooth_platform::cursors::SETS {
        if st.cursor_busy == Some(s.id) {
            l.cursor(tr(s.name), tr("Downloading…"), s.id, "…", Act::None);
            continue;
        }
        let here = qvooth_platform::cursors::have(&root, s.id);
        let size = format!("{:.1} {}", s.size as f64 / 1e6, tr("MB"));
        chosen(l, tr(s.name), if here { tr("Downloaded") } else { &size }, s.id, here);
    }
    l.note(tr("Cursors by ful1e5 (github.com/ful1e5), GPL-3.0. A set is fetched from there when you first choose it."));
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 290.0) else { return };
    let c = l.ui.c;
    let choices = ["", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let col = qvooth_core::color::Color::parse(hex).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if hex.is_empty() {
            l.ui.center("A", r, 11.0, 600, qvooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = if hex.is_empty() { tr("Automatic") } else { hex };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
