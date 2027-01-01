//! Everything the interface can show, and everything it can ask for.
use qvooth_compose::Bitmap;
use qvooth_core::agents::{Agent, Phase};
use qvooth_core::color::{Color, Palette};
use qvooth_core::config::{Agents, Config, Island};
use qvooth_core::date::Date;
use qvooth_core::edit::TextBox;
use qvooth_core::feeds::{Town, Weather};
use qvooth_core::ics::Event;
use qvooth_core::release::{Release, Version};
use qvooth_core::stash::{Sort, Stash};
use qvooth_core::store::{OwnEvent, ScreenTime, Todo};
use qvooth_core::tasks::Task;
use qvooth_core::usage::Plan;
use qvooth_platform as os;
use qvooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Wifi,
    Bluetooth,
    Sound,
    Power,
    Downloads,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Cursors,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    Downloads,
    Animations,
    About,
}
impl Page {
    pub const ALL: [Page; 14] = [Page::General, Page::Look, Page::Cursors, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Downloads, Page::Animations, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The name of one of the islands of one's own.
    Island(u8),
    /// An address to download.
    Download,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Download {
    /// An offer is taken in the quality of this number: now, or from the queue.
    Pick(u8, bool),
    Drop,
    /// What waits in the queue starts now.
    StartQueue,
    /// The pasted link goes into the queue.
    Later,
    Pause,
    Resume,
    Remove,
    Take,
    Refuse,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    NightLight(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Download(Download, String),
    Pref(qvooth_downloads::Pref),
    /// Use a set of cursors; empty: the ones from before.
    Cursors(String),
    /// Bring one's own cursors: from a folder, else from an archive.
    CursorsFrom(bool),
    PickFolder,
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// Minimise every window, or bring them back.
    ShowDesktop,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

/// A set of cursors as the settings show it.
pub struct CursorPicture {
    pub id: &'static str,
    pub strip: Rc<Bitmap>,
    pub frames: Vec<Rc<Bitmap>>,
    pub ms: u32,
}
pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    /// The apps that sit on islands of one's own.
    pub grouped: Vec<Task>,
    /// What "minimise all" put away, to be brought back.
    pub minimized: Vec<isize>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them: the id and the program.
    pub shortcuts: Vec<(String, String)>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,
    /// A lasting name for each of them, to remember which island it was put on.
    pub tray_keys: Vec<String>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    /// Wireless devices; `None` before the first reading, `Some(None)` when it failed.
    pub devices: Option<Option<Vec<qvooth_core::devices::Device>>>,
    pub downloads: Vec<qvooth_downloads::Row>,
    pub offer: Option<qvooth_downloads::Offer>,
    pub prefs: Option<qvooth_downloads::Prefs>,
    /// The set of cursors being fetched, and why the last one did not arrive.
    pub cursor_busy: Option<&'static str>,
    pub cursor_error: Option<String>,
    /// A picture of each set; under the empty name, of the user's own cursors.
    pub cursor_pictures: Vec<CursorPicture>,
    /// Why there is no downloading here.
    pub no_downloads: Option<String>,
    /// Devices already said to be low.
    pub low_told: Vec<String>,
    /// The screens, in their order.
    pub screen_ids: Vec<isize>,
    /// When each program was last in front: its notifications from before are no longer news.
    pub seen: HashMap<String, i64>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = qvooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            downloads: vec![],
            offer: None,
            prefs: None,
            cursor_busy: None,
            cursor_error: None,
            cursor_pictures: vec![],
            no_downloads: None,
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            seen: Default::default(),
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            tray_keys: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            devices: None,
            low_told: vec![],
            screen_ids: vec![],
            grouped: vec![],
            minimized: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use qvooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        qvooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    /// The sound of the program that plays the current track.
    pub fn player_sound(&self) -> Option<&os::audio::Session> {
        let t = self.track.as_ref()?;
        let task = self.task(&t.app);
        let windows = self.wins.iter().filter(|w| w.aumid == t.app || task.is_some_and(|k| k.windows.contains(&w.hwnd)));
        let mut known: Vec<&str> = windows.map(|w| w.exe.as_str()).collect();
        known.extend(self.app(&t.app).map(|a| a.target.as_str()));
        player_session(&t.app, t.playing, &known, &self.sound.sessions)
    }
    /// The player among the windows of an app, so that its buttons can stand with them.
    pub fn player_of(&self, id: &str) -> Option<&os::media::Player> {
        let windows: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let players = &self.track.as_ref()?.players;
        let named = |p: &&os::media::Player| p.app.eq_ignore_ascii_case(id) || windows.iter().any(|w| p.app.eq_ignore_ascii_case(&w.aumid));
        players.iter().find(named).or_else(|| players.iter().find(|p| windows.iter().any(|w| plays_as(&p.app.to_lowercase(), &w.exe))))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// Where the background icon of that lasting name is now, if it can be shown.
    pub fn tray_at(&self, key: &str) -> Option<usize> {
        let i = self.tray_keys.iter().position(|k| k == key)?;
        self.tray.get(i).filter(|t| !t.hidden && t.image.is_some()).map(|_| i)
    }
    /// What an entry of an island is called: an app, or a background icon.
    pub fn entry_name(&self, id: &str) -> String {
        let Some(rest) = id.strip_prefix("bg:") else { return self.app_name(id) };
        let tip = self.tray_at(id).map(|i| self.tray[i].tip.replace(['\r', '\n'], " "));
        tip.filter(|t| !t.is_empty()).unwrap_or_else(|| rest.split('|').next().unwrap_or(rest).to_string())
    }
    /// The button of an app, wherever it is on the bar.
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().chain(&self.grouped).find(|t| t.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// How much is waiting in a program, for the number on its button.
    pub fn waiting(&self, id: &str) -> u32 {
        let said = self.task(id).into_iter().flat_map(|t| &t.windows).filter_map(|h| self.wins.iter().find(|w| w.hwnd == *h)).map(|w| qvooth_core::tasks::title_count(id, &w.title)).max().unwrap_or(0);
        if self.owner.get(&self.active).is_some_and(|a| a == id) {
            return said;
        }
        let since = self.seen.get(id).copied().unwrap_or(0);
        let told = self.notes.iter().filter(|n| n.at > since && n.aumid.eq_ignore_ascii_case(id)).count() as u32;
        said.max(told)
    }
    /// Does the background icon of a program say that something is unread?
    pub fn marked(&self, id: &str) -> bool {
        let Some(file) = qvooth_core::tasks::badging(id) else { return false };
        self.tray.iter().zip(&self.tray_keys).any(|(t, key)| {
            key.strip_prefix("bg:").is_some_and(|k| k.starts_with(file)) && t.image.as_ref().is_some_and(|p| qvooth_core::tasks::red_dot(p.w as usize, &p.bgra))
        })
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

/// Does the player Windows calls `id`, in small letters, look like this program?
fn plays_as(id: &str, exe: &str) -> bool {
    let exe = exe.to_lowercase();
    // A package is named `Family_hash!App`, and its programs live in a folder that starts with `Family_`.
    let family = id.split_once('!').and_then(|(f, _)| f.split_once('_')).map(|(f, _)| format!(r"\windowsapps\{f}_"));
    let stem = os::util::file_stem(&exe);
    family.is_some_and(|f| exe.contains(&f)) || (stem.len() >= 3 && id.contains(&stem))
}

/// Which program's sound belongs to the player Windows calls `id`. `known` are programs seen
/// under that name; players without a window are found by their name.
fn player_session<'a>(id: &str, playing: bool, known: &[&str], sessions: &'a [os::audio::Session]) -> Option<&'a os::audio::Session> {
    let programs = || sessions.iter().filter(|s| !s.exe.is_empty());
    if let Some(s) = programs().find(|s| known.iter().any(|k| k.eq_ignore_ascii_case(&s.exe))) {
        return Some(s);
    }
    let id = id.to_lowercase();
    if let Some(s) = programs().find(|s| plays_as(&id, &s.exe)) {
        return Some(s);
    }
    // The only program that makes a sound while something plays is the one.
    let mut loud = programs().filter(|s| s.playing);
    loud.next().filter(|_| playing && loud.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_is_found_among_the_programs_that_sound() {
        let ses = |exe: &str, playing| os::audio::Session { exe: exe.into(), volume: 1.0, muted: false, playing };
        let all = [ses("", true), ses(r"C:\Games\dota2.exe", true), ses(r"C:\Opera\opera.exe", true), ses(r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2_x64__z\Spotify.exe", false), ses(r"C:\Helium\chrome.exe", false)];
        let found = |id, known: &[&str]| player_session(id, true, known, &all).map(|s| os::util::file_stem(&s.exe).to_lowercase());
        assert_eq!(found("Helium", &[r"c:\helium\CHROME.exe"]).as_deref(), Some("chrome"));
        assert_eq!(found("Opera Software.OperaGXStable", &[]).as_deref(), Some("opera"));
        assert_eq!(found("SpotifyAB.SpotifyMusic_z!Spotify", &[]).as_deref(), Some("spotify"));
        // Two programs sound and neither is it: better no control than the wrong one.
        assert_eq!(found("308046B0AF4A39CB", &[]), None);
        assert_eq!(player_session("308046B0AF4A39CB", true, &[], &all[..2]).map(|s| s.playing), Some(true));
        assert!(player_session("308046B0AF4A39CB", false, &[], &all[..2]).is_none());
    }
    #[test]
    fn each_player_stands_with_its_own_windows() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        let win = |hwnd, aumid: &str, exe: &str| os::wins::Win { hwnd, title: "w".into(), aumid: aumid.into(), exe: exe.into(), pid: 1, minimized: false, monitor: 1 };
        st.wins = vec![win(1, "", r"C:\Programs\MusiQ\MusiQ.exe"), win(2, "Opera.GX.1", r"C:\Opera\opera.exe"), win(3, "", r"C:\Windows\notepad.exe")];
        st.owner = [(1, "musiq"), (2, "opera"), (3, "notepad")].map(|(h, o)| (h, o.to_string())).into();
        let player = |app: &str, playing| os::media::Player { app: app.into(), playing, can_next: true, can_prev: true };
        assert!(st.player_of("musiq").is_none());
        // The one that is followed is Opera; MusiQ is paused and has its buttons all the same.
        st.track = Some(os::media::Track {
            app: "Opera.GX.1".into(),
            title: "t".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            players: vec![player("MusiQ.exe", false), player("Opera.GX.1", true)],
        });
        let found = |id| st.player_of(id).map(|p| (p.app.as_str(), p.playing));
        assert_eq!(found("musiq"), Some(("MusiQ.exe", false)));
        assert_eq!(found("opera"), Some(("Opera.GX.1", true)));
        assert_eq!(found("notepad"), None);
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}
