use std::io;
use std::path::PathBuf;

use editor::{EditDeltaError, EditorError, StaleSearchMatch};

fn io_error(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, message)
}

#[test]
fn editor_error_paths_display_and_sources() {
    let read = EditorError::ReadFile {
        path: PathBuf::from("/tmp/missing.txt"),
        source: io_error("missing"),
    };
    assert_eq!(read.path(), Some(std::path::Path::new("/tmp/missing.txt")));
    assert_eq!(read.to_string(), "failed to read /tmp/missing.txt: missing");
    assert!(std::error::Error::source(&read).is_some());

    let write = EditorError::WriteFile {
        path: PathBuf::from("/tmp/out.txt"),
        source: io_error("readonly"),
    };
    assert_eq!(write.path(), Some(std::path::Path::new("/tmp/out.txt")));
    assert_eq!(write.to_string(), "failed to write /tmp/out.txt: readonly");
    assert!(std::error::Error::source(&write).is_some());

    let no_path = EditorError::NoPath;
    assert_eq!(no_path.path(), None);
    assert_eq!(no_path.to_string(), "document has no path; use save_to");
    assert!(std::error::Error::source(&no_path).is_none());
}

#[test]
fn edit_delta_error_display_variants() {
    let future = EditDeltaError::FutureVersion {
        requested: 5,
        current: 3,
    };
    assert_eq!(
        future.to_string(),
        "requested version 5 is newer than current version 3"
    );
    assert!(std::error::Error::source(&future).is_none());

    let history = EditDeltaError::HistoryUnavailable {
        requested: 0,
        oldest_available: 4,
        current: 9,
    };
    let text = history.to_string();
    assert!(text.contains("edit deltas since version 0 are unavailable"));
    assert!(text.contains("history starts at version 4"));
    assert!(text.contains("current 9"));
    assert!(std::error::Error::source(&history).is_none());
}

#[test]
fn stale_search_match_display_and_source() {
    let stale = StaleSearchMatch {
        match_version: 2,
        current_version: 7,
    };
    assert_eq!(
        stale.to_string(),
        "search match is stale: found at version 2, current version is 7"
    );
    assert!(std::error::Error::source(&stale).is_none());
}
