mod module_support;
mod setup_support;

use std::fs;

use cervello::setup::plan;
use module_support::Home;
use setup_support::{Recorder, run, undo};

fn backups(home: &Home) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(home.layout.state().join("backups/setup"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    found.sort();
    found
}

#[test]
fn a_failed_mise_run_leaves_no_backup_for_undo_to_pick() {
    let home = Home::new();
    let mut runner = Recorder::new(&home.layout.home);
    runner.failing = Some("use --global");
    assert!(run(&home, &runner, "y", &["core"]).0.is_err());
    assert!(backups(&home).is_empty());
    assert!(undo(&home, "y").0.is_err());
}

#[test]
fn a_dotfiles_only_run_keeps_its_own_backup_for_undo() {
    let home = Home::new();
    let config = plan::mise_config(&home.layout.home);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let pins = plan::groups(&home.release).unwrap();
    let mut text = "[tools]\n".to_string();
    for (tool, pin) in &pins.groups["core"].mise {
        text.push_str(&format!("{tool} = \"{pin}\"\n"));
    }
    fs::write(&config, &text).unwrap();
    fs::write(
        home.layout.preset().join("dotfiles.toml"),
        "repo = \"someone/Dotfiles\"\n",
    )
    .unwrap();
    fs::write(home.layout.home.join(".zshrc"), "mine\n").unwrap();
    let mut runner = Recorder::new(&home.layout.home);
    runner.diff = "+alias ll=ls\n".to_string();
    let (result, said) = run(&home, &runner, "y", &["core"]);
    assert_eq!(result, Ok(0), "{said}");
    assert!(said.contains("already pinned"), "{said}");
    assert_eq!(backups(&home), ["100"]);
    assert_eq!(undo(&home, "y").0, Ok(0));
    assert_eq!(
        fs::read_to_string(home.layout.home.join(".zshrc")).unwrap(),
        "mine\n"
    );
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
}

#[test]
fn a_managed_path_outside_home_stops_before_any_change() {
    let home = Home::new();
    fs::write(
        home.layout.preset().join("dotfiles.toml"),
        "repo = \"someone/Dotfiles\"\n",
    )
    .unwrap();
    for listed in [
        "/etc/hosts\n".to_string(),
        format!("{}/../x\n", home.layout.home.display()),
    ] {
        let mut runner = Recorder::new(&home.layout.home);
        runner.diff = "+x\n".to_string();
        runner.managed = Some(listed.clone());
        let mut quiet = runner;
        quiet.missing = vec!["use --global"];
        let (result, _) = run(&home, &quiet, "y", &["core"]);
        let error = result.unwrap_err();
        assert!(error.contains("Nothing was applied"), "{listed} {error}");
        assert!(
            !quiet
                .calls()
                .iter()
                .any(|call| call.ends_with("chezmoi apply"))
        );
    }
}

#[test]
fn no_to_the_download_runs_no_chezmoi_init() {
    let home = Home::new();
    fs::write(
        home.layout.preset().join("dotfiles.toml"),
        "repo = \"someone/Dotfiles\"\n",
    )
    .unwrap();
    let mut runner = Recorder::new(&home.layout.home);
    runner.missing = vec!["source-path"];
    runner.failing = Some("use --global");
    let config = plan::mise_config(&home.layout.home);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let pins = plan::groups(&home.release).unwrap();
    let text: String = pins.groups["core"]
        .mise
        .iter()
        .map(|(tool, pin)| format!("{tool} = \"{pin}\"\n"))
        .collect();
    fs::write(&config, format!("[tools]\n{text}")).unwrap();
    let (result, said) = run(&home, &runner, "n", &["core"]);
    assert_eq!(result, Ok(1), "{said}");
    assert!(
        said.contains("Download your Dotfiles repository?"),
        "{said}"
    );
    assert!(
        !runner
            .calls()
            .iter()
            .any(|call| call.contains("chezmoi init"))
    );
}

#[cfg(unix)]
#[test]
fn a_linked_dotfile_comes_back_as_a_link_and_undo_never_writes_through_a_link() {
    let home = Home::new();
    fs::write(
        home.layout.preset().join("dotfiles.toml"),
        "repo = \"someone/Dotfiles\"\n",
    )
    .unwrap();
    let outside = tempfile::tempdir().unwrap();
    let real = outside.path().join("real-gitconfig");
    fs::write(&real, "kept outside\n").unwrap();
    let linked = home.layout.home.join(".gitconfig");
    std::os::unix::fs::symlink(&real, &linked).unwrap();
    fs::write(home.layout.home.join(".zshrc"), "mine\n").unwrap();
    let mut runner = Recorder::new(&home.layout.home);
    runner.diff = "+x\n".to_string();
    runner.managed = Some(format!(
        "{}\n{}\n",
        linked.display(),
        home.layout.home.join(".zshrc").display()
    ));
    assert_eq!(run(&home, &runner, "y", &["core"]).0, Ok(0));
    fs::remove_file(&linked).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("elsewhere"),
        home.layout.home.join(".zshrc.tmp"),
    )
    .unwrap();
    fs::remove_file(home.layout.home.join(".zshrc")).unwrap();
    std::os::unix::fs::symlink(&real, home.layout.home.join(".zshrc")).unwrap();
    assert_eq!(undo(&home, "y").0, Ok(0));
    assert_eq!(fs::read_link(&linked).unwrap(), real);
    assert_eq!(fs::read_to_string(&real).unwrap(), "kept outside\n");
    let zshrc = home.layout.home.join(".zshrc");
    assert!(
        !fs::symlink_metadata(&zshrc)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(&zshrc).unwrap(), "mine\n");
}
