mod module_support;
mod setup_support;

use std::fs;

use cervello::setup::plan;
use module_support::Home;
use setup_support::{Recorder, run, undo};

#[test]
fn the_default_groups_and_on_stacks_are_pinned_in_one_mise_call() {
    let home = Home::new();
    home.add("python");
    let runner = Recorder::new(&home.layout.home);
    let (result, said) = run(&home, &runner, "y", &["core", "terminal"]);
    assert_eq!(result, Ok(0), "{said}");
    let calls = runner.calls();
    let used = calls
        .iter()
        .find(|call| call.starts_with("mise use --global"))
        .unwrap();
    assert!(
        used.contains("ruff@0.17.6") && used.contains("uv@0.13.10"),
        "{used}"
    );
    let core = plan::groups(&home.release).unwrap();
    for (tool, pin) in &core.groups["core"].mise {
        assert!(used.contains(&format!("{tool}@{pin}")), "{tool} {used}");
    }
    assert!(!used.contains("cargo-nextest"), "{used}");
    assert!(said.contains("for the python stack"), "{said}");
    assert!(said.contains("left alone"), "{said}");
}

#[test]
fn a_no_answer_or_a_missing_mise_changes_nothing() {
    let home = Home::new();
    let runner = Recorder::new(&home.layout.home);
    let (result, _) = run(&home, &runner, "n", &["core"]);
    assert_eq!(result, Ok(1));
    assert!(
        !runner
            .calls()
            .iter()
            .any(|call| call.contains("use --global"))
    );
    let mut gone = Recorder::new(&home.layout.home);
    gone.missing = vec!["mise --version"];
    let (result, said) = run(&home, &gone, "y", &["core"]);
    assert_eq!(result, Ok(1));
    assert!(said.contains("mise is not installed"), "{said}");
    assert_eq!(gone.calls(), ["mise --version"]);
}

#[test]
fn tools_already_pinned_are_left_out_and_a_failed_mise_puts_settings_back() {
    let home = Home::new();
    let config = plan::mise_config(&home.layout.home);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let pins = plan::groups(&home.release).unwrap();
    let (tool, pin) = pins.groups["terminal"].mise.iter().next().unwrap();
    let before = format!("[tools]\n{tool} = \"{pin}\"\nother = \"1.0\"\n");
    fs::write(&config, &before).unwrap();
    let mut runner = Recorder::new(&home.layout.home);
    runner.failing = Some("use --global");
    let (result, _) = run(&home, &runner, "y", &["terminal"]);
    assert!(result.unwrap_err().contains("put back"));
    let used = runner
        .calls()
        .into_iter()
        .find(|call| call.contains("use --global"))
        .unwrap();
    assert!(!used.contains(&format!("{tool}@")), "{used}");
    assert_eq!(fs::read_to_string(&config).unwrap(), before);
}

#[test]
fn an_unknown_group_or_two_pins_for_one_tool_stop_before_any_change() {
    let home = Home::new();
    let runner = Recorder::new(&home.layout.home);
    let (result, _) = run(&home, &runner, "y", &["nothing"]);
    assert!(result.unwrap_err().contains("not a setup group"));
    let mine = home.layout.preset().join("stacks/rust");
    fs::create_dir_all(&mine).unwrap();
    let manifest = module_support::GOOD.replace("demo", "rust");
    fs::write(
        mine.join("stack.toml"),
        format!("{manifest}\n[tools.mise]\njust = \"0.0.1\"\n"),
    )
    .unwrap();
    fs::write(mine.join("rules.md"), "# Rust\n").unwrap();
    home.add("rust");
    let (result, _) = run(&home, &runner, "y", &["core"]);
    let error = result.unwrap_err();
    assert!(error.contains("Keep one pin"), "{error}");
    assert!(runner.calls().is_empty());
}

#[test]
fn dotfiles_are_previewed_backed_up_applied_and_undone() {
    let home = Home::new();
    fs::write(
        home.layout.preset().join("dotfiles.toml"),
        "repo = \"github.com/someone/Dotfiles\"\n",
    )
    .unwrap();
    fs::create_dir_all(&home.layout.home).unwrap();
    fs::write(home.layout.home.join(".zshrc"), "mine\n").unwrap();
    let mut runner = Recorder::new(&home.layout.home);
    runner.diff = "+export EDITOR=nvim\n".to_string();
    runner.missing = vec!["source-path"];
    let (result, said) = run(&home, &runner, "y", &["core"]);
    assert_eq!(result, Ok(0), "{said}");
    assert!(said.contains("+export EDITOR=nvim"), "{said}");
    let calls = runner.calls();
    assert!(
        calls.contains(&"mise exec -- chezmoi init github.com/someone/Dotfiles".to_string()),
        "{calls:?}"
    );
    assert!(
        calls.contains(&"mise exec -- chezmoi apply".to_string()),
        "{calls:?}"
    );
    assert_eq!(
        fs::read_to_string(home.layout.home.join(".zshrc")).unwrap(),
        "from dotfiles\n"
    );
    let (result, said) = undo(&home, "y");
    assert_eq!(result, Ok(0), "{said}");
    assert_eq!(
        fs::read_to_string(home.layout.home.join(".zshrc")).unwrap(),
        "mine\n"
    );
    assert!(!plan::mise_config(&home.layout.home).exists());
    assert!(undo(&home, "y").0.is_err());
}

#[test]
fn a_bad_dotfiles_address_and_an_empty_diff_never_apply() {
    let home = Home::new();
    let file = home.layout.preset().join("dotfiles.toml");
    for bad in ["--upload-pack=x", "github.com/a/../b", "a b"] {
        fs::write(&file, format!("repo = \"{bad}\"\n")).unwrap();
        let runner = Recorder::new(&home.layout.home);
        let (result, _) = run(&home, &runner, "y", &["core"]);
        assert!(
            result.unwrap_err().contains("plain repository address"),
            "{bad}"
        );
    }
    fs::write(&file, "repo = \"someone/Dotfiles\"\n").unwrap();
    let runner = Recorder::new(&home.layout.home);
    let (result, said) = run(&home, &runner, "y", &["core"]);
    assert_eq!(result, Ok(0));
    assert!(said.contains("already match"), "{said}");
    assert!(!runner.calls().iter().any(|call| call.contains("apply")));
}

#[test]
fn group_names_come_from_the_command_words() {
    let release = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(plan::chosen(&[], &release).unwrap(), ["core", "terminal"]);
    assert_eq!(
        plan::chosen(&["--groups", "terminal, core"], &release).unwrap(),
        ["terminal", "core"]
    );
    let every = plan::chosen(&["--everything"], &release).unwrap();
    assert!(every.contains(&"core".to_string()));
    assert!(plan::chosen(&["--groups", ","], &release).is_err());
    assert!(plan::chosen(&["--fast"], &release).is_err());
}
