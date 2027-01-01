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

/// The names Windows has for its cursors, and what the sets call the file for each.
const ROLES: [(&str, &[&str]); 17] = [
    ("Arrow", &["Pointer.cur", "Default.cur"]),
    ("Help", &["Help.cur"]),
    ("AppStarting", &["Work.ani"]),
    ("Wait", &["Busy.ani"]),
    ("Crosshair", &["Cross.cur"]),
    ("IBeam", &["Text.cur", "IBeam.cur"]),
    ("NWPen", &["Handwriting.cur"]),
    ("No", &["Unavailable.cur", "Unavailiable.cur"]),
    ("SizeNS", &["Vert.cur", "Vertical.cur"]),
    ("SizeWE", &["Horz.cur", "Horizontal.cur"]),
    ("SizeNWSE", &["Dgn1.cur", "Dng1.cur", "Diagonal_1.cur"]),
    ("SizeNESW", &["Dgn2.cur", "Dng2.cur", "Diagonal_2.cur"]),
    ("SizeAll", &["Move.cur"]),
    ("UpArrow", &["Alternate.cur"]),
    ("Hand", &["Link.cur"]),
    ("Pin", &["Pin.cur"]),
    ("Person", &["Person.cur"]),
];
const KEY: &str = r"Control Panel\Cursors";

/// What of a set lies in `folder`: Windows' name and the file.
fn files(folder: &Path) -> Vec<(&'static str, PathBuf)> {
    ROLES.iter().filter_map(|(role, names)| names.iter().map(|n| folder.join(n)).find(|p| p.is_file()).map(|p| (*role, p))).collect()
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
        // Windows brings its own tar, and it reads zip files.
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\tar.exe");
        let ok = Command::new(tar).arg("-xf").arg(&archive).arg("-C").arg(&temp).creation_flags(CREATE_NO_WINDOW.0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(say)?.success();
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
    SETS.iter().any(|s| s.name == name)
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

/// The side of one cursor in a preview, and how many stand side by side.
pub const CELL: u32 = 48;
pub const SHOWN: [&str; 5] = ["Arrow", "Hand", "IBeam", "Wait", "SizeAll"];

/// The picture of a set, drawn beforehand so that it is there before the set is.
pub fn preview(id: &str) -> Option<Pixels> {
    let bgra: &[u8] = match id {
        "googledot-black" => include_bytes!("../previews/googledot-black.bgra"),
        "googledot-blue" => include_bytes!("../previews/googledot-blue.bgra"),
        "bibata-ice" => include_bytes!("../previews/bibata-ice.bgra"),
        "bibata-classic" => include_bytes!("../previews/bibata-classic.bgra"),
        "bibata-amber" => include_bytes!("../previews/bibata-amber.bgra"),
        "bibata-pink" => include_bytes!("../previews/bibata-pink.bgra"),
        "breezex-light" => include_bytes!("../previews/breezex-light.bgra"),
        "fuchsia" => include_bytes!("../previews/fuchsia.bgra"),
        "banana" => include_bytes!("../previews/banana.bgra"),
        "macos" => include_bytes!("../previews/macos.bgra"),
        _ => return None,
    };
    Some(Pixels { w: CELL * 5, h: CELL, bgra: bgra.to_vec() })
}

/// A strip of the cursors in `files`, as premultiplied BGRA. Where there is no file, Windows' own.
fn strip(files: &[Option<PathBuf>; 5]) -> Option<Pixels> {
    let (w, h) = (CELL * 5, CELL);
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let done = bitmap.ok().map(|bitmap| {
            let old = SelectObject(dc, bitmap.into());
            for (i, (file, own)) in files.iter().zip([IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_WAIT, IDC_SIZEALL]).enumerate() {
                let loaded = file.as_ref().and_then(|f| LoadImageW(None, &HSTRING::from(f.as_os_str()), IMAGE_CURSOR, CELL as i32, CELL as i32, LR_LOADFROMFILE).ok());
                let (cursor, ours) = match loaded {
                    Some(h) => (HCURSOR(h.0), true),
                    None => (LoadCursorW(None, own).unwrap_or_default(), false),
                };
                let _ = DrawIconEx(dc, (i as u32 * CELL) as i32, 0, cursor.into(), CELL as i32, CELL as i32, 0, None, DI_NORMAL);
                if ours {
                    let _ = DestroyCursor(cursor);
                }
            }
            let bgra = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            Pixels { w, h, bgra }
        });
        let _ = DeleteDC(dc);
        done
    }
}

#[cfg(test)]
fn shown(found: &[(&str, PathBuf)]) -> [Option<PathBuf>; 5] {
    SHOWN.map(|role| found.iter().find(|f| f.0 == role).map(|f| f.1.clone()))
}

/// The user's own cursors: as noted before a set was put in place, or as they are now.
pub fn own_preview(root: &Path) -> Option<Pixels> {
    let noted = if is_ours(&current()) { std::fs::read_to_string(root.join(MINE)).unwrap_or_default() } else { String::new() };
    let file = |role: &str| {
        let now = if is_ours(&current()) {
            noted.lines().find_map(|l| l.split_once('\t').filter(|(n, _)| *n == role).map(|(_, v)| v.to_string()))
        } else {
            util::reg_text(HKEY_CURRENT_USER, KEY, role)
        };
        now.filter(|v| !v.is_empty()).map(PathBuf::from)
    };
    strip(&SHOWN.map(file))
}

fn reload() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE);
    }
}

pub fn apply(root: &Path, id: &str) -> Result<(), String> {
    let set = set(id).ok_or("No such set")?;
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
    util::reg_set_text(HKEY_CURRENT_USER, KEY, "", set.name).map_err(|e| e.message())?;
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
            let pixels = strip(&shown(&files(&root.join(s.id)))).unwrap();
            assert!(pixels.bgra.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count() > 500, "{} is blank", s.id);
            std::fs::write(to.join(format!("{}.bgra", s.id)), pixels.bgra).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
