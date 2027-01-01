//! Mouse cursors: ready-made sets fetched from their authors when first chosen, checked against the
//! sum noted here, and put in place for this user only. What was there before can be brought back.
use crate::image::Pixels;
use crate::util;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows::core::HSTRING;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Set {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub size: u64,
    sum: &'static str,
}

/// All by ful1e5 (github.com/ful1e5), GPL-3.0.
pub const SETS: [Set; 10] = [
    Set { id: "googledot-black", name: "Google Dot, black", url: "https://github.com/ful1e5/Google_Cursor/releases/download/v2.0.0/GoogleDot-Black-Windows.zip", size: 897098, sum: "10876e7c232e19e0805aba1aa2ca4393d047e8091cf3fe0266db567078bf2a71" },
    Set { id: "googledot-blue", name: "Google Dot, blue", url: "https://github.com/ful1e5/Google_Cursor/releases/download/v2.0.0/GoogleDot-Blue-Windows.zip", size: 906807, sum: "0fbecb1659e2c01ff6f5028aff29b0696e2b01b39a81f084f7e713b92443baf3" },
    Set { id: "bibata-ice", name: "Bibata, white", url: "https://github.com/ful1e5/Bibata_Cursor/releases/download/v2.0.7/Bibata-Modern-Ice-Windows.zip", size: 10277542, sum: "0045e40324da5b540b3bee260f53d0792df62be9cdef91655a024ae9f151bd04" },
    Set { id: "bibata-classic", name: "Bibata, black", url: "https://github.com/ful1e5/Bibata_Cursor/releases/download/v2.0.7/Bibata-Modern-Classic-Windows.zip", size: 11131753, sum: "b98eca4077d6e7796ff7e710e4d220ca13439f1118160d1e7b3db9e91fdec2be" },
    Set { id: "bibata-amber", name: "Bibata, amber", url: "https://github.com/ful1e5/Bibata_Cursor/releases/download/v2.0.7/Bibata-Modern-Amber-Windows.zip", size: 11979435, sum: "5151e0f8648d00fb734fea501def12b5cc1fbc65ba12a6e28db2e1295ebf8961" },
    Set { id: "bibata-pink", name: "Bibata, pink", url: "https://github.com/ful1e5/Bibata_Extra_Cursor/releases/download/v1.0.1/Bibata-Modern-Pink-Windows.zip", size: 238755, sum: "155670c39fdb72682bb85ef51b6b4963ef797d9eac0ef494b82d63df5219ee2b" },
    Set { id: "breezex-light", name: "BreezeX, light", url: "https://github.com/ful1e5/BreezeX_Cursor/releases/download/v2.0.1/BreezeX-Light-Windows.zip", size: 10957095, sum: "743ef8050af98730fa370a40ff2040c3c4524e250b8e1642e4d09d7c9fc784ba" },
    Set { id: "fuchsia", name: "Fuchsia", url: "https://github.com/ful1e5/fuchsia-cursor/releases/download/v2.0.1/Fuchsia-Pop-Windows.zip", size: 9376935, sum: "7b1064c600f1fa7a843ef1348f8f0b9eb60ce4bd4926d9a604812a54a7b3a052" },
    Set { id: "banana", name: "Banana", url: "https://github.com/ful1e5/banana-cursor/releases/download/v2.0.0/Banana-Windows.zip", size: 11536355, sum: "854c66d43ae6783ebad9c240f1dee187791d05a5920248acdd642c864159f2f9" },
    Set { id: "macos", name: "macOS style", url: "https://github.com/ful1e5/apple_cursor/releases/download/v2.0.1/macOS-Windows.zip", size: 2813335, sum: "64a2c74780908954a2ec497f67919709280ebb8ebdf3e3b9336bac071589c9de" },
];

pub fn set(id: &str) -> Option<&'static Set> {
    SETS.iter().find(|s| s.id == id)
}

