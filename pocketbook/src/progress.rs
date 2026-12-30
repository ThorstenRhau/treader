//! Writes how far a book was read into the database of PocketBook's library. It
//! calls no InkView, so it runs in tests on the Mac.

use std::path::Path;

use engine::reader::Status;

use crate::sqlite::{Database, Sqlite};

const FILE: &str = "SELECT files.book_id FROM files
    JOIN folders ON folders.id = files.folder_id AND folders.storageid = files.storageid
    WHERE folders.name = ?1 AND files.filename = ?2";
const PROFILE: &str = "SELECT id FROM profiles WHERE name = ?1";
/// The position and the favorite are PocketBook's. On the right side of a SET,
/// `completed` is the value from before.
const WRITE: &str = "INSERT INTO books_settings
    (bookid, profileid, cpage, npage, completed, completed_ts, opentime)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
    ON CONFLICT (bookid, profileid) DO UPDATE SET
    cpage = ?3, npage = ?4, completed = ?5, opentime = ?6,
    completed_ts = CASE WHEN completed IS ?5 THEN completed_ts ELSE ?6 END";

/// Writes the row of `book`, a full path as the device has it, for the profile
/// of this name. `now` is in Unix seconds. After an error nothing is written.
/// The error names no book.
pub fn write(
    sqlite: &Sqlite,
    database: &Path,
    book: &str,
    profile: &str,
    status: &Status,
    now: u64,
) -> Result<(), String> {
    let database = sqlite.open(database)?;
    database.query("PRAGMA busy_timeout = 750", &[])?;
    // An error from here on closes the database, which undoes the transaction.
    database.query("BEGIN IMMEDIATE", &[])?;
    let (folder, name) = book.rsplit_once('/').unwrap_or(("", book));
    let book = id(&database, FILE, &[folder, name], "book")?;
    let profile = id(&database, PROFILE, &[profile], "profile")?;
    let (page, pages) = pages(status);
    let is_completed = u8::from(status.percent() == 100);
    let values = [
        book,
        profile,
        page.to_string(),
        pages.to_string(),
        is_completed.to_string(),
        now.to_string(),
    ];
    database.query(WRITE, &values.each_ref().map(String::as_str))?;
    database.query("COMMIT", &[])?;
    Ok(())
}

/// What `cpage` and `npage` get. The page counts from 1, so that a finished
/// book has 100 percent. Before the pages are counted, it is the percent.
fn pages(status: &Status) -> (usize, usize) {
    match status.is_exact {
        true => (status.page, status.pages),
        false => (status.percent(), 100),
    }
}

