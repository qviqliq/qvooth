//! Which programs are using the microphone or the camera right now.
use crate::Post;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct InUse {
    /// Program paths or app ids.
    pub microphone: Vec<String>,
    pub camera: Vec<String>,
}
const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

fn children(path: &str) -> Vec<String> {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, KEY_READ, &mut k).is_err() {
            return vec![];
        }
        let mut out = vec![];
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        let _ = RegCloseKey(k);
        out
    }
}
/// The file names of the programs that are running, in small letters.
fn running() -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut p).is_ok();
        while more {
            out.push(crate::util::text(&p.szExeFile).to_lowercase());
            more = Process32NextW(s, &mut p).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

/// Windows leaves a program that crashed, or was cut off by a shutdown, as still using the device.
fn still_there(path: &str, running: &[String]) -> bool {
    let name = path.rsplit('\\').next().unwrap_or(path).to_lowercase();
    running.contains(&name)
}

fn using(what: &str) -> Vec<String> {
    let base = format!("{STORE}\\{what}");
    let active = |p: &str| {
        let q = |n: &str| crate::util::reg_bytes(HKEY_CURRENT_USER, p, n).filter(|b| b.len() == 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        q("LastUsedTimeStart").is_some_and(|v| v > 0) && q("LastUsedTimeStop") == Some(0)
    };
    let mut out: Vec<String> = children(&base).into_iter().filter(|c| c != "NonPackaged" && active(&format!("{base}\\{c}"))).collect();
    let desktop = format!("{base}\\NonPackaged");
    let found: Vec<String> = children(&desktop).into_iter().filter(|c| active(&format!("{desktop}\\{c}"))).map(|c| c.replace('#', "\\")).collect();
    if !found.is_empty() {
        let running = running();
        out.extend(found.into_iter().filter(|p| still_there(p, &running)));
    }
    // Windows' own parts are not worth an alert.
    out.retain(|p| !p.to_lowercase().contains("\\windows\\system32\\"));
    out
}

/// Reports now and on every change; sleeps in between.
pub fn watch(post: Post<InUse>) {
    crate::util::thread("privacy", move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(STORE), None, KEY_NOTIFY | KEY_READ, &mut k).is_err() {
            return;
        }
        let Ok(e) = CreateEventW(None, false, false, None) else { return };
        let mut last = InUse::default();
        let mut asked = false;
        loop {
            if !asked && RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_err() {
                return;
            }
            asked = true;
            let now = InUse { microphone: using("microphone"), camera: using("webcam") };
            if now != last {
                last = now.clone();
                post(now);
            }
            // A program that dies says nothing, so while one is listed look again now and then.
            let wait = if last == InUse::default() { INFINITE } else { 5000 };
            match WaitForSingleObject(e, wait) {
                WAIT_OBJECT_0 => asked = false,
                WAIT_TIMEOUT => {}
                _ => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_program_that_is_gone_uses_nothing() {
        let running = vec!["discord.exe".to_string()];
        assert!(super::still_there(r"C:\Apps\Discord.exe", &running));
        assert!(!super::still_there(r"U:\games\dota2.exe", &running));
    }
}
