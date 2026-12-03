use std::fs;
use std::sync::Arc;
use std::thread;

use cervello_core::models::Record;
use cervello_core::state::State;

fn health(session: &str) -> Record {
    Record::Health {
        session: session.to_string(),
        at: "2026-11-29T10:00:00Z".to_string(),
        floor: "ok".to_string(),
        sandbox: "ok".to_string(),
        login: "subscription".to_string(),
        version: "r1".to_string(),
    }
}

fn planted(content: &[u8]) -> (tempfile::TempDir, State) {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(folder.path());
    let path = state.path("health", "s1");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    (folder, state)
}

#[test]
fn f19_missing_state_file_is_missing() {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(folder.path());
    assert_eq!(state.read::<Record>("health", "s1"), None);
}

#[test]
fn f19_empty_state_file_is_missing() {
    let (_folder, state) = planted(b"");
    assert_eq!(state.read::<Record>("health", "s1"), None);
}

#[test]
fn f19_cut_short_state_file_is_missing() {
    let full = serde_json::to_string(&health("s1")).unwrap();
    let (_folder, state) = planted(&full.as_bytes()[..full.len() / 2]);
    assert_eq!(state.read::<Record>("health", "s1"), None);
}

#[test]
fn f19_broken_state_file_is_missing() {
    let (_folder, state) = planted(b"{\"kind\": \"health\", \"session\": 7}");
    assert_eq!(state.read::<Record>("health", "s1"), None);
}

#[test]
fn f19_written_record_reads_back() {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(folder.path());
    state.write("health", "s1", &health("s1")).unwrap();
    assert_eq!(state.read::<Record>("health", "s1"), Some(health("s1")));
}

#[test]
fn f19_write_leaves_no_temporary_file() {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(folder.path());
    state.write("health", "s1", &health("s1")).unwrap();
    let names: Vec<String> = fs::read_dir(folder.path().join("health"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().all(|name| !name.ends_with(".tmp")),
        "{names:?}"
    );
}

#[test]
fn f19_reader_ignores_a_leftover_temporary_file() {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(folder.path());
    state.write("health", "s1", &health("s1")).unwrap();
    fs::write(folder.path().join("health/.s1.json.99.0.tmp"), b"{\"kind\"").unwrap();
    assert_eq!(state.read::<Record>("health", "s1"), Some(health("s1")));
}

#[test]
fn f19_two_writers_at_once_lose_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let state = Arc::new(State::new(folder.path()));
    let writers: Vec<_> = (0..2)
        .map(|_| {
            let state = Arc::clone(&state);
            thread::spawn(move || {
                for _ in 0..200 {
                    state
                        .update::<u64, _>("count", "shared", |old| old.unwrap_or(0) + 1)
                        .unwrap();
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }
    assert_eq!(state.read::<u64>("count", "shared"), Some(400));
}

#[test]
fn f19_session_names_cannot_leave_the_state_folder() {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(folder.path());
    let path = state.path("health", "../../outside");
    assert!(path.starts_with(folder.path().join("health")));
}