/// The names Windows has for its cursors, in the order a scheme lists them, and what files are called.
const ROLES: [(&str, &[&str]); 17] = [
    ("Arrow", &["pointer", "default", "normal select", "normal", "arrow"]),
    ("Help", &["help", "help select"]),
    ("AppStarting", &["work", "working", "working in background", "appstarting"]),
    ("Wait", &["busy", "wait"]),
    ("Crosshair", &["cross", "crosshair", "precision select", "precision"]),
    ("IBeam", &["text", "ibeam", "text select", "beam"]),
    ("NWPen", &["handwriting", "pen", "nwpen"]),
    ("No", &["unavailable", "unavailiable", "no"]),
    ("SizeNS", &["vert", "vertical", "vertical resize", "sizens"]),
    ("SizeWE", &["horz", "horizontal", "horizontal resize", "sizewe"]),
    ("SizeNWSE", &["dgn1", "dng1", "diagonal_1", "diagonal1", "diagonal resize 1", "sizenwse"]),
    ("SizeNESW", &["dgn2", "dng2", "diagonal_2", "diagonal2", "diagonal resize 2", "sizenesw"]),
    ("SizeAll", &["move", "sizeall"]),
    ("UpArrow", &["alternate", "alternate select", "uparrow", "up"]),
    ("Hand", &["link", "link select", "hand"]),
    ("Pin", &["pin", "location select"]),
    ("Person", &["person", "person select"]),
];
/// The set the user brought, from a folder or an archive, and what Windows is told it is called.
pub const CUSTOM: &str = "custom";
const CUSTOM_NAME: &str = "Qvooth: own set";
const KEY: &str = r"Control Panel\Cursors";

fn is_cursor(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cur") || e.eq_ignore_ascii_case("ani"))
}

/// What of a set lies in `folder`: Windows' name and the file.
fn files(folder: &Path) -> Vec<(&'static str, PathBuf)> {
    let here: Vec<(String, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .map(|f| f.path())
        .filter(|p| is_cursor(p))
        .map(|p| (p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase(), p))
        .collect();
    let named = |n: &str| here.iter().find(|f| f.0 == n).map(|f| f.1.clone());
    ROLES.iter().filter_map(|(role, names)| named(&role.to_lowercase()).or_else(|| names.iter().find_map(|n| named(n))).map(|p| (*role, p))).collect()
}

/// What an `install.inf` says is where. The file is only read: nothing in it is run.
fn listed(folder: &Path) -> Vec<(&'static str, PathBuf)> {
    let inf = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("inf")) && p.metadata().is_ok_and(|m| m.len() < 1 << 18));
    let Some(bytes) = inf.and_then(|p| std::fs::read(p).ok()) else { return vec![] };
    let text = match bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some(wide) => String::from_utf16_lossy(&wide.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(&bytes).into_owned(),
    };
    let mut strings = std::collections::HashMap::new();
    let (mut in_strings, mut scheme) = (false, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_strings = line.eq_ignore_ascii_case("[strings]");
        } else if let (true, Some((k, v))) = (in_strings, line.split_once('=')) {
            strings.insert(k.trim().to_lowercase(), v.trim().trim_matches('"').to_string());
        } else if scheme.is_none() && !line.starts_with(';') && line.to_lowercase().contains(r"control panel\cursors\schemes") {
            // The list of files is the quoted part with the most commas.
            scheme = line.split('"').filter(|s| s.contains('\\')).max_by_key(|s| s.matches(',').count()).map(str::to_string);
        }
    }
    let Some(scheme) = scheme else { return vec![] };
    scheme
        .split(',')
        .zip(ROLES)
        .filter_map(|(entry, (role, _))| {
            // Only the file's own name counts, so nothing outside the folder can be meant.
            let name = entry.rsplit('\\').next()?.trim();
            let name = name.strip_prefix('%').and_then(|n| n.strip_suffix('%')).map_or(Some(name.to_string()), |k| strings.get(&k.to_lowercase()).cloned())?;
            let file = folder.join(Path::new(&name).file_name()?);
            (is_cursor(&file) && file.is_file()).then_some((role, file))
        })
        .collect()
}

/// By the list that came with them, and by their names where that says nothing.
fn found(folder: &Path) -> Vec<(&'static str, PathBuf)> {
    let (listed, named) = (listed(folder), files(folder));
    ROLES.iter().filter_map(|(role, _)| listed.iter().chain(&named).find(|f| f.0 == *role).cloned()).collect()
}

/// `folder` and what is in it, a few levels down.
fn folders(folder: &Path, deep: u32, out: &mut Vec<PathBuf>) {
    out.push(folder.into());
    if deep == 0 {
        return;
    }
    for f in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        // A link is not followed.
        if out.len() < 500 && f.file_type().is_ok_and(|t| t.is_dir()) {
            folders(&f.path(), deep - 1, out);
        }
    }
}

