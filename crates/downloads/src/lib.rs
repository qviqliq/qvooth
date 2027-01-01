//! Prism's download engine inside Qvooth. The engine is Prism's own, unchanged; here is only
//! what Qvooth's panel needs of it: a short list to show and a few things to do with it.
use prism_core::events::CoreEvent;
use prism_core::manager::{BatchDecision, Core, CoreOptions, NewItem, StartMode, VideoDecision};
use prism_core::model::{DownloadItem, Status};
use prism_torrent::TorrentSource;
use prism_native_host::registration::{self, RegisterOptions};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many downloads the panel is given.
const SHOWN: usize = 30;

/// The queue of what is to be downloaded later: Prism's own main one.
const QUEUE: &str = "main";

/// Sites whose pages hold a video rather than being a file to save.
const VIDEO_SITES: [&str; 14] = ["youtube.com", "youtu.be", "vimeo.com", "twitch.tv", "twitter.com", "x.com", "tiktok.com", "instagram.com", "vk.com", "vkvideo.ru", "rutube.ru", "reddit.com", "soundcloud.com", "dailymotion.com"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The browser hands over a link and waits to hear whether to take it.
    Asking,
    Running,
    Waiting,
    Paused,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub state: State,
    pub done: u64,
    pub size: Option<u64>,
    /// Bytes a second.
    pub speed: u64,
    pub path: PathBuf,
    /// Waits for the queue: its hour, or a press of the button.
    pub queued: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Video,
    Playlist,
    Links,
}

/// Something that has more than one way to be downloaded, waiting to be told which.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// How many videos or links; 0 for a single video.
    pub count: usize,
    /// The qualities to pick from; empty while the page is still being read.
    pub choices: Vec<String>,
    /// Why it cannot be done.
    pub error: Option<String>,
}

enum Pending {
    Video { page: String, thumbnail: Option<String>, duration: Option<f64>, choices: Vec<Value>, entries: Vec<Value> },
    Links(Vec<String>),
}
/// What is being offered, the newest last.
type Offers = Arc<Mutex<Vec<(Offer, Pending)>>>;

fn newest(offers: &Offers) -> Option<Offer> {
    offers.lock().unwrap().last().map(|o| o.0.clone())
}

#[derive(Debug)]
pub enum Change {
    /// The list, the newest first.
    Rows(Vec<Row>),
    /// A link has arrived and waits for a yes or a no.
    Asked,
    Finished(String),
    Failed(String),
    /// A download has begun without a question.
    Started(String),
    /// The browser asked for something the panel cannot do yet.
    Unsupported,
    /// The newest offer, or none. `true` when it is a new one and should be shown.
    Offer(Option<Offer>, bool),
}

/// What the user chooses about downloading. The engine keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// The browser's downloads come here.
    pub capture: bool,
    /// One of them waits for a yes.
    pub ask: bool,
    pub folder: PathBuf,
    /// Into folders by kind: video, music and so on.
    pub sort: bool,
    /// Downloads at once; 0 is no limit.
    pub at_once: u32,
    /// Connections to one file.
    pub connections: u8,
    /// Bytes a second; 0 is no limit.
    pub limit: u64,
    /// Carry on at start with what was not finished.
    pub resume: bool,
    pub notify: bool,
    /// The hour the queue starts by itself, and the hour it stops.
    pub start: Option<u8>,
    pub stop: Option<u8>,
}

#[derive(Clone, Debug)]
pub enum Pref {
    Start(Option<u8>),
    Stop(Option<u8>),
    Capture(bool),
    Ask(bool),
    Folder(PathBuf),
    Sort(bool),
    AtOnce(u32),
    Connections(u8),
    Limit(u64),
    Resume(bool),
    Notify(bool),
}

pub struct Downloads {
    core: Core,
    rt: tokio::runtime::Runtime,
    offers: Offers,
}

/// Whether the browser started this program to talk to it, and if so with what result.
pub fn host(args: &[String]) -> Option<i32> {
    use prism_native_host::args::Invocation;
    match prism_native_host::args::classify(args) {
        Ok(Invocation::Host { caller }) if caller.is_some() => Some(prism_native_host::host::run(caller)),
        _ => None,
    }
}

