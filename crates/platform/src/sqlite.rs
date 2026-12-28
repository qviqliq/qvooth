//! Reading the databases of other programs, with the SQLite that comes with Windows.
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::mem::transmute;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

// Looked up while running rather than linked: the download engine carries an SQLite of its
// own with the same names.
struct Api {
    open_v2: unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int,
    close: unsafe extern "system" fn(*mut c_void) -> c_int,
    prepare_v2: unsafe extern "system" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int,
    bind_int64: unsafe extern "system" fn(*mut c_void, c_int, i64) -> c_int,
    step: unsafe extern "system" fn(*mut c_void) -> c_int,
    column_count: unsafe extern "system" fn(*mut c_void) -> c_int,
    column_blob: unsafe extern "system" fn(*mut c_void, c_int) -> *const c_void,
    column_bytes: unsafe extern "system" fn(*mut c_void, c_int) -> c_int,
    finalize: unsafe extern "system" fn(*mut c_void) -> c_int,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let dll = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        Some(Api {
            open_v2: transmute(GetProcAddress(dll, s!("sqlite3_open_v2"))?),
            close: transmute(GetProcAddress(dll, s!("sqlite3_close"))?),
            prepare_v2: transmute(GetProcAddress(dll, s!("sqlite3_prepare_v2"))?),
            bind_int64: transmute(GetProcAddress(dll, s!("sqlite3_bind_int64"))?),
            step: transmute(GetProcAddress(dll, s!("sqlite3_step"))?),
            column_count: transmute(GetProcAddress(dll, s!("sqlite3_column_count"))?),
            column_blob: transmute(GetProcAddress(dll, s!("sqlite3_column_blob"))?),
            column_bytes: transmute(GetProcAddress(dll, s!("sqlite3_column_bytes"))?),
            finalize: transmute(GetProcAddress(dll, s!("sqlite3_finalize"))?),
        })
    })
    .as_ref()
}

const READONLY: c_int = 1;
const ROW: c_int = 100;
const DONE: c_int = 101;

/// Open only as long as it is needed: a program may want to replace its file.
pub struct Db(*mut c_void, &'static Api);

impl Db {
    pub fn open(path: &Path) -> Option<Db> {
        let path = CString::new(path.to_string_lossy().as_bytes()).ok()?;
        // It has to be closed even when opening it failed.
        let api = api()?;
        let mut db = Db(null_mut(), api);
        let ok = unsafe { (api.open_v2)(path.as_ptr(), &mut db.0, READONLY, null()) } == 0;
        ok.then_some(db)
    }
    /// Every value as text, nothing as an empty one. `arg` stands for `?1`. `None` when the
    /// question makes no sense there, for example after an update of that program.
    pub fn rows(&self, sql: &CStr, arg: i64) -> Option<Vec<Vec<String>>> {
        let mut st = null_mut();
        let mut out = vec![];
        unsafe {
            if (self.1.prepare_v2)(self.0, sql.as_ptr(), -1, &mut st, null_mut()) != 0 {
                return None;
            }
            // Refused when there is no `?1`, which is fine.
            (self.1.bind_int64)(st, 1, arg);
            let end = loop {
                match (self.1.step)(st) {
                    ROW => out.push((0..(self.1.column_count)(st)).map(|i| text(self.1, st, i)).collect()),
                    end => break end,
                }
            };
            (self.1.finalize)(st);
            (end == DONE).then_some(out)
        }
    }
}
impl Drop for Db {
    fn drop(&mut self) {
        unsafe { (self.1.close)(self.0) };
    }
}

unsafe fn text(api: &Api, st: *mut c_void, i: c_int) -> String {
    let (p, n) = ((api.column_blob)(st, i) as *const u8, (api.column_bytes)(st, i));
    if p.is_null() || n <= 0 {
        return String::new();
    }
    String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_come_as_text() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        assert_eq!(db.rows(c"SELECT 'zażółć', ?1 + 1, NULL UNION ALL SELECT x'41', 2.5, ''", 41).unwrap(), [["zażółć", "42", ""], ["A", "2.5", ""]]);
        assert!(db.rows(c"SELECT x FROM nothing", 0).is_none());
        assert!(Db::open(Path::new(r"C:\no\such.db")).is_none());
    }
}
