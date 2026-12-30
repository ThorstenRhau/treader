//! The device's own SQLite, loaded when the program runs.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use crate::inkview::{open_library, string, symbol};

pub const LIBRARY: &CStr = if cfg!(target_os = "macos") {
    c"libsqlite3.dylib"
} else {
    c"libsqlite3.so.0"
};

const OK: c_int = 0;
const ROW: c_int = 100;
const DONE: c_int = 101;
const OPEN_READWRITE: c_int = 2;
/// Tells SQLite to copy a bound text at once.
const TRANSIENT: isize = -1;

macro_rules! functions {
    ($($field:ident = $name:literal: $type:ty,)*) => {
        /// The ten functions that tReader uses.
        pub struct Sqlite {
            $($field: $type,)*
        }

        impl Sqlite {
            /// Fails if the library or a function is missing.
            pub fn load(library: &CStr) -> Result<Self, String> {
                let library = open_library(library)?;
                // SAFETY: each type is that of the function in `sqlite3.h`.
                unsafe {
                    Ok(Sqlite {
                        $($field: symbol(library, $name)
                            .ok_or_else(|| format!("SQLite has no {}", $name.to_string_lossy()))?,)*
                    })
                }
            }
        }
    };
}

type Connection = *mut c_void;
type Statement = *mut c_void;

functions! {
    open = c"sqlite3_open_v2":
        unsafe extern "C" fn(*const c_char, *mut Connection, c_int, *const c_char) -> c_int,
    close = c"sqlite3_close": unsafe extern "C" fn(Connection) -> c_int,
    message = c"sqlite3_errmsg": unsafe extern "C" fn(Connection) -> *const c_char,
    prepare = c"sqlite3_prepare_v2":
        unsafe extern "C" fn(Connection, *const c_char, c_int, *mut Statement, *mut *const c_char) -> c_int,
    bind_text = c"sqlite3_bind_text":
        unsafe extern "C" fn(Statement, c_int, *const c_char, c_int, isize) -> c_int,
    step = c"sqlite3_step": unsafe extern "C" fn(Statement) -> c_int,
    column_count = c"sqlite3_column_count": unsafe extern "C" fn(Statement) -> c_int,
    column_name = c"sqlite3_column_name": unsafe extern "C" fn(Statement, c_int) -> *const c_char,
    column_text = c"sqlite3_column_text": unsafe extern "C" fn(Statement, c_int) -> *const c_char,
    finalize = c"sqlite3_finalize": unsafe extern "C" fn(Statement) -> c_int,
}

/// A row as names and values. None is NULL.
pub type Row = Vec<(String, Option<String>)>;

pub struct Database<'a> {
    sqlite: &'a Sqlite,
    connection: Connection,
}

impl Sqlite {
    /// Opens a database that exists.
    pub fn open(&self, path: &Path) -> Result<Database<'_>, String> {
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|why| why.to_string())?;
        let mut connection = ptr::null_mut();
        // SAFETY: the path is a C string and `connection` a place for the
        // result, which is closed also after an error.
        let result =
            unsafe { (self.open)(path.as_ptr(), &mut connection, OPEN_READWRITE, ptr::null()) };
        let database = Database {
            sqlite: self,
            connection,
        };
        match result {
            OK => Ok(database),
            _ => Err(database.message()),
        }
    }
}

impl Database<'_> {
    /// Runs one statement, with `values` for `?1` and so on.
    pub fn query(&self, sql: &str, values: &[&str]) -> Result<Vec<Row>, String> {
        let sqlite = self.sqlite;
        let sql = CString::new(sql).map_err(|why| why.to_string())?;
        let mut statement = ptr::null_mut();
        // SAFETY: the connection is open, the text a C string and `statement`
        // a place for the result.
        let result = unsafe {
            (sqlite.prepare)(
                self.connection,
                sql.as_ptr(),
                -1,
                &mut statement,
                ptr::null_mut(),
            )
        };
        if result != OK {
            return Err(self.message());
        }
        let rows = self.rows(statement, values);
        // SAFETY: the statement was prepared and is not used again.
        unsafe { (sqlite.finalize)(statement) };
        rows
    }

    fn rows(&self, statement: Statement, values: &[&str]) -> Result<Vec<Row>, String> {
        let sqlite = self.sqlite;
        for (number, value) in values.iter().enumerate() {
            // SAFETY: SQLite copies the bytes of `value` before it returns.
            let result = unsafe {
                (sqlite.bind_text)(
                    statement,
                    number as c_int + 1,
                    value.as_ptr().cast(),
                    value.len() as c_int,
                    TRANSIENT,
                )
            };
            if result != OK {
                return Err(self.message());
            }
        }
        let mut rows = Vec::new();
        loop {
            // SAFETY: the statement is prepared. The strings of a column are
            // read before the next step, which may free them.
            unsafe {
                match (sqlite.step)(statement) {
                    ROW => rows.push(
                        (0..(sqlite.column_count)(statement))
                            .map(|column| {
                                let name = string((sqlite.column_name)(statement, column));
                                let value = string((sqlite.column_text)(statement, column));
                                (name.unwrap_or_default(), value)
                            })
                            .collect(),
                    ),
                    DONE => return Ok(rows),
                    _ => return Err(self.message()),
                }
            }
        }
    }

    fn message(&self) -> String {
        // SAFETY: SQLite returns a C string that stays until the next call.
        unsafe { string((self.sqlite.message)(self.connection)) }.unwrap_or_default()
    }
}

impl Drop for Database<'_> {
    fn drop(&mut self) {
        // SAFETY: all statements are finalized, and the connection is not used
        // again. Closing a null pointer does nothing.
        unsafe { (self.sqlite.close)(self.connection) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None on a machine without SQLite, where the test says so and passes.
    fn sqlite() -> Option<Sqlite> {
        Sqlite::load(LIBRARY)
            .inspect_err(|why| eprintln!("test skipped: {why}"))
            .ok()
    }

    #[test]
    fn a_query_gives_names_values_and_null() {
        let Some(sqlite) = sqlite() else { return };
        let file = std::env::temp_dir().join(format!("treader-sqlite-{}", std::process::id()));
        std::fs::write(&file, "").unwrap();
        let database = sqlite.open(&file).unwrap();
        database.query("CREATE TABLE t (a, b)", &[]).unwrap();
        database
            .query("INSERT INTO t (a) VALUES (?1)", &["one"])
            .unwrap();

        let rows = database.query("SELECT * FROM t", &[]).unwrap();
        let why = database.query("SELECT * FROM missing", &[]).unwrap_err();

        let expected = vec![("a".into(), Some("one".into())), ("b".into(), None)];
        assert_eq!(rows, [expected]);
        assert!(why.contains("missing"), "{why}");
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_database_that_does_not_exist_is_not_made() {
        let Some(sqlite) = sqlite() else { return };
        let file = std::env::temp_dir().join(format!("treader-no-database-{}", std::process::id()));

        assert!(sqlite.open(&file).is_err());
        assert!(!file.exists());
    }

    #[test]
    fn a_library_without_the_functions_is_named() {
        let library = if cfg!(target_os = "macos") {
            c"libSystem.dylib"
        } else {
            c"libc.so.6"
        };
        let why = Sqlite::load(library).err().unwrap();
        assert!(why.contains("sqlite3_open_v2"), "{why}");
    }
}