/// Windows brings its own tar, and it reads zip, 7z and most rar archives.
fn extract(archive: &Path, to: &Path) -> std::io::Result<bool> {
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\tar.exe");
    Ok(Command::new(tar).arg("-xf").arg(archive).arg("-C").arg(to).creation_flags(CREATE_NO_WINDOW.0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?.success())
}

/// Take a copy of the cursors in a folder or an archive the user chose, as the set of their own.
pub fn import(root: &Path, from: &Path) -> Result<(), String> {
    let say = |e: std::io::Error| e.to_string();
    let temp = root.join("custom.new");
    let _ = std::fs::remove_dir_all(&temp);
    let (open, ready) = (temp.join("open"), temp.join("set"));
    std::fs::create_dir_all(&open).map_err(say)?;
    std::fs::create_dir_all(&ready).map_err(say)?;
    let done = (|| {
        let source = if from.is_dir() {
            from
        } else {
            extract(from, &open).map_err(say)?;
            &open
        };
        let mut all = vec![];
        folders(source, 3, &mut all);
        // The folder with the most of them; of equal ones the usual size, and then the first.
        let usual = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("regular"));
        let mut best: Vec<(&'static str, PathBuf)> = vec![];
        let mut rank = (0, false);
        for f in &all {
            let set = found(f);
            if (set.len(), usual(f)) > rank {
                rank = (set.len(), usual(f));
                best = set;
            }
        }
        if !best.iter().any(|f| f.0 == "Arrow") {
            return Err("No cursors were found there".to_string());
        }
        for (role, file) in best {
            if file.metadata().map_err(say)?.len() <= 8 << 20 {
                let end = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
                std::fs::copy(&file, ready.join(format!("{role}.{end}"))).map_err(say)?;
            }
        }
        std::fs::write(ready.join("name.txt"), from.file_stem().unwrap_or_default().to_string_lossy().as_bytes()).map_err(say)?;
        let place = root.join(CUSTOM);
        let _ = std::fs::remove_dir_all(&place);
        std::fs::rename(&ready, place).map_err(say)
    })();
    let _ = std::fs::remove_dir_all(&temp);
    done
}

/// What the folder or archive of the user's set was called.
pub fn custom_name(root: &Path) -> String {
    std::fs::read_to_string(root.join(CUSTOM).join("name.txt")).unwrap_or_default()
}

pub fn have(root: &Path, id: &str) -> bool {
    !files(&root.join(id)).is_empty()
}

/// Check what arrived and unpack the usual size of it into `root/id`.
pub fn unpack(root: &Path, set: &Set, zip: &[u8]) -> Result<(), String> {
    if zip.len() as u64 != set.size || util::sha256(zip) != set.sum {
        return Err("What arrived is not what was published".into());
    }
    let say = |e: std::io::Error| e.to_string();
    let temp = root.join(format!("{}.new", set.id));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).map_err(say)?;
    let done = (|| {
        let archive = temp.join("set.zip");
        std::fs::write(&archive, zip).map_err(say)?;
        let ok = extract(&archive, &temp).map_err(say)?;
        let folders: Vec<PathBuf> = std::fs::read_dir(&temp).map_err(say)?.flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect();
        let usual = folders.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains("-Regular-"))).or(folders.first().filter(|_| folders.len() == 1));
        let usual = usual.filter(|p| ok && !files(p).is_empty()).ok_or("The archive could not be unpacked")?;
        let place = root.join(set.id);
        let _ = std::fs::remove_dir_all(&place);
        std::fs::rename(usual, place).map_err(say)
    })();
    let _ = std::fs::remove_dir_all(&temp);
    done
}

/// Where the user's own cursors are noted: names and values, one a line; a name alone had no value.
const MINE: &str = "mine.txt";

/// The name of the scheme Windows uses now.
fn current() -> String {
    util::reg_text(HKEY_CURRENT_USER, KEY, "").unwrap_or_default()
}
fn is_ours(name: &str) -> bool {
    name == CUSTOM_NAME || SETS.iter().any(|s| s.name == name)
}

