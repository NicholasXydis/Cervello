#![cfg(unix)]

mod install_support;

use std::fs;

use install_support::{READY, Setup, plain};

#[test]
fn r8_a_preset_with_a_link_or_given_as_its_own_copy_changes_nothing() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let copy = setup.layout().preset();
    let before = fs::read_to_string(copy.join("preset.toml")).unwrap();
    let result = setup.run_full(
        &|question, default| setup.answer(question, default, "yes"),
        &plain,
        &READY,
        Some(copy.clone()),
    );
    assert!(result.unwrap_err().contains("own copy"));
    assert_eq!(
        fs::read_to_string(copy.join("preset.toml")).unwrap(),
        before
    );
    let folder = setup.home.join("linked-preset");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("preset.toml"), "comments = \"allowed\"\n").unwrap();
    std::os::unix::fs::symlink("/nowhere/at/all", folder.join("machines.toml")).unwrap();
    let result = setup.run_full(
        &|question, default| setup.answer(question, default, "yes"),
        &plain,
        &READY,
        Some(folder),
    );
    assert!(result.unwrap_err().contains("is a link"));
    assert_eq!(
        fs::read_to_string(copy.join("preset.toml")).unwrap(),
        before
    );
}

#[test]
fn r8_a_file_removed_from_the_preset_is_removed_from_the_copy() {
    let setup = Setup::new();
    let folder = setup.home.join("my-preset");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("preset.toml"),
        "comments = \"none\"\nagents = []\nagent_commits = false\n",
    )
    .unwrap();
    fs::write(
        folder.join("machines.toml"),
        "[machines.box]\nkind = \"server\"\n",
    )
    .unwrap();
    let ask = |question: &str, default: &str| setup.answer(question, default, "yes");
    assert_eq!(
        setup
            .run_full(&ask, &plain, &READY, Some(folder.clone()))
            .unwrap(),
        0
    );
    fs::remove_file(folder.join("machines.toml")).unwrap();
    assert_eq!(
        setup.run_full(&ask, &plain, &READY, Some(folder)).unwrap(),
        0
    );
    assert!(!setup.layout().preset().join("machines.toml").exists());
}