/// Starts the engine on threads of its own; `changed` is told what happens.
pub fn start(changed: impl Fn(Change) + Send + 'static) -> Result<Downloads, String> {
    let downloads = open(CoreOptions::default(), changed)?;
    register(downloads.core.data_dir().to_path_buf());
    Ok(downloads)
}

fn open(options: CoreOptions, changed: impl Fn(Change) + Send + 'static) -> Result<Downloads, String> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_name("downloads").build().map_err(|e| e.to_string())?;
    let core = rt.block_on(Core::start(options)).map_err(|e| format!("{e:#}"))?;
    let events = core.subscribe();
    let offers = Offers::default();
    rt.spawn(watch(core.clone(), events, offers.clone(), changed));
    Ok(Downloads { core, rt, offers })
}

/// Tells the browsers that this program is the one their extension talks to.
fn register(data: PathBuf) {
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::fs::write(data.join("app-path"), exe.to_string_lossy().as_bytes());
    let _ = registration::register(&RegisterOptions::new(&exe));
}

async fn watch(core: Core, mut events: tokio::sync::broadcast::Receiver<CoreEvent>, offers: Offers, changed: impl Fn(Change)) {
    use tokio::sync::broadcast::error::RecvError;
    let mut speeds: HashMap<String, u64> = HashMap::new();
    let mut items: HashMap<String, DownloadItem> = core.bootstrap().items.into_iter().map(|i| (i.id.clone(), i)).collect();
    let mut asked: Vec<Row> = Vec::new();
    let mut sent = Instant::now();
    let (done, mut read) = tokio::sync::mpsc::unbounded_channel::<()>();
    changed(Change::Rows(rows(&items, &speeds, &asked)));
    loop {
        // Progress comes several times a second; anything else is worth showing at once.
        let mut urgent = true;
        let event = tokio::select! {
            e = events.recv() => e,
            // A video's page has been read.
            Some(()) = read.recv() => {
                changed(Change::Offer(newest(&offers), false));
                continue;
            }
        };
        match event {
            Ok(CoreEvent::ItemsAdded(v)) => {
                // A link that was taken is no longer asked about.
                asked.retain(|a| core.pending_capture(&a.id).is_some());
                let settings = core.settings().general;
                if !settings.show_capture_dialog && settings.notifications {
                    for i in v.iter().filter(|i| !items.contains_key(&i.id)) {
                        changed(Change::Started(i.file_name.clone()));
                    }
                }
                items.extend(v.into_iter().map(|i| (i.id.clone(), i)));
            }
            Ok(CoreEvent::ItemUpdated(i)) => {
                items.insert(i.id.clone(), i);
            }
            Ok(CoreEvent::ItemsRemoved(ids)) => ids.iter().for_each(|id| {
                items.remove(id);
            }),
            Ok(CoreEvent::Progress(v)) => {
                urgent = false;
                for p in v {
                    speeds.insert(p.id.clone(), p.speed);
                    if let Some(i) = items.get_mut(&p.id) {
                        (i.downloaded, i.status, i.size) = (p.downloaded, p.status, p.size.or(i.size));
                    }
                }
            }
            Ok(CoreEvent::CaptureRequested(c) | CoreEvent::CaptureUpdated(c)) => {
                if core.pending_capture(&c.id).is_none() {
                    continue;
                }
                let row = Row { id: c.id.clone(), name: c.file_name.clone(), state: State::Asking, done: 0, size: c.size, speed: 0, path: c.save_dir.join(&c.file_name), queued: false };
                match asked.iter_mut().find(|a| a.id == c.id) {
                    Some(a) => *a = row,
                    None => {
                        asked.push(row);
                        changed(Change::Rows(rows(&items, &speeds, &asked)));
                        changed(Change::Asked);
                    }
                }
            }
            Ok(CoreEvent::Completed(i)) => {
                if core.settings().general.notifications {
                    changed(Change::Finished(i.file_name.clone()));
                }
                items.insert(i.id.clone(), i);
            }
            Ok(CoreEvent::Failed(i)) => {
                if core.settings().general.notifications {
                    changed(Change::Failed(i.file_name.clone()));
                }
                items.insert(i.id.clone(), i);
            }
            // A torrent clicked in the browser: it has no window to be asked in, so it starts.
            Ok(CoreEvent::OpenTorrent { source }) => {
                if let Err(e) = torrent(&core, &source) {
                    changed(Change::Failed(e));
                }
                continue;
            }
            Ok(CoreEvent::VideoRequested(v)) => {
                let offer = Offer { id: v.id.clone(), kind: Kind::Video, title: v.title.clone().unwrap_or_else(|| v.page_url.clone()), count: 0, choices: vec![], error: None };
                let pending = Pending::Video { page: v.page_url.clone(), thumbnail: None, duration: None, choices: vec![], entries: vec![] };
                offers.lock().unwrap().push((offer, pending));
                changed(Change::Offer(newest(&offers), true));
                tokio::spawn(probe(core.clone(), offers.clone(), v.id, v.page_url, done.clone()));
                continue;
            }
            Ok(CoreEvent::BatchRequested(b)) => {
                let offer = Offer { id: b.id.clone(), kind: Kind::Links, title: b.title.clone(), count: b.entries.len(), choices: vec![], error: None };
                offers.lock().unwrap().push((offer, Pending::Links(b.entries.into_iter().map(|e| e.url).collect())));
                changed(Change::Offer(newest(&offers), true));
                continue;
            }
            Ok(CoreEvent::OpenModel { .. }) => {
                changed(Change::Unsupported);
                continue;
            }
            Err(RecvError::Lagged(_)) => items = core.bootstrap().items.into_iter().map(|i| (i.id.clone(), i)).collect(),
            Err(RecvError::Closed) => return,
            Ok(_) => continue,
        }
        asked.retain(|a| core.pending_capture(&a.id).is_some());
        if urgent || sent.elapsed() > Duration::from_millis(400) {
            sent = Instant::now();
            changed(Change::Rows(rows(&items, &speeds, &asked)));
        }
    }
}