/// Note the user's own cursors, unless one of the sets is in use and they are noted already.
fn keep(root: &Path) -> std::io::Result<()> {
    let at = root.join(MINE);
    if at.exists() && is_ours(&current()) {
        return Ok(());
    }
    let names = ROLES.iter().map(|r| r.0).chain([""]);
    let lines: String = names.map(|n| util::reg_text(HKEY_CURRENT_USER, KEY, n).map_or(format!("{n}\n"), |v| format!("{n}\t{v}\n"))).collect();
    std::fs::create_dir_all(root)?;
    std::fs::write(at, lines)
}

/// What the user's own cursors are called; empty if Windows has no name for them.
pub fn own_name(root: &Path) -> String {
    let now = current();
    if !is_ours(&now) {
        return now;
    }
    let noted = std::fs::read_to_string(root.join(MINE)).unwrap_or_default();
    noted.lines().find_map(|l| l.strip_prefix('\t')).unwrap_or_default().to_string()
}

/// What the settings show of a set: a strip of five cursors, and the turning one frame by frame.
pub struct Preview {
    pub strip: Pixels,
    /// Empty if the waiting cursor stands still; then it is in the strip.
    pub frames: Vec<Pixels>,
    /// How long each frame stays.
    pub ms: u32,
}

/// The side of one cursor in a preview, and how many stand side by side.
pub const CELL: u32 = 48;
/// Where in the strip the waiting cursor is.
pub const WAITS: u32 = 3;
const SHOWN: [&str; 5] = ["Arrow", "Hand", "IBeam", "Wait", "SizeAll"];
/// More would only make the program bigger.
const FRAMES: u32 = 18;

/// The picture of a set of ours, drawn beforehand so that it is there before the set is.
pub fn preview(id: &str) -> Option<Preview> {
    let all: &[u8] = match id {
        "googledot-black" => include_bytes!("../previews/googledot-black.bin"),
        "googledot-blue" => include_bytes!("../previews/googledot-blue.bin"),
        "bibata-ice" => include_bytes!("../previews/bibata-ice.bin"),
        "bibata-classic" => include_bytes!("../previews/bibata-classic.bin"),
        "bibata-amber" => include_bytes!("../previews/bibata-amber.bin"),
        "bibata-pink" => include_bytes!("../previews/bibata-pink.bin"),
        "breezex-light" => include_bytes!("../previews/breezex-light.bin"),
        "fuchsia" => include_bytes!("../previews/fuchsia.bin"),
        "banana" => include_bytes!("../previews/banana.bin"),
        "macos" => include_bytes!("../previews/macos.bin"),
        _ => return None,
    };
    unpacked(all)
}

#[cfg(test)]
fn packed(p: &Preview) -> Vec<u8> {
    let mut out = p.ms.to_le_bytes().to_vec();
    out.extend_from_slice(&p.strip.bgra);
    p.frames.iter().for_each(|f| out.extend_from_slice(&f.bgra));
    out
}
fn unpacked(all: &[u8]) -> Option<Preview> {
    let (ms, rest) = all.split_first_chunk::<4>()?;
    let (strip, frames) = rest.split_at_checked((CELL * 5 * CELL * 4) as usize)?;
    let frames = frames.chunks_exact((CELL * CELL * 4) as usize).map(|f| Pixels { w: CELL, h: CELL, bgra: f.to_vec() }).collect();
    Some(Preview { strip: Pixels { w: CELL * 5, h: CELL, bgra: strip.to_vec() }, frames, ms: u32::from_le_bytes(*ms) })
}

/// How many steps an animated cursor has, and how many sixtieths of a second each lasts.
fn timing(ani: &[u8]) -> Option<(u32, u32)> {
    let at = ani.windows(4).position(|w| w == b"anih")? + 8;
    let word = |n: usize| ani.get(at + 4 * n..at + 4 * n + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    Some((word(2)?, word(7)?))
}

/// Draw on an empty, see-through picture.
fn drawn(w: u32, h: u32, draw: impl FnOnce(HDC)) -> Option<Pixels> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let done = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok().map(|bitmap| {
            let old = SelectObject(dc, bitmap.into());
            draw(dc);
            let bgra = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            Pixels { w, h, bgra }
        });
        let _ = DeleteDC(dc);
        done
    }
}

fn load(file: &Path) -> Option<HCURSOR> {
    unsafe { LoadImageW(None, &HSTRING::from(file.as_os_str()), IMAGE_CURSOR, CELL as i32, CELL as i32, LR_LOADFROMFILE).ok().map(|h| HCURSOR(h.0)) }
}

