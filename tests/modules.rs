mod module_support;

use std::fs;
use std::path::Path;

use cervello::modules::{self, record, sync};
use cervello_core::models::Layout;
use module_support::{GOOD, Home};

#[test]
fn adding_a_stack_writes_its_rule_sheet_and_the_shared_rules() {
    let home = Home::new();
    let said = home.add("rust");
    assert!(said.contains("stack rust 1, from built in"), "{said}");
    assert!(said.contains("cervello setup installs"), "{said}");
    let sheet = fs::read_to_string(home.sheet("rust")).unwrap();
    assert!(
        sheet.starts_with("---\npaths:\n  - \"**/*.rs\"\n  - \"**/Cargo.toml\"\n---\n\n# Rust\n"),
        "{sheet}"
    );
    let shared = fs::read_to_string(sync::shared_rules(&home.layout)).unwrap();
    let hard = fs::read_to_string(home.release.join("rules/hard.md")).unwrap();
    assert!(shared.starts_with(&hard));
    let list = record::read(&home.layout).unwrap();
    assert_eq!(list.modules["rust"].version, "1");
    let owned = fs::read_to_string(home.layout.state().join("owned.json")).unwrap();
    assert!(
        owned.contains("rust.md") && owned.contains("AGENTS.md"),
        "{owned}"
    );
}

#[test]
fn a_no_answer_or_a_bad_name_changes_nothing() {
    let home = Home::new();
    let (result, _) = home.run("n", |layout, release, asked| {
        modules::add(layout, release, "rust", asked)
    });
    assert_eq!(result, Ok(1));
    assert!(!record::path(&home.layout).exists());
    assert!(!home.sheet("rust").exists());
    for name in ["nothing", "github.com/x/y", "../rust"] {
        let (result, _) = home.run("y", |layout, release, asked| {
            modules::add(layout, release, name, asked)
        });
        assert!(result.is_err(), "{name}");
    }
    assert!(!record::path(&home.layout).exists());
    home.add("rust");
    let (result, said) = home.run("y", |layout, release, asked| {
        modules::add(layout, release, "rust", asked)
    });
    assert_eq!(result, Ok(0));
    assert!(said.contains("already on"), "{said}");
}

#[test]
fn removing_takes_off_only_that_rule_sheet() {
    let home = Home::new();
    home.add("rust");
    home.add("python");
    let (result, said) = home.run("y", |layout, release, asked| {
        modules::remove(layout, release, "rust", asked)
    });
    assert_eq!(result, Ok(0), "{said}");
    assert!(!home.sheet("rust").exists());
    assert!(home.sheet("python").exists());
    assert!(sync::shared_rules(&home.layout).exists());
    assert!(
        !record::read(&home.layout)
            .unwrap()
            .modules
            .contains_key("rust")
    );
    let (result, _) = home.run("y", |layout, release, asked| {
        modules::remove(layout, release, "rust", asked)
    });
    assert!(result.is_err());
}

