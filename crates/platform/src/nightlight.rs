//! Night light. Windows gives programs no switch for it, but keeps its state in the registry and
//! watches what is written there. The value is a small record of its own making.
use windows::core::*;
use windows::Win32::System::Registry::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

/// Where the record says how long its inner part is, and where the mark of being on sits in it.
const LENGTH: usize = 18;
const MARK: usize = 23;
/// When it was written: seconds since 1970 in five bytes of seven bits.
const WHEN: std::ops::Range<usize> = 10..15;

fn read_state(b: &[u8]) -> Option<bool> {
    if b.len() < MARK + 2 || !b.starts_with(&[0x43, 0x42, 0x01, 0x00]) {
        return None;
    }
    match b[LENGTH] {
        0x15 if b[MARK..MARK + 2] == [0x10, 0x00] => Some(true),
        0x13 => Some(false),
        _ => None,
    }
}

/// The record with the light the other way, or `None` if it already is that way or looks different than expected.
fn switched(b: &[u8], on: bool, now: u64) -> Option<Vec<u8>> {
    if read_state(b)? == on {
        return None;
    }
    let mut out = b.to_vec();
    if on {
        out[LENGTH] = 0x15;
        out.splice(MARK..MARK, [0x10, 0x00]);
    } else {
        out[LENGTH] = 0x13;
        out.drain(MARK..MARK + 2);
    }
    // Windows takes no notice of a record that is not newer than the one it has.
    for (i, at) in WHEN.enumerate() {
        let more = if i + 1 < WHEN.len() { 0x80 } else { 0 };
        out[at] = ((now >> (7 * i)) & 0x7F) as u8 | more;
    }
    Some(out)
}

fn record() -> Option<Vec<u8>> {
    crate::util::reg_bytes(HKEY_CURRENT_USER, KEY, "Data")
}

/// `None` when Windows keeps it in a way not known here.
pub fn is_on() -> Option<bool> {
    read_state(&record()?)
}

pub fn set(on: bool) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    let Some(new) = record().and_then(|b| switched(&b, on, now)) else { return false };
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(KEY), w!("Data"), REG_BINARY.0, Some(new.as_ptr() as _), new.len() as u32).is_ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Windows 11 wrote it with the light off.
    const OFF: [u8; 41] = [
        0x43, 0x42, 0x01, 0x00, 0x0A, 0x02, 0x01, 0x00, 0x2A, 0x06, 0xDB, 0x93, 0xC3, 0xD9, 0x06, 0x2A, 0x2B, 0x0E, 0x13, 0x43, 0x42, 0x01, 0x00, 0xD0, 0x0A, 0x02, 0xC6, 0x14, 0xC8, 0x81, 0x87, 0xF0, 0xAD, 0xBB, 0xE5, 0xEE, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn on_and_off_again() {
        assert_eq!(read_state(&OFF), Some(false));
        assert_eq!(switched(&OFF, false, 1), None);
        let on = switched(&OFF, true, 1_798_400_000).unwrap();
        assert_eq!((on.len(), read_state(&on)), (43, Some(true)));
        let off = switched(&on, false, 1_798_400_001).unwrap();
        assert_eq!((off.len(), read_state(&off)), (41, Some(false)));
        assert_eq!(off[WHEN.end..], OFF[WHEN.end..]);
        assert_eq!(read_state(b"something else"), None);
    }
}