/// A picture of the cursors in `files`. Where there is no file, Windows' own.
fn picture(files: &[Option<PathBuf>; 5]) -> Option<Preview> {
    let side = CELL as i32;
    let turning = files[WAITS as usize].as_ref().and_then(|f| {
        let (steps, jiffies) = timing(&std::fs::read(f).ok()?)?;
        let cursor = load(f)?;
        let steps = steps.min(600);
        let keep = steps.min(FRAMES);
        let frames: Vec<Pixels> = (0..keep)
            .filter_map(|i| drawn(CELL, CELL, |dc| unsafe { drop(DrawIconEx(dc, 0, 0, cursor.into(), side, side, i * steps / keep, None, DI_NORMAL)) }))
            .collect();
        unsafe {
            let _ = DestroyCursor(cursor);
        }
        (frames.len() > 1).then(|| (frames, (steps * jiffies.clamp(1, 60) * 1000 / 60 / keep).max(30)))
    });
    let strip = drawn(CELL * 5, CELL, |dc| {
        for (i, (file, own)) in files.iter().zip([IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_WAIT, IDC_SIZEALL]).enumerate() {
            if i as u32 == WAITS && turning.is_some() {
                continue;
            }
            unsafe {
                let loaded = file.as_deref().and_then(load);
                let cursor = loaded.unwrap_or_else(|| LoadCursorW(None, own).unwrap_or_default());
                let _ = DrawIconEx(dc, i as i32 * side, 0, cursor.into(), side, side, 0, None, DI_NORMAL);
                if let Some(c) = loaded {
                    let _ = DestroyCursor(c);
                }
            }
        }
    })?;
    let (frames, ms) = turning.unwrap_or((vec![], 0));
    Some(Preview { strip, frames, ms })
}

fn shown(found: &[(&str, PathBuf)]) -> [Option<PathBuf>; 5] {
    SHOWN.map(|role| found.iter().find(|f| f.0 == role).map(|f| f.1.clone()))
}

/// The set the user brought, if there is one.
pub fn custom_preview(root: &Path) -> Option<Preview> {
    let set = files(&root.join(CUSTOM));
    (!set.is_empty()).then(|| picture(&shown(&set)))?
}

/// The user's own cursors: as noted before a set was put in place, or as they are now.
pub fn own_preview(root: &Path) -> Option<Preview> {
    let ours = is_ours(&current());
    let noted = if ours { std::fs::read_to_string(root.join(MINE)).unwrap_or_default() } else { String::new() };
    let file = |role: &str| {
        let value = if ours {
            noted.lines().find_map(|l| l.split_once('\t').filter(|(n, _)| *n == role).map(|(_, v)| v.to_string()))
        } else {
            util::reg_text(HKEY_CURRENT_USER, KEY, role)
        };
        value.filter(|v| !v.is_empty()).map(PathBuf::from)
    };
    picture(&SHOWN.map(file))
}

fn reload() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE);
    }
}

pub fn apply(root: &Path, id: &str) -> Result<(), String> {
    let name = if id == CUSTOM { CUSTOM_NAME } else { set(id).ok_or("No such set")?.name };
    let found = files(&root.join(id));
    if found.is_empty() {
        return Err("The files of this set are gone".into());
    }
    keep(root).map_err(|e| e.to_string())?;
    for (role, _) in ROLES {
        // What a set does not have is left to Windows.
        let file = found.iter().find(|f| f.0 == role).map_or(String::new(), |f| f.1.to_string_lossy().into_owned());
        util::reg_set_text(HKEY_CURRENT_USER, KEY, role, &file).map_err(|e| e.message())?;
    }
    util::reg_set_text(HKEY_CURRENT_USER, KEY, "", name).map_err(|e| e.message())?;
    reload();
    Ok(())
}