/// The only id that a query gives. `what` it is of is for the error.
fn id(database: &Database, sql: &str, values: &[&str], what: &str) -> Result<String, String> {
    let rows = database.query(sql, values)?;
    let mut ids = rows.into_iter().flatten().filter_map(|(_, id)| id);
    match (ids.next(), ids.next()) {
        (Some(id), None) => Ok(id),
        (None, _) => Err(format!("the library does not list the {what}")),
        _ => Err(format!("the library lists the {what} more than once")),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::sqlite::LIBRARY;
    use crate::test_library::{SCHEMA, TRIGGERS};

    const BOOK: &str = "/mnt/ext1/Books/a.epub";
    const ROWS: [&str; 3] = [
        "INSERT INTO folders VALUES (1, 1, '/mnt/ext1/Books'), (2, 1, '/mnt/ext1/Books/Other')",
        "INSERT INTO files (storageid, folder_id, book_id, filename) VALUES
            (1, 1, 10, 'a.epub'), (1, 2, 20, 'a.epub'), (1, 1, 30, 'b.epub'), (1, 1, 31, 'b.epub')",
        "INSERT INTO profiles VALUES (1, 'default'), (2, 'second')",
    ];

    /// A database in the temporary folder that the library has open.
    struct Library {
        folder: PathBuf,
        sqlite: &'static Sqlite,
        shelf: Database<'static>,
    }

    impl Library {
        /// None on a machine without SQLite, where the test says so and passes.
        fn new(name: &str) -> Option<Self> {
            let sqlite = Sqlite::load(LIBRARY)
                .inspect_err(|why| eprintln!("test skipped: {why}"))
                .ok()?;
            let sqlite: &'static Sqlite = Box::leak(Box::new(sqlite));
            let name = format!("treader-progress-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir(&folder).unwrap();
            let file = folder.join("explorer-3.db");
            fs::write(&file, "").unwrap();
            let shelf = sqlite.open(&file).unwrap();
            let library = Library {
                folder,
                sqlite,
                shelf,
            };
            library.run(&SCHEMA);
            library.run(&ROWS);
            Some(library)
        }

        fn run(&self, statements: &[&str]) {
            for sql in statements {
                self.shelf.query(sql, &[]).unwrap();
            }
        }

        fn write(&self, book: &str, profile: &str, at: Status, now: u64) -> Result<(), String> {
            let file = self.folder.join("explorer-3.db");
            write(self.sqlite, &file, book, profile, &at, now)
        }

        /// All rows, in the order of the columns. A text would be in quotes, so
        /// a bare number is stored as an integer.
        fn rows(&self) -> Vec<String> {
            let columns = [
                "bookid",
                "profileid",
                "position",
                "position_ts",
                "cpage",
                "npage",
                "opentime",
                "completed",
                "completed_ts",
                "favorite",
                "favorite_ts",
                "custom",
            ];
            let columns = columns.map(|column| format!("quote({column})"));
            let sql = format!(
                "SELECT {} FROM books_settings ORDER BY bookid, profileid",
                columns.join(" || ' ' || ")
            );
            let rows = self.shelf.query(&sql, &[]).unwrap();
            rows.into_iter()
                .flatten()
                .filter_map(|(_, row)| row)
                .collect()
        }

        fn completed_ts(&self) -> u64 {
            let sql = "SELECT completed_ts FROM books_settings";
            let rows = self.shelf.query(sql, &[]).unwrap();
            rows[0][0].1.as_ref().unwrap().parse().unwrap()
        }
    }

    impl Drop for Library {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn counted(page: usize, pages: usize) -> Status {
        Status {
            page,
            pages,
            is_exact: true,
            share: page as f64 / pages as f64,
        }
    }

    fn estimated(share: f64) -> Status {
        Status {
            page: 7,
            pages: 40,
            is_exact: false,
            share,
        }
    }

    #[test]
    fn a_listed_book_without_a_row_gets_one() {
        let Some(library) = Library::new("insert") else {
            return;
        };
        library
            .write(BOOK, "default", counted(33, 747), 1000)
            .unwrap();
        let expected = "10 1 NULL NULL 33 747 1000 0 1000 NULL NULL NULL";
        assert_eq!(library.rows(), [expected]);
    }

    #[test]
    fn a_row_keeps_its_position_favorite_and_custom() {
        let Some(library) = Library::new("update") else {
            return;
        };
        library.run(&[
            "INSERT INTO books_settings VALUES (10, 1, 'pbr:/x', 5, 1, 9, 6, 0, 7, 1, 8, 'own')",
        ]);
        library
            .write(BOOK, "default", counted(33, 747), 1000)
            .unwrap();
        let expected = "10 1 'pbr:/x' 5 33 747 1000 0 7 1 8 'own'";
        assert_eq!(library.rows(), [expected]);
    }

    #[test]
    fn the_time_of_completed_changes_only_with_completed() {
        let Some(library) = Library::new("completed") else {
            return;
        };
        // As the firmware leaves a row that no reader wrote.
        library.run(&["INSERT INTO books_settings (bookid, profileid) VALUES (10, 1)"]);
        for (page, now, expected) in [
            (1, 1000, 1000),
            (8, 2000, 1000),
            (9, 3000, 3000),
            (9, 4000, 3000),
            (8, 5000, 5000),
        ] {
            library
                .write(BOOK, "default", counted(page, 9), now)
                .unwrap();
            assert_eq!(library.completed_ts(), expected, "at {now}");
        }
    }

    #[test]
    fn it_works_with_the_triggers_of_the_firmware() {
        let Some(library) = Library::new("triggers") else {
            return;
        };
        library.run(&TRIGGERS);
        let write = |page, now| {
            library
                .write(BOOK, "default", counted(page, 9), now)
                .unwrap()
        };
        write(1, 1000);
        assert!(library.completed_ts() > 1_000_000, "the real time");
        let expected = "10 1 NULL NULL 1 9 1000 0 ";
        assert!(library.rows()[0].starts_with(expected));

        library.run(&["UPDATE books_settings SET completed_ts = 5"]);
        write(8, 2000);
        assert_eq!(library.completed_ts(), 5);
        write(9, 3000);
        assert!(library.completed_ts() > 1_000_000, "the real time");
        let expected = "10 1 NULL NULL 9 9 3000 1 ";
        assert!(library.rows()[0].starts_with(expected));
    }

    #[test]
    fn uncounted_pages_give_the_percent_and_the_last_page_is_completed() {
        let Some(library) = Library::new("percent") else {
            return;
        };
        for (status, expected) in [
            (estimated(0.127), "12 100 1000 0"),
            (estimated(1.0), "100 100 1000 1"),
            (counted(720, 721), "720 721 1000 0"),
            (counted(721, 721), "721 721 1000 1"),
        ] {
            library.write(BOOK, "default", status, 1000).unwrap();
            let row = &library.rows()[0];
            let start = format!("10 1 NULL NULL {expected} ");
            assert!(row.starts_with(&start), "{row}");
        }
    }

    #[test]
    fn the_percent_of_the_calibre_plugin_is_that_of_the_menu() {
        for all in 1..=1000 {
            for page in 1..=all {
                let status = counted(page, all);
                let (cpage, npage) = pages(&status);
                let shown = (100.0 * cpage as f64 / npage as f64).min(100.0);
                assert_eq!(shown as usize, status.percent(), "{page} of {all}");
            }
        }
    }

    #[test]
    fn the_same_name_in_another_folder_and_another_profile_stay() {
        let Some(library) = Library::new("others") else {
            return;
        };
        library.run(&[
            "INSERT INTO books_settings (bookid, profileid, cpage) VALUES (10, 1, 3), (20, 1, 4)",
        ]);
        library
            .write(BOOK, "second", counted(33, 747), 1000)
            .unwrap();
        let expected = [
            "10 1 NULL NULL 3 NULL NULL NULL NULL NULL NULL NULL",
            "10 2 NULL NULL 33 747 1000 0 1000 NULL NULL NULL",
            "20 1 NULL NULL 4 NULL NULL NULL NULL NULL NULL NULL",
        ];
        assert_eq!(library.rows(), expected);
        let other = "/mnt/ext1/Books/Other/a.epub";
        library
            .write(other, "default", counted(5, 6), 2000)
            .unwrap();
        assert_eq!(library.rows()[..2], expected[..2]);
        let written = "20 1 NULL NULL 5 6 2000 0 2000 NULL NULL NULL";
        assert_eq!(library.rows()[2], written);
    }

    #[test]
    fn without_one_book_and_one_profile_nothing_is_written() {
        let Some(library) = Library::new("missing") else {
            return;
        };
        for (book, profile, expected) in [
            (
                "/mnt/ext1/a.epub",
                "default",
                "the library does not list the book",
            ),
            (
                "/mnt/ext1/Books/b.epub",
                "default",
                "the library lists the book more than once",
            ),
            (BOOK, "third", "the library does not list the profile"),
        ] {
            let why = library.write(book, profile, counted(1, 9), 1000);
            assert_eq!(why, Err(expected.into()));
        }
        assert!(library.rows().is_empty());
        // Nothing holds the lock.
        library.run(&["BEGIN IMMEDIATE", "COMMIT"]);
    }

    #[test]
    fn a_locked_database_is_given_up_after_750_ms() {
        let Some(library) = Library::new("locked") else {
            return;
        };
        library.run(&["BEGIN IMMEDIATE"]);
        let start = Instant::now();
        let why = library.write(BOOK, "default", counted(1, 9), 1000);
        let took = start.elapsed();
        assert_eq!(why, Err("database is locked".into()));
        // SQLite adds up its waits and not the time that passes.
        let range = Duration::from_millis(700)..Duration::from_secs(5);
        assert!(range.contains(&took), "{took:?}");
        library.run(&["COMMIT"]);
        assert!(library.rows().is_empty());
    }
}
