mod module_support;

use std::fs;

use cervello::modules::{self, detect, manifest, record, sync};
use module_support::{GOOD, Home};

#[test]
fn the_question_shows_an_owner_file_it_would_replace_and_no_keeps_it() {
    let home = Home::new();
    let shared = sync::shared_rules(&home.layout);
    fs::create_dir_all(shared.parent().unwrap()).unwrap();
    fs::write(&shared, "MY OWN RULES\n").unwrap();
    let (result, said) = home.run("n", |layout, release, asked| {
        modules::add(layout, release, "rust", asked)
    });
    assert_eq!(result, Ok(1));
    let preview = said.find("write ~/.agents/AGENTS.md").expect(&said);
    assert!(preview < said.find("Add rust?").unwrap(), "{said}");
    assert_eq!(fs::read_to_string(&shared).unwrap(), "MY OWN RULES\n");
    assert!(!record::path(&home.layout).exists());
}

#[test]
fn a_failed_write_leaves_the_module_list_as_it_was() {
    let home = Home::new();
    let folder = sync::rules_folder(&home.layout);
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(&folder, "a file where the folder goes").unwrap();
    let (result, _) = home.run("y", |layout, release, asked| {
        modules::add(layout, release, "rust", asked)
    });
    assert!(result.is_err());
    assert!(!record::path(&home.layout).exists());
    fs::remove_file(&folder).unwrap();
    home.add("rust");
    assert!(home.sheet("rust").exists());
}

fn plant_broken(home: &Home) {
    let junk = home.layout.preset().join("stacks/junk");
    fs::create_dir_all(&junk).unwrap();
    fs::write(junk.join("stack.toml"), [0xff, 0xfe, 0x00]).unwrap();
}

#[test]
fn a_broken_stack_that_is_off_stops_nothing_else() {
    let home = Home::new();
    plant_broken(&home);
    home.add("rust");
    let shown = modules::list(&home.layout, &home.release, &home.layout.home).unwrap();
    assert!(shown.contains("Broken junk"), "{shown}");
    let (result, _) = home.run("y", |layout, release, asked| {
        modules::add(layout, release, "junk", asked)
    });
    assert!(result.unwrap_err().contains("Fix its manifest"));
    assert_eq!(home.run("y", modules::sync).0, Ok(0));
}

#[test]
fn a_broken_stack_that_is_on_names_the_fix_and_can_be_removed() {
    let home = Home::new();
    home.add("rust");
    let mut list = record::read(&home.layout).unwrap();
    let entry = list.modules["rust"].clone();
    list.modules.insert("junk".to_string(), entry);
    record::write(&home.layout, &list).unwrap();
    plant_broken(&home);
    let (result, _) = home.run("y", modules::sync);
    assert!(result.unwrap_err().contains("cervello remove junk"));
    let (result, said) = home.run("y", |layout, release, asked| {
        modules::remove(layout, release, "junk", asked)
    });
    assert_eq!(result, Ok(0), "{said}");
    assert!(
        !record::read(&home.layout)
            .unwrap()
            .modules
            .contains_key("junk")
    );
}

#[test]
fn a_broken_preset_stack_never_falls_back_to_the_built_in_one() {
    let home = Home::new();
    let mine = home.layout.preset().join("stacks/rust");
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("stack.toml"), "name = 3\n").unwrap();
    let (result, _) = home.run("y", |layout, release, asked| {
        modules::add(layout, release, "rust", asked)
    });
    assert!(result.unwrap_err().contains("Fix its manifest"));
}

#[test]
fn a_huge_folder_never_hides_the_markers_beside_it() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let all = manifest::available(&root, &root.join("no-preset")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let assets = folder.path().join("assets");
    fs::create_dir_all(&assets).unwrap();
    for at in 0..6000 {
        fs::write(assets.join(format!("{at:05}.png")), "").unwrap();
    }
    fs::write(folder.path().join("pyproject.toml"), "").unwrap();
    fs::create_dir_all(folder.path().join("scripts")).unwrap();
    fs::write(folder.path().join("scripts/build.sh"), "").unwrap();
    let names: Vec<String> = detect::found(folder.path(), &all)
        .iter()
        .map(|module| module.manifest.name.clone())
        .collect();
    assert_eq!(names, ["python", "shell"]);
}

#[test]
fn a_tool_name_that_looks_like_an_option_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let module = folder.path().join("demo");
    fs::create_dir_all(&module).unwrap();
    fs::write(
        module.join("stack.toml"),
        format!("{GOOD}\n[tools.mise]\n\"-x\" = \"1.0\"\n"),
    )
    .unwrap();
    fs::write(module.join("rules.md"), "# Demo\n").unwrap();
    assert!(manifest::read(&module, false).is_err());
}

#[test]
fn a_marker_beside_many_files_in_one_folder_is_still_found() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let all = manifest::available(&root, &root.join("no-preset")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    for at in 0..3000 {
        fs::write(folder.path().join(format!("a{at:05}.png")), "").unwrap();
    }
    fs::write(folder.path().join("Cargo.toml"), "").unwrap();
    let names: Vec<String> = detect::found(folder.path(), &all)
        .iter()
        .map(|module| module.manifest.name.clone())
        .collect();
    assert_eq!(names, ["rust"]);
}
