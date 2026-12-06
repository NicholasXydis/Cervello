#![cfg(unix)]

mod install_support;

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use cervello::install::{uninstall, upgrade};
use install_support::{Setup, plain};

fn asked<'a>(
    answer: &'static str,
    privileged: &'a dyn Fn(&str) -> Result<(), String>,
) -> uninstall::Asked<'a> {
    uninstall::Asked {
        privileged,
        say: &|_| {},
        ask: Box::leak(Box::new(move |_: &str, _: &str| answer.to_string())),
    }
}

fn installed_with_own_rules() -> Setup {
    let setup = Setup::new();
    let memory = setup.home.join(".claude/CLAUDE.md");
    fs::create_dir_all(memory.parent().unwrap()).unwrap();
    fs::write(&memory, "my own rules\n").unwrap();
    assert_eq!(setup.install(), 0);
    setup
}

#[test]
fn an_uninstall_answered_no_or_refused_changes_nothing() {
    let setup = installed_with_own_rules();
    let live = setup.current();
    assert_eq!(
        uninstall::run(&setup.layout(), &asked("no", &plain)).unwrap(),
        1
    );
    let refuse = |_: &str| Err("refused".to_string());
    assert!(uninstall::run(&setup.layout(), &asked("yes", &refuse)).is_err());
    assert_eq!(setup.current(), live);
    assert!(setup.managed.join("managed-settings.json").exists());
    assert!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md"))
            .unwrap()
            .contains(".cervello/releases")
    );
}

#[test]
fn an_uninstall_puts_your_files_back_and_keeps_your_notes_and_preset() {
    let setup = installed_with_own_rules();
    let layout = setup.layout();
    assert_eq!(uninstall::run(&layout, &asked("yes", &plain)).unwrap(), 0);
    for gone in [
        "cervello",
        "cervello.undo",
        "managed-settings.json",
        "CLAUDE.md",
    ] {
        assert!(!setup.managed.join(gone).exists(), "{gone}");
    }
    assert_eq!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md")).unwrap(),
        "my own rules\n"
    );
    let skills = setup.home.join(".claude/skills");
    for name in ["check", "handoff", "learn", "teach"] {
        assert!(!skills.join(name).exists(), "{name}");
    }
    for gone in [layout.releases(), layout.state(), layout.cache()] {
        assert!(!gone.exists(), "{}", gone.display());
    }
    for kept in [
        layout.vault.clone(),
        layout.preset().join("preset.toml"),
        layout.private().join("registry.toml"),
        layout.secrets(),
        layout.config(),
    ] {
        assert!(kept.exists(), "{}", kept.display());
    }
    assert_eq!(setup.install(), 0);
    assert!(setup.managed.join("managed-settings.json").exists());
}

#[test]
fn upgrade_checks_the_wheel_then_runs_uv_and_the_new_init() {
    let folder = tempfile::tempdir().unwrap();
    let wheel = folder
        .path()
        .join("cervello-0.2.0-py3-none-macosx_11_0_arm64.whl");
    fs::write(&wheel, "wheel").unwrap();
    let ran = RefCell::new(Vec::new());
    let program = |name: &str, args: &[&str]| {
        ran.borrow_mut().push(format!("{name} {}", args.join(" ")));
        Ok(())
    };
    let yes = |_: &str, _: &str| "yes".to_string();
    assert_eq!(upgrade::run(&wheel, &yes, &|_| {}, &program).unwrap(), 0);
    let found = ran.borrow().clone();
    assert_eq!(
        found[0],
        format!("uv tool install --force {}", wheel.display())
    );
    assert_eq!(found[1], "cervello init");
    ran.borrow_mut().clear();
    let no = |_: &str, _: &str| "no".to_string();
    assert_eq!(upgrade::run(&wheel, &no, &|_| {}, &program).unwrap(), 1);
    assert!(ran.borrow().is_empty());
    for bad in [
        folder.path().join("other.whl"),
        folder.path().join("cervello-0.2.0.tar.gz"),
        Path::new("/nowhere/cervello-1.whl").to_path_buf(),
    ] {
        assert!(
            upgrade::run(&bad, &yes, &|_| {}, &program).is_err(),
            "{}",
            bad.display()
        );
    }
    let failing = |name: &str, _: &[&str]| {
        if name == "cervello" {
            Err("refused".to_string())
        } else {
            Ok(())
        }
    };
    let error = upgrade::run(&wheel, &yes, &|_| {}, &failing).unwrap_err();
    assert!(error.contains("stays live"), "{error}");
}

#[test]
fn a_second_install_rollback_or_uninstall_at_the_same_time_is_refused() {
    let setup = Setup::new();
    assert_eq!(setup.install(), 0);
    let lock = cervello::install::lock::path(&setup.home);
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock)
        .unwrap();
    held.lock().unwrap();
    let error = setup
        .run_with(
            &|question, default| setup.answer(question, default, "yes"),
            &plain,
        )
        .unwrap_err();
    assert!(error.contains("another cervello"), "{error}");
    assert!(
        cervello::install::rollback::run(&setup.layout(), false, &install_support::agreed())
            .is_err()
    );
    assert!(uninstall::run(&setup.layout(), &asked("yes", &plain)).is_err());
    assert!(setup.managed.join("managed-settings.json").exists());
    held.unlock().unwrap();
    assert_eq!(setup.install(), 0);
}