/// The user's own cursors again. Nothing happens unless one of the sets is in use.
pub fn restore(root: &Path) {
    if !is_ours(&current()) {
        return;
    }
    let Ok(text) = std::fs::read_to_string(root.join(MINE)) else { return };
    for line in text.lines() {
        match line.split_once('\t') {
            Some((n, v)) => drop(util::reg_set_text(HKEY_CURRENT_USER, KEY, n, v)),
            None => util::reg_delete(HKEY_CURRENT_USER, KEY, line),
        }
    }
    reload();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the archives at hand: `QVOOTH_CURSOR_ZIPS=<folder> cargo test -- --ignored every_set`.
    #[test]
    #[ignore]
    fn every_set_unpacks_and_has_its_cursors() {
        let zips = PathBuf::from(std::env::var_os("QVOOTH_CURSOR_ZIPS").expect("QVOOTH_CURSOR_ZIPS"));
        let root = std::env::temp_dir().join(format!("qvooth-cursors-{}", std::process::id()));
        for s in &SETS {
            let zip = std::fs::read(zips.join(s.url.rsplit('/').next().unwrap())).unwrap();
            unpack(&root, s, &zip).unwrap();
            let found: Vec<&str> = files(&root.join(s.id)).iter().map(|f| f.0).collect();
            assert!(found.len() >= 15, "{} has only {found:?}", s.id);
            assert!(unpack(&root, s, &zip[1..]).is_err() && have(&root, s.id));
            import(&root, &zips.join(s.url.rsplit('/').next().unwrap())).unwrap();
            assert_eq!(files(&root.join(CUSTOM)).len(), found.len(), "{} brought by hand", s.id);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Draws the pictures the settings page shows, from the same archives.
    #[test]
    #[ignore]
    fn writes_the_previews() {
        let zips = PathBuf::from(std::env::var_os("QVOOTH_CURSOR_ZIPS").expect("QVOOTH_CURSOR_ZIPS"));
        let root = std::env::temp_dir().join(format!("qvooth-previews-{}", std::process::id()));
        let to = Path::new(env!("CARGO_MANIFEST_DIR")).join("previews");
        std::fs::create_dir_all(&to).unwrap();
        for s in &SETS {
            unpack(&root, s, &std::fs::read(zips.join(s.url.rsplit('/').next().unwrap())).unwrap()).unwrap();
            let picture = picture(&shown(&files(&root.join(s.id)))).unwrap();
            let seen = |p: &Pixels| p.bgra.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
            assert!(seen(&picture.strip) > 500 && picture.frames.iter().all(|f| seen(f) > 50), "{} is blank", s.id);
            assert!(picture.frames.len() > 1, "{} does not turn", s.id);
            std::fs::write(to.join(format!("{}.bin", s.id)), packed(&picture)).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("qvooth-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// A set brought from elsewhere: by the list that came with it, else by the names of the files.
    #[test]
    fn a_set_of_ones_own() {
        let root = scratch("own");
        let from = root.join("from").join("pack");
        std::fs::create_dir_all(&from).unwrap();
        for f in ["a1.cur", "b2.ani", "Link.cur", "Text Select.cur", "notes.txt"] {
            std::fs::write(from.join(f), b"x").unwrap();
        }
        std::fs::write(from.join("Install.inf"), "[Scheme.Reg]\r\nHKCU,\"Control Panel\\Cursors\\Schemes\",\"%N%\",,\"%10%\\%D%\\%pointer%,%10%\\%D%\\..\\..\\b2.ani\"\r\n[Strings]\r\npointer = \"a1.cur\"\r\n").unwrap();
        import(&root, &root.join("from")).unwrap();
        let mut got: Vec<(&str, String)> = files(&root.join(CUSTOM)).into_iter().map(|(r, p)| (r, p.file_name().unwrap().to_string_lossy().into_owned())).collect();
        got.sort();
        assert_eq!(got, [("Arrow", "Arrow.cur".into()), ("Hand", "Hand.cur".into()), ("Help", "Help.ani".into()), ("IBeam", "IBeam.cur".into())]);
        assert_eq!(custom_name(&root), "from");
        // A folder without cursors changes nothing.
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(import(&root, &empty).is_err() && have(&root, CUSTOM));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_picture_is_kept_and_read_again() {
        let px = |w: u32, v| Pixels { w, h: CELL, bgra: vec![v; (w * CELL * 4) as usize] };
        let p = unpacked(&packed(&Preview { strip: px(CELL * 5, 1), frames: vec![px(CELL, 2), px(CELL, 3)], ms: 70 })).unwrap();
        assert_eq!((p.ms, p.frames.len(), p.frames[1].bgra[0], p.strip.w), (70, 2, 3, CELL * 5));
    }
}
