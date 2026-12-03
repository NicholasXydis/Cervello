use std::path::Path;

use cervello_core::clock;
use cervello_core::models::{Layout, Record};
use cervello_core::state::State;

pub const LONGEST: u32 = 60;

#[cfg(unix)]
pub fn owned_by_root(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file() && meta.uid() == 0)
}

#[cfg(not(unix))]
pub fn owned_by_root(_path: &Path) -> bool {
    false
}

#[cfg(unix)]
pub fn root_owned_text(path: &Path) -> Option<String> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let mut file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.uid() != 0 {
        return None;
    }
    let mut text = String::new();
    file.read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(not(unix))]
pub fn root_owned_text(_path: &Path) -> Option<String> {
    None
}

pub fn switch_off(layout: &Layout, minutes: u32, now: u64) -> Result<String, String> {
    if !(1..=LONGEST).contains(&minutes) {
        return Err(format!("Choose between 1 and {LONGEST} minutes"));
    }
    let state = State::new(layout.state());
    let record = Record::GuardOff {
        until: clock::stamp(now + u64::from(minutes) * 60),
        minutes,
        at: clock::stamp(now),
    };
    state
        .write("guard-off", "", &record)
        .map_err(|error| error.to_string())?;
    if !owned_by_root(&state.path("guard-off", "")) {
        let _ = state.remove("guard-off", "");
        return Err(
            "cervello guard-off needs sudo. Run sudo \"$(command -v cervello)\" guard-off MINUTES"
                .to_string(),
        );
    }
    Ok(format!(
        "The guard logs only and blocks nothing for the next {minutes} minutes. Then it blocks again by itself"
    ))
}
