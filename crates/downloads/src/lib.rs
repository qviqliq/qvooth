//! Prism's download engine inside Qvoosth. The engine is Prism's own, unchanged; here is only
//! what Qvoosth's panel needs of it: a short list to show and a few things to do with it.
use prism_core::events::CoreEvent;
use prism_core::manager::{Core, CoreOptions, NewItem, StartMode};
use prism_core::model::{DownloadItem, Status};
use prism_torrent::TorrentSource;
use prism_native_host::registration::{self, RegisterOptions};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How many downloads the panel is given.
const SHOWN: usize = 30;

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
    Unsupported(Asked),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Video,
    /// All the links of a page at once.
    Links,
    Model,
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
}

#[derive(Clone, Debug)]
pub enum Pref {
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
    rt.spawn(watch(core.clone(), events, changed));
    Ok(Downloads { core, rt })
}

/// Tells the browsers that this program is the one their extension talks to.
fn register(data: PathBuf) {
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::fs::write(data.join("app-path"), exe.to_string_lossy().as_bytes());
    let _ = registration::register(&RegisterOptions::new(&exe));
}

async fn watch(core: Core, mut events: tokio::sync::broadcast::Receiver<CoreEvent>, changed: impl Fn(Change)) {
    use tokio::sync::broadcast::error::RecvError;
    let mut speeds: HashMap<String, u64> = HashMap::new();
    let mut items: HashMap<String, DownloadItem> = core.bootstrap().items.into_iter().map(|i| (i.id.clone(), i)).collect();
    let mut asked: Vec<Row> = Vec::new();
    let mut sent = Instant::now();
    changed(Change::Rows(rows(&items, &speeds, &asked)));
    loop {
        // Progress comes several times a second; anything else is worth showing at once.
        let mut urgent = true;
        match events.recv().await {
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
                let row = Row { id: c.id.clone(), name: c.file_name.clone(), state: State::Asking, done: 0, size: c.size, speed: 0, path: c.save_dir.join(&c.file_name) };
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
            Ok(CoreEvent::VideoRequested(_)) => {
                changed(Change::Unsupported(Asked::Video));
                continue;
            }
            Ok(CoreEvent::BatchRequested(_)) => {
                changed(Change::Unsupported(Asked::Links));
                continue;
            }
            Ok(CoreEvent::OpenModel { .. }) => {
                changed(Change::Unsupported(Asked::Model));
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
        Row { id: i.id.clone(), name: i.file_name.clone(), state, done: i.downloaded, size: i.size, speed, path: i.save_dir.join(&i.file_name) }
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
        }
    }
    pub fn set(&self, pref: &Pref) -> Result<(), String> {
        let _rt = self.rt.enter();
        let patch = match pref {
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
    pub fn add(&self, url: &str) -> Result<(), String> {
        let _rt = self.rt.enter();
        if url.trim().to_ascii_lowercase().starts_with("magnet:") {
            return torrent(&self.core, url.trim());
        }
        let item = NewItem { url: url.trim().to_string(), ..Default::default() };
        self.core.add_items(vec![item], StartMode::Now).map(|_| ()).map_err(|e| format!("{e:#}"))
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
        d.add(&server.url("/file/data.bin?size=8M")).unwrap();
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
    fn what_is_chosen_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let options = CoreOptions { data_dir: folder.path().join("data"), ipc: false, clipboard: false };
        let d = open(options, |_| {}).unwrap();
        let want = Prefs { capture: false, ask: false, folder: folder.path().join("got"), sort: false, at_once: 3, connections: 16, limit: 5 << 20, resume: true, notify: false };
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
