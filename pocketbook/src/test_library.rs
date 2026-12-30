//! The schema of the library's database for tests, as read on the Q on
//! 2026-12-29. Only the tables that tReader uses.

pub const SCHEMA: [&str; 5] = [
    "PRAGMA journal_mode=WAL",
    "CREATE TABLE books_settings( bookid INTEGER, profileid INTEGER, position TEXT, position_ts INTEGER, cpage INTEGER, npage INTEGER, opentime INTEGER, completed INTEGER, completed_ts INTEGER, favorite INTEGER, favorite_ts INTEGER, custom TEXT, PRIMARY KEY(bookid,profileid), FOREIGN KEY(bookid) references books_impl(id), FOREIGN KEY(profileid) references profiles(id))",
    "CREATE TABLE files( id INTEGER PRIMARY KEY AUTOINCREMENT,  storageid INTEGER,  folder_id INTEGER,  book_id INTEGER,  filename TEXT, size INTEGER, modification_time INTEGER,  fast_hash TEXT,  ext TEXT, FOREIGN KEY(storageid) REFERENCES storages(id), FOREIGN KEY(folder_id) REFERENCES folders(id), FOREIGN KEY(book_id) REFERENCES books_impl(id) )",
    "CREATE TABLE folders( id INTEGER PRIMARY KEY AUTOINCREMENT, storageid INTEGER, name TEXT, FOREIGN KEY(storageid) REFERENCES storages(id), UNIQUE(storageid, name) ON CONFLICT FAIL)",
    "CREATE TABLE profiles(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT)",
];

/// The firmware's own, which write the real time.
pub const TRIGGERS: [&str; 2] = [
    "CREATE TRIGGER completed_ts_update AFTER UPDATE ON books_settings WHEN NEW.completed <> OLD.completed BEGIN     UPDATE books_settings SET completed_ts = strftime('%s', 'now') WHERE bookid = NEW.bookid  AND profileid = NEW.profileid; END",
    "CREATE TRIGGER completed_ts_insert AFTER INSERT ON books_settings  BEGIN     UPDATE books_settings SET completed_ts = strftime('%s', 'now') WHERE bookid = NEW.bookid  AND profileid = NEW.profileid; END",
];