/// Reads a video's page: what it is called and in which qualities it can be had.
async fn probe(core: Core, offers: Offers, id: String, page: String, done: tokio::sync::mpsc::UnboundedSender<()>) {
    // The first video fetches yt-dlp and ffmpeg.
    let found = match core.ensure_tools().await {
        Ok(_) => core.probe_video_for_window(&page).await,
        Err(e) => Err(e),
    };
    if let Some((offer, pending)) = offers.lock().unwrap().iter_mut().find(|o| o.0.id == id) {
        match found {
            Ok(v) => fill(offer, pending, &v),
            Err(e) => offer.error = Some(format!("{e:#}")),
        }
    }
    let _ = done.send(());
}

/// Puts what the engine has read into the offer.
fn fill(offer: &mut Offer, pending: &mut Pending, v: &Value) {
    let Pending::Video { thumbnail, duration, choices, entries, .. } = pending else { return };
    if let Some(t) = v["title"].as_str() {
        offer.title = t.to_string();
    }
    if let Some(list) = v["entries"].as_array() {
        offer.kind = Kind::Playlist;
        *entries = list.iter().enumerate().map(|(i, e)| json!({ "url": e["url"], "title": e["title"], "index": i + 1 })).collect();
        offer.count = entries.len();
        // A list is not read video by video: the best of each is taken, or its sound.
        *choices = vec![json!({ "id": "best", "kind": "video", "label": "MP4" }), json!({ "id": "a-mp3", "kind": "audio", "label": "MP3", "audioFormat": "mp3" })];
    } else {
        *thumbnail = v["thumbnail"].as_str().map(str::to_string);
        *duration = v["duration"].as_f64();
        *choices = pick(v["choices"].as_array().map_or(&[][..], |c| c.as_slice()));
    }
    offer.choices = choices.iter().map(|c| c["label"].as_str().unwrap_or("?").to_string()).collect();
    if offer.choices.is_empty() {
        offer.error = Some("no video on this page".into());
    }
}