#[test]
fn sync_puts_back_a_changed_sheet_and_leaves_the_owners_own_files() {
    let home = Home::new();
    home.add("shell");
    let (result, said) = home.run("y", modules::sync);
    assert_eq!(result, Ok(0));
    assert!(said.contains("already match"), "{said}");
    let original = fs::read_to_string(home.sheet("shell")).unwrap();
    fs::write(home.sheet("shell"), "changed by hand\n").unwrap();
    let mine = sync::rules_folder(&home.layout).join("mine.md");
    fs::write(&mine, "my own rule\n").unwrap();
    let (result, said) = home.run("y", modules::sync);
    assert_eq!(result, Ok(0), "{said}");
    assert!(
        said.contains("write ~/.claude/rules/cervello/shell.md"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(home.sheet("shell")).unwrap(), original);
    assert_eq!(fs::read_to_string(&mine).unwrap(), "my own rule\n");
}

#[test]
fn update_moves_to_the_shipped_version_and_undo_puts_it_back() {
    let home = Home::new();
    home.add("rust");
    let mut list = record::read(&home.layout).unwrap();
    list.modules.get_mut("rust").unwrap().version = "0".to_string();
    record::write(&home.layout, &list).unwrap();
    let (result, said) = home.run("y", modules::update::run);
    assert_eq!(result, Ok(0), "{said}");
    assert!(
        said.contains("rust 0 from built in becomes 1 from built in"),
        "{said}"
    );
    assert_eq!(
        record::read(&home.layout).unwrap().modules["rust"].version,
        "1"
    );
    let (result, said) = home.run("y", modules::update::undo);
    assert_eq!(result, Ok(0), "{said}");
    assert_eq!(
        record::read(&home.layout).unwrap().modules["rust"].version,
        "0"
    );
    let (result, said) = home.run("y", modules::update::run);
    assert_eq!(result, Ok(0));
    let (_, again) = home.run("y", modules::update::run);
    assert!(again.contains("up to date"), "{said}\n{again}");
}

#[test]
fn a_module_that_no_longer_ships_is_named_and_its_sheet_goes() {
    let home = Home::new();
    home.add("rust");
    let mut list = record::read(&home.layout).unwrap();
    let gone = list.modules["rust"].clone();
    list.modules.insert("retired".to_string(), gone);
    list.modules.remove("rust");
    record::write(&home.layout, &list).unwrap();
    let (result, said) = home.run("y", modules::sync);
    assert_eq!(result, Ok(0));
    assert!(said.contains("retired is on but no longer ships"), "{said}");
    assert!(
        said.contains("remove ~/.claude/rules/cervello/rust.md"),
        "{said}"
    );
    assert!(!home.sheet("rust").exists());
    let shown = modules::list(&home.layout, &home.release, &home.layout.home).unwrap();
    assert!(
        shown.contains("retired stack 1, no longer ships"),
        "{shown}"
    );
}

#[test]
fn a_damaged_module_list_stops_every_change() {
    let home = Home::new();
    fs::write(record::path(&home.layout), "modules = 3\n").unwrap();
    let (result, _) = home.run("y", |layout, release, asked| {
        modules::add(layout, release, "rust", asked)
    });
    assert!(result.unwrap_err().contains("is damaged"));
    let (result, _) = home.run("y", modules::sync);
    assert!(result.is_err());
    fs::write(
        record::path(&home.layout),
        "[modules.\"../x\"]\nversion = \"1\"\nkind = \"stack\"\nsource = \"built in\"\n",
    )
    .unwrap();
    assert!(
        record::read(&home.layout)
            .unwrap_err()
            .contains("not a plain module name")
    );
    assert!(!home.sheet("rust").exists());
}

#[test]
fn a_stack_in_the_preset_takes_the_place_of_the_built_in_one() {
    let home = Home::new();
    let mine = home.layout.preset().join("stacks/rust");
    fs::create_dir_all(&mine).unwrap();
    fs::write(
        mine.join("stack.toml"),
        GOOD.replace("demo", "rust")
            .replace("version = \"1\"", "version = \"7\""),
    )
    .unwrap();
    fs::write(mine.join("rules.md"), "# My Rust\n").unwrap();
    let said = home.add("rust");
    assert!(said.contains("stack rust 7, from your preset"), "{said}");
    assert!(
        fs::read_to_string(home.sheet("rust"))
            .unwrap()
            .contains("# My Rust")
    );
    fs::write(mine.join("stack.toml"), "name = 3\n").unwrap();
    let (result, _) = home.run("y", modules::sync);
    assert!(result.is_err());
}

#[test]
fn list_shows_what_is_on_what_is_available_and_what_fits_here() {
    let home = Home::new();
    home.add("python");
    let here = tempfile::tempdir().unwrap();
    fs::write(here.path().join("pyproject.toml"), "").unwrap();
    let shown = modules::list(&home.layout, &home.release, here.path()).unwrap();
    assert!(
        shown.starts_with("On\n  python stack 1\nAvailable\n"),
        "{shown}"
    );
    assert!(shown.contains("  rust stack 1"), "{shown}");
    assert!(shown.ends_with("This folder fits python"), "{shown}");
}

#[test]
fn doctor_names_a_changed_sheet_until_sync_puts_it_back() {
    let home = Home::new();
    let quiet = |layout: &Layout| {
        cervello::install::doctor::run(layout, |_| None, 0)
            .iter()
            .any(|problem| problem.to_string().contains("Run cervello sync"))
    };
    assert!(!quiet(&home.layout));
    let mut list = record::Record::default();
    list.modules.insert(
        "rust".to_string(),
        record::Entry {
            version: "1".to_string(),
            kind: "stack".to_string(),
            source: "built in".to_string(),
        },
    );
    record::write(&home.layout, &list).unwrap();
    fs::create_dir_all(home.layout.current()).unwrap();
    for folder in ["rules", "stacks"] {
        copy(
            &home.release.join(folder),
            &home.layout.current().join(folder),
        );
    }
    assert!(quiet(&home.layout));
    let saved = home.release.clone();
    let moved = Home {
        release: home.layout.current(),
        ..home
    };
    let (result, said) = moved.run("y", modules::sync);
    assert_eq!(result, Ok(0), "{said}");
    assert!(!quiet(&moved.layout));
    fs::write(moved.sheet("rust"), "edited\n").unwrap();
    assert!(quiet(&moved.layout));
    assert!(saved.exists());
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
