//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use qvooth_core::i18n::tr;
use qvooth_core::store::write_atomic;
use qvooth_core::APP;
use qvooth_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::{E_FAIL, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Qvooth";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    (!off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()) || schtasks(&["/query", "/tn", APP])
}
pub fn set_autostart(on: bool) -> Done {
    start_with_windows(on, &exe())
}

/// A task at sign-in runs before the programs of the `Run` key, so their tray icons find us there.
/// The key is what is left where a task cannot be made.
fn start_with_windows(on: bool, file: &Path) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
    if !on {
        if schtasks(&["/query", "/tn", APP]) && !schtasks(&["/delete", "/tn", APP, "/f"]) {
            return Err(wrong(tr("That did not work")));
        }
        return Ok(());
    }
    if register(file) {
        return Ok(());
    }
    util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", file.display()))
}

fn schtasks(args: &[&str]) -> bool {
    let tool = folder("SystemRoot", r"System32\schtasks.exe");
    Command::new(tool).args(args).creation_flags(CREATE_NO_WINDOW.0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn register(file: &Path) -> bool {
    let var = |v| std::env::var(v).unwrap_or_default();
    let xml = task_xml(&format!("{}\\{}", var("USERDOMAIN"), var("USERNAME")), &file.to_string_lossy());
    let at = std::env::temp_dir().join(format!("qvooth-task-{}.xml", std::process::id()));
    // The tool reads UTF-16.
    let bytes: Vec<u8> = std::iter::once(0xFEFF).chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let done = std::fs::write(&at, bytes).is_ok() && schtasks(&["/create", "/tn", APP, "/xml", &at.to_string_lossy(), "/f"]);
    let _ = std::fs::remove_file(at);
    done
}

/// The defaults of a task would stop it on battery or after three days, and run it below normal.
fn task_xml(user: &str, file: &str) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (user, file) = (safe(user), safe(file));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{file}</Command></Exec></Actions>
</Task>"#
    )
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Qvooth")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Qvooth.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Qvooth is still running")))
}

/// Whether this file was given out as the installer.
pub fn is_setup() -> bool {
    let file = exe();
    file.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")) && file.parent() != Some(home().as_path())
}

/// The names the program had before, newest first: the name, its hidden window, the message that
/// window answers to, and its file. What was kept under one is taken over when this one is installed.
const BEFORE: [[&str; 4]; 2] = [["Qvoosth", "QvoosthShellHost", "QvoosthShellCall", "qvoosth"], ["Smooth", "SmoothShellHost", "SmoothShellCall", "smooth"]];

fn adopt() -> Done {
    if std::env::var_os("QVOOTH_HOME").is_some() {
        return Ok(());
    }
    BEFORE.iter().try_for_each(adopt_from)
}

fn adopt_from(&[name, host, message, stem]: &[&str; 4]) -> Done {
    let data = folder("LOCALAPPDATA", name);
    let program = folder("LOCALAPPDATA", r"Programs").join(name);
    if !data.exists() && !program.exists() {
        return Ok(());
    }
    quit_before(&data, host, message);
    let new = util::data_dir();
    if data.is_dir() && !new.join("config.toml").exists() {
        let _ = std::fs::remove_dir(&new);
        if std::fs::rename(&data, &new).is_err() {
            copy_all(&data, &new).map_err(wrong)?;
        }
        repoint(&new, &data);
    }
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, name).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    let task = schtasks(&["/query", "/tn", name]);
    let started = (!off && util::reg_text(HKEY_CURRENT_USER, RUN, name).is_some()) || task;
    if task {
        schtasks(&["/delete", "/tn", name, "/f"]);
    }
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, name);
    util::reg_delete(HKEY_CURRENT_USER, RUN, name);
    util::reg_delete_tree(HKEY_CURRENT_USER, &format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}"));
    let _ = std::fs::remove_file(folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs").join(format!("{name}.lnk")));
    // A browser may still run a copy to talk to; then the file stays until the next install.
    if !remove_program(&program, stem) {
        // Noted, for a later start to try again.
        let _ = std::fs::write(new.join(LEFT).with_extension(stem), "");
    }
    if started {
        start_with_windows(true, &home().join("qvooth.exe"))?;
    }
    Ok(())
}

/// Marks, in the data folder, an old program that could not be deleted yet.
const LEFT: &str = "left-over";