/// A few of the many qualities: the best, up to 1080 and 720 lines, and the sound alone.
fn pick(all: &[Value]) -> Vec<Value> {
    let video = |max: u64| all.iter().find(|c| c["kind"] != "audio" && c["height"].as_u64().is_none_or(|h| h <= max));
    let mut out: Vec<Value> = Vec::new();
    for c in [video(u64::MAX), video(1080), video(720), all.iter().find(|c| c["kind"] == "audio")].into_iter().flatten() {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    out
}

/// Whether a link is a page with a video on it.
fn video_page(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    let path = path.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    // A direct file on such a site is just a file.
    if [".mp4", ".mp3", ".jpg", ".png", ".zip"].iter().any(|e| path.ends_with(e)) {
        return false;
    }
    VIDEO_SITES.iter().any(|s| host == *s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.')))
}

/// Adds a magnet link, or the `.torrent` file the engine has fetched.
fn torrent(core: &Core, source: &str) -> Result<(), String> {
    let magnet = source.to_ascii_lowercase().starts_with("magnet:");
    let (source, name) = if magnet {
        // The torrent's own name comes with what it says about itself.
        (TorrentSource::Url(source.to_string()), "magnet".to_string())
    } else {
        let path = std::path::Path::new(source);
        let name = path.file_stem().map_or_else(|| "torrent".into(), |n| n.to_string_lossy().into_owned());
        (TorrentSource::File(std::fs::read(path).map_err(|e| e.to_string())?), name)
    };
    core.add_torrent(source, name, None, None, None, None, StartMode::Now).map(|_| ()).map_err(|e| format!("{e:#}"))
}

fn rows(items: &HashMap<String, DownloadItem>, speeds: &HashMap<String, u64>, asked: &[Row]) -> Vec<Row> {
    let mut list: Vec<&DownloadItem> = items.values().filter(|i| !i.trashed).collect();
    list.sort_by(|a, b| b.added_at.cmp(&a.added_at).then_with(|| a.id.cmp(&b.id)));
    let shown = list.into_iter().take(SHOWN.saturating_sub(asked.len())).map(|i| {
        let state = match i.status {
            Status::Connecting | Status::Downloading | Status::Retrying | Status::Processing => State::Running,
            Status::Queued => State::Waiting,
            Status::Idle | Status::Paused => State::Paused,
            Status::Completed => State::Done,
            Status::Failed => State::Failed,
        };
        let speed = if state == State::Running { speeds.get(&i.id).copied().unwrap_or(0) } else { 0 };
        let queued = i.queue_id.as_deref() == Some(QUEUE) && matches!(state, State::Waiting | State::Paused);
        Row { id: i.id.clone(), name: i.file_name.clone(), state, done: i.downloaded, size: i.size, speed, path: i.save_dir.join(&i.file_name), queued }
    });
    asked.iter().cloned().chain(shown).collect()
}

impl Downloads {
    pub fn prefs(&self) -> Prefs {
        let s = self.core.settings();
        let d = s.downloads;
        Prefs {
            capture: s.capture.enabled,
            ask: s.general.show_capture_dialog,
            folder: d.default_dir,
            sort: d.use_category_folders,
            at_once: d.max_simultaneous,
            connections: d.default_connections,
            limit: if d.speed_limiter_enabled { d.speed_limit } else { 0 },
            resume: d.continue_on_start,
            notify: s.general.notifications,
            start: self.hour(|s| s.start_time.clone()),
            stop: self.hour(|s| s.stop_time.clone()),
        }
    }
    /// An hour of the queue's timetable, if it has one.
    fn hour(&self, which: impl Fn(&prism_core::model::Schedule) -> Option<String>) -> Option<u8> {
        let queue = self.core.queues().into_iter().find(|q| q.id == QUEUE)?;
        queue.schedule.enabled.then(|| which(&queue.schedule))??.split(':').next()?.parse().ok()
    }
    fn timetable(&self, start: Option<u8>, stop: Option<u8>) -> Result<(), String> {
        let Some(mut queue) = self.core.queues().into_iter().find(|q| q.id == QUEUE) else { return Err("the queue is missing".into()) };
        let time = |h: Option<u8>| h.map(|h| format!("{h:02}:00"));
        queue.schedule.enabled = start.is_some() || stop.is_some();
        (queue.schedule.start_time, queue.schedule.stop_time) = (time(start), time(stop));
        self.core.upsert_queue(queue).map(drop).map_err(|e| format!("{e:#}"))
    }
    pub fn set(&self, pref: &Pref) -> Result<(), String> {
        let _rt = self.rt.enter();
        let patch = match pref {
            Pref::Start(h) => return self.timetable(*h, self.hour(|s| s.stop_time.clone())),
            Pref::Stop(h) => return self.timetable(self.hour(|s| s.start_time.clone()), *h),
            Pref::Capture(on) => json!({ "capture": { "enabled": on } }),
            // Without the question nothing else may ask either: a file of the same name is kept.
            Pref::Ask(on) => json!({ "general": { "showCaptureDialog": on }, "downloads": { "autoStart": true, "conflict": if *on { "ask" } else { "rename" } } }),
            Pref::Folder(p) => json!({ "downloads": { "defaultDir": p } }),
            Pref::Sort(on) => json!({ "downloads": { "useCategoryFolders": on } }),
            Pref::AtOnce(n) => json!({ "downloads": { "maxSimultaneous": n } }),
            Pref::Connections(n) => json!({ "downloads": { "defaultConnections": n } }),
            Pref::Limit(0) => json!({ "downloads": { "speedLimiterEnabled": false } }),
            Pref::Limit(n) => json!({ "downloads": { "speedLimiterEnabled": true, "speedLimit": n } }),
            Pref::Resume(on) => json!({ "downloads": { "continueOnStart": on } }),
            Pref::Notify(on) => json!({ "general": { "notifications": on } }),
        };
        self.core.update_settings(&patch).map(drop).map_err(|e| format!("{e:#}"))
    }
    /// Takes what was pasted: a link, several of them, a pattern like `file[01-20].zip`,
    /// or a page with a video. `later` puts it in the queue.
    pub fn add(&self, text: &str, later: bool) -> Result<(), String> {
        let _rt = self.rt.enter();
        let links: Vec<&str> = text.split_whitespace().collect();
        let Some(&url) = links.first() else { return Ok(()) };
        if url.to_ascii_lowercase().starts_with("magnet:") {
            return torrent(&self.core, url);
        }
        if links.len() > 1 {
            let entries = links.iter().map(|u| prism_core::events::BatchEntry { url: u.to_string(), ..Default::default() }).collect();
            self.core.open_batch("Links".into(), None, entries);
            return Ok(());
        }
        if url.contains('[') && url.contains(']') && self.core.batch_from_pattern(url).is_ok() {
            return Ok(());
        }
        if video_page(url) {
            self.core.open_video(url.to_string(), None, vec![], None);
            return Ok(());
        }
        let item = NewItem { url: url.to_string(), ..Default::default() };
        let mode = if later { StartMode::Queue(QUEUE.into()) } else { StartMode::Now };
        self.core.add_items(vec![item], mode).map(|_| ()).map_err(|e| format!("{e:#}"))
    }
    /// Downloads an offer: in the quality of that number, now or from the queue.
    pub fn take(&self, id: &str, choice: usize, later: bool) -> (Option<Offer>, Result<(), String>) {
        let _rt = self.rt.enter();
        let taken = {
            let mut offers = self.offers.lock().unwrap();
            offers.iter().position(|o| o.0.id == id).map(|i| offers.remove(i))
        };
        let mode = || if later { StartMode::Queue(QUEUE.into()) } else { StartMode::Now };
        let done = match taken {
            Some((offer, Pending::Video { page, thumbnail, duration, mut choices, entries })) if choice < choices.len() => {
                let list = offer.kind == Kind::Playlist;
                let want = json!({ "captureId": offer.id, "pageUrl": page, "choice": choices.swap_remove(choice), "title": offer.title, "thumbnail": thumbnail, "duration": duration, "entries": entries, "oneAtATime": list });
                serde_json::from_value::<VideoDecision>(want).map_err(|e| e.to_string()).and_then(|mut d| {
                    d.mode = mode();
                    self.core.confirm_video(d).map(drop).map_err(|e| format!("{e:#}"))
                })
            }
            Some((offer, Pending::Links(urls))) => {
                let d = BatchDecision { id: offer.id, urls, save_dir: None, mode: mode(), names: Default::default() };
                self.core.confirm_batch(d).map(drop).map_err(|e| format!("{e:#}"))
            }
            _ => Ok(()),
        };
        (newest(&self.offers), done)
    }
    /// The no to an offer.
    pub fn refuse(&self, id: &str) -> Option<Offer> {
        self.offers.lock().unwrap().retain(|o| o.0.id != id);
        self.core.cancel_video(id);
        self.core.cancel_batch(id);
        newest(&self.offers)
    }
    /// Starts what waits in the queue without waiting for its hour.
    pub fn start_queue(&self) {
        self.core.start_queue(QUEUE);
    }
    pub fn pause(&self, id: &str) {
        let _rt = self.rt.enter();
        self.core.pause_items(&[id.to_string()]);
    }
    pub fn resume(&self, id: &str) {
        let _rt = self.rt.enter();
        self.core.start_items(&[id.to_string()]);
    }
    /// Takes it off the list; what has been downloaded stays on the disk.
    pub fn remove(&self, id: &str) {
        let (core, ids) = (self.core.clone(), vec![id.to_string()]);
        self.rt.spawn(async move {
            let _ = core.delete_items(&ids, false, false).await;
        });
    }
    /// The yes or the no to a link the browser handed over.
    pub fn answer(&self, id: &str, take: bool) {
        let _rt = self.rt.enter();
        if take {
            let _ = self.core.confirm_capture_default(id);
        } else {
            self.core.cancel_capture(id);
        }
    }
    /// Saves where each download got to, before the program ends.
    pub fn stop(&self) {
        self.rt.block_on(async {
            let _ = tokio::time::timeout(Duration::from_secs(5), self.core.shutdown()).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_testserver::{ServerConfig, TestServer};
    use std::sync::mpsc;

    #[test]
    fn a_link_is_downloaded_whole_and_shown_as_done() {
        let server_thread = tokio::runtime::Runtime::new().unwrap();
        let server = server_thread.block_on(TestServer::start(ServerConfig::default())).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let options = CoreOptions { data_dir: folder.path().join("data"), ipc: false, clipboard: false };
        let d = open(options, move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        d.core.update_settings(&serde_json::json!({ "downloads": { "defaultDir": folder.path(), "useCategoryFolders": false } })).unwrap();
        d.add(&server.url("/file/data.bin?size=8M"), false).unwrap();
        let row = loop {
            match rx.recv_timeout(Duration::from_secs(30)).expect("the download did not finish") {
                Change::Rows(v) if v.first().is_some_and(|r| r.state == State::Done) => break v[0].clone(),
                Change::Failed(name) => panic!("{name} failed"),
                _ => {}
            }
        };
        assert_eq!((row.name.as_str(), row.done, row.size), ("data.bin", 8 << 20, Some(8 << 20)));
        assert_eq!(std::fs::metadata(&row.path).unwrap().len(), 8 << 20);
        d.remove(&row.id);
        d.stop();
    }

    #[test]
    fn video_pages_are_told_from_files() {
        for u in ["https://www.youtube.com/watch?v=x", "https://youtu.be/x", "https://m.vk.com/video1_2"] {
            assert!(video_page(u), "{u}");
        }
        for u in ["https://example.com/watch", "https://notyoutube.com/x", "https://x.com/a/b.mp4", "magnet:?xt=1"] {
            assert!(!video_page(u), "{u}");
        }
    }

    #[test]
    fn a_few_qualities_are_offered() {
        let c = |label: &str, height: u64| json!({ "kind": "video", "label": label, "height": height });
        let all = [c("4K", 2160), c("1440", 1440), c("1080", 1080), c("720", 720), c("480", 480), json!({ "kind": "audio", "label": "MP3" })];
        let got: Vec<_> = pick(&all).iter().map(|c| c["label"].as_str().unwrap().to_string()).collect();
        assert_eq!(got, ["4K", "1080", "720", "MP3"]);
        assert_eq!(pick(&all[3..4]).len(), 1);
    }

    #[test]
    fn what_is_chosen_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let options = CoreOptions { data_dir: folder.path().join("data"), ipc: false, clipboard: false };
        let d = open(options, |_| {}).unwrap();
        let want = Prefs { capture: false, ask: false, folder: folder.path().join("got"), sort: false, at_once: 3, connections: 16, limit: 5 << 20, resume: true, notify: false, start: Some(2), stop: Some(7) };
        for p in [
            Pref::Capture(want.capture),
            Pref::Ask(want.ask),
            Pref::Folder(want.folder.clone()),
            Pref::Sort(want.sort),
            Pref::AtOnce(want.at_once),
            Pref::Connections(want.connections),
            Pref::Limit(want.limit),
            Pref::Resume(want.resume),
            Pref::Notify(want.notify),
            Pref::Start(want.start),
            Pref::Stop(want.stop),
        ] {
            d.set(&p).unwrap();
        }
        assert_eq!(d.prefs(), want);
        d.set(&Pref::Limit(0)).unwrap();
        d.set(&Pref::Ask(true)).unwrap();
        assert_eq!(d.prefs(), Prefs { limit: 0, ask: true, ..want });
        d.stop();
    }
}