#[test]
fn v3_the_new_rules_are_checked_with_the_new_policy_before_any_change() {
    let folder = tempfile::tempdir().unwrap();
    let layout = cervello_core::models::Layout::new(
        folder.path().join("home"),
        folder.path().join("vault"),
        folder.path().join("managed"),
    );
    fs::create_dir_all(&layout.vault).unwrap();
    assert!(cervello::install::smoke::rules(Path::new("policy"), &layout).is_ok());
    let weak = folder.path().join("policy");
    fs::create_dir_all(&weak).unwrap();
    for name in [
        "settings.toml",
        "sites.toml",
        "sites-stacks.toml",
        "sites-languages.toml",
    ] {
        fs::copy(Path::new("policy").join(name), weak.join(name)).unwrap();
    }
    let guard = fs::read_to_string("policy/guard.toml").unwrap();
    assert!(guard.contains("allowed = [\"status\""));
    let loosened = guard
        .replacen(
            "allowed = [\"status\"",
            "allowed = [\"commit\", \"status\"",
            1,
        )
        .replacen(
            "[git.flags]\n",
            "[git.flags]\ncommit = [\"-m=\", \"-m\"]\n",
            1,
        );
    fs::write(weak.join("guard.toml"), loosened).unwrap();
    let error = cervello::install::smoke::rules(&weak, &layout).unwrap_err();
    assert!(error.contains("git commit"), "{error}");
}

#[test]
fn the_admin_step_of_an_uninstall_also_clears_the_root_owned_off_switch() {
    let setup = installed_with_own_rules();
    let layout = setup.layout();
    let off = layout.state().join("guard-off");
    fs::create_dir_all(&off).unwrap();
    let scripts = RefCell::new(Vec::new());
    let privileged = |script: &str| {
        scripts.borrow_mut().push(script.to_string());
        plain(script)
    };
    assert_eq!(
        uninstall::run(&layout, &asked("yes", &privileged)).unwrap(),
        0
    );
    assert!(scripts.borrow()[0].contains(&off.to_string_lossy().to_string()));
    assert!(!off.exists());
}

#[test]
fn an_uninstall_after_a_broken_one_still_clears_the_empty_skill_folders() {
    let setup = installed_with_own_rules();
    let layout = setup.layout();
    let skills = setup.home.join(".claude/skills");
    for name in ["check", "handoff", "learn", "teach"] {
        let _ = fs::remove_file(skills.join(name).join(".cervello"));
    }
    assert_eq!(uninstall::run(&layout, &asked("yes", &plain)).unwrap(), 0);
    for name in ["check", "handoff", "learn", "teach"] {
        assert!(!skills.join(name).exists(), "{name}");
    }
}

#[test]
fn an_empty_skill_folder_left_behind_does_not_block_the_skills_but_your_own_skill_stays() {
    let setup = Setup::new();
    let skills = setup.home.join(".claude/skills");
    fs::create_dir_all(skills.join("check")).unwrap();
    fs::create_dir_all(skills.join("teach")).unwrap();
    fs::write(skills.join("teach/SKILL.md"), "my own teach skill\n").unwrap();
    assert_eq!(setup.install(), 0);
    assert!(skills.join("check/SKILL.md").exists() && skills.join("check/.cervello").exists());
    assert_eq!(
        fs::read_to_string(skills.join("teach/SKILL.md")).unwrap(),
        "my own teach skill\n"
    );
    assert!(!skills.join("teach/.cervello").exists());
}

#[test]
fn lines_you_add_to_your_global_memory_after_the_install_survive_the_uninstall() {
    let fresh = Setup::new();
    assert_eq!(fresh.install(), 0);
    let memory = fresh.home.join(".claude/CLAUDE.md");
    let text = fs::read_to_string(&memory).unwrap();
    fs::write(&memory, format!("{text}Answer in French\n")).unwrap();
    let said = RefCell::new(Vec::new());
    let ask = |_: &str, _: &str| "yes".to_string();
    let asked = uninstall::Asked {
        privileged: &plain,
        say: &|line| said.borrow_mut().push(line.to_string()),
        ask: &ask,
    };
    assert_eq!(uninstall::run(&fresh.layout(), &asked).unwrap(), 0);
    assert_eq!(fs::read_to_string(&memory).unwrap(), "Answer in French\n");

    let setup = installed_with_own_rules();
    let memory = setup.home.join(".claude/CLAUDE.md");
    let text = fs::read_to_string(&memory).unwrap();
    fs::write(
        &memory,
        text.replace("my own rules\n", "my own rules\nand one more\n"),
    )
    .unwrap();
    assert_eq!(uninstall::run(&setup.layout(), &asked).unwrap(), 0);
    assert_eq!(
        fs::read_to_string(&memory).unwrap(),
        "my own rules\nand one more\n"
    );
    assert_eq!(
        fs::read_to_string(setup.home.join(".claude/CLAUDE.md.before-cervello")).unwrap(),
        "my own rules\n"
    );
    assert!(
        said.borrow()
            .iter()
            .any(|line| line.contains("before-cervello"))
    );
}

#[test]
fn the_import_line_alone_is_taken_out_of_a_memory_file() {
    let text = "@/h/.cervello/releases/current/rules/working.md\n\nmine\n  @/x/.cervello/releases/a/b.md\nkeep @ this\n";
    assert_eq!(uninstall::without_import(text), "mine\nkeep @ this\n");
}