/// Delete the files of an old copy. Whether nothing of them is left.
fn remove_program(folder: &Path, stem: &str) -> bool {
    let names = ["exe", "old.exe", "new.exe"].map(|end| folder.join(format!("{stem}.{end}")));
    for f in &names {
        let _ = std::fs::remove_file(f);
    }
    let _ = std::fs::remove_dir(folder);
    !names.iter().any(|f| f.exists())
}

/// At each start: what was still in use when a newer name was installed goes now. Nothing is stopped.
/// `Qvoosth` was only ever this program; `Smooth` is also the one it grew from, so it is touched only
/// where installing noted that a copy was left behind.
pub fn sweep() {
    if exe() != home().join("qvooth.exe") {
        return;
    }
    for [name, _, _, stem] in BEFORE {
        let note = util::data_dir().join(LEFT).with_extension(stem);
        if (name == "Qvoosth" || note.exists()) && remove_program(&folder("LOCALAPPDATA", r"Programs").join(name), stem) {
            let _ = std::fs::remove_file(note);
        }
    }
}

/// Ask a copy under an old name to leave, and wait until it has.
fn quit_before(data: &Path, host: &str, message: &str) {
    unsafe {
        let title = HSTRING::from(data.as_os_str());
        let Ok(h) = FindWindowW(&HSTRING::from(host), &title) else { return };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = PostMessageW(Some(h), RegisterWindowMessageW(&HSTRING::from(message)), WPARAM(Call::Quit as usize), LPARAM(0));
        crate::guard::ended(pid, Duration::from_secs(10));
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        if f.file_type()?.is_dir() {
            copy_all(&f.path(), &to.join(f.file_name()))?;
        } else {
            std::fs::copy(f.path(), to.join(f.file_name()))?;
        }
    }
    Ok(())
}

/// What was noted down with a path into the old folder now leads into the new one.
fn repoint(new: &Path, old: &Path) {
    for f in std::fs::read_dir(new).into_iter().flatten().flatten().map(|f| f.path()) {
        if !f.extension().is_some_and(|e| e == "json" || e == "toml") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let moved = moved(&text, &old.to_string_lossy(), &new.to_string_lossy());
        if moved != text {
            let _ = write_atomic(&f, moved.as_bytes());
        }
    }
}

/// Paths are written plainly, with the backslashes doubled, or with forward ones.
fn moved(text: &str, old: &str, new: &str) -> String {
    [("\\", "\\"), ("\\\\", "\\\\"), ("/", "/")].iter().fold(text.to_string(), |t, (slash, end)| {
        let written = |p: &str| p.replace('\\', slash) + end;
        t.replace(&written(old), &written(new))
    })
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("qvooth.exe"));
    adopt()?;
    if from != to {
        // A browser may keep a copy running to talk to: it is moved out of the way.
        if let Err(e) = stop(&to) {
            std::fs::rename(&to, crate::update::aside(&to)).map_err(|_| e)?;
        }
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if autostart() {
            start_with_windows(true, &to)?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("qvooth.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Qvooth from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("qvooth.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    qvooth_platform::cursors::restore(&util::data_dir().join("cursors"));
    let _ = claude_undo();
    set_autostart(false)?;
    let _ = std::fs::remove_file(shortcut());
    if exe() == to {
        crate::update::clean();
    }
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("QVOOTH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    }
    ask(tr("Qvooth has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("QVOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Qvooth"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|c| c.contains(FLAG)))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = p.with_extension("json.before-smooth");
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
fn claude_undo() -> Result<(), String> {
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = qvooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = qvooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == qvooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_task_names_who_and_what() {
        assert_eq!(super::moved(r"a C:\L\Smooth\x C:\\L\\Smooth\\y C:/L/Smooth/z C:\L\Smoother", r"C:\L\Smooth", r"C:\L\Qvooth"), r"a C:\L\Qvooth\x C:\\L\\Qvooth\\y C:/L/Qvooth/z C:\L\Smoother");
        let x = super::task_xml("PC\\me", r"C:\A & B\qvooth.exe");
        assert!(x.contains(r"<Command>C:\A &amp; B\qvooth.exe</Command>"));
        assert_eq!(x.matches(r"<UserId>PC\me</UserId>").count(), 2);
    }
}
