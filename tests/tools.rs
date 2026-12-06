use std::fs;

use cervello::install::tools::{self, Tools};

fn listed() -> Tools {
    toml::from_str(&fs::read_to_string("policy/tools.toml").unwrap()).unwrap()
}

#[test]
fn the_secret_scanner_is_listed_for_every_system_and_chip_with_its_own_file() {
    let tools = listed();
    for platform in ["darwin-arm64", "darwin-x64", "linux-arm64", "linux-x64"] {
        let item = tools::entry_for(&tools, "betterleaks", platform).unwrap();
        assert_eq!(item.platform, platform);
        let name = platform.replace('-', "_");
        assert!(
            item.url
                .ends_with(&format!("betterleaks_1.10.0_{name}.tar.gz")),
            "{}",
            item.url
        );
        assert_eq!(item.sha256.len(), 64);
    }
    for platform in ["windows-arm64", "windows-x64"] {
        let item = tools::entry_for(&tools, "betterleaks", platform).unwrap();
        let name = platform.replace('-', "_");
        assert!(
            item.url
                .ends_with(&format!("betterleaks_1.10.0_{name}.zip")),
            "{}",
            item.url
        );
        assert_eq!(item.sha256.len(), 64);
    }
    let error = tools::entry_for(&tools, "betterleaks", "plan9-mips").unwrap_err();
    assert!(error.contains("not supported yet"), "{error}");
}

#[test]
fn this_system_has_a_name_the_list_uses() {
    let here = tools::here();
    assert!(
        [
            "darwin-arm64",
            "darwin-x64",
            "linux-arm64",
            "linux-x64",
            "windows-x64",
            "windows-arm64"
        ]
        .contains(&here.as_str()),
        "{here}"
    );
}

#[cfg(unix)]
#[test]
fn a_scanner_that_cannot_run_here_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let foreign = dir.path().join("betterleaks");
    fs::write(&foreign, [0xcf, 0xfa, 0xed, 0xfe, 0, 0, 0, 0]).unwrap();
    fs::set_permissions(&foreign, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(tools::starts(&foreign).is_err());
    let fine = dir.path().join("fine");
    fs::write(&fine, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&fine, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(tools::starts(&fine).is_ok());
}

#[test]
fn a_zip_archive_unpacks_like_a_tar_archive() {
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("bundle");
    fs::create_dir_all(&bundle).unwrap();
    fs::write(bundle.join(cervello_core::files::SCANNER), "#!/bin/sh\n").unwrap();
    let archive = dir.path().join("scanner.zip");
    let made = std::process::Command::new("tar")
        .arg("-a")
        .arg("-cf")
        .arg(&archive)
        .arg("-C")
        .arg(&bundle)
        .arg(cervello_core::files::SCANNER)
        .status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let out = dir.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let target = tools::unpack(&archive, cervello_core::files::SCANNER, &out).unwrap();
    assert_eq!(target, out.join(cervello_core::files::SCANNER));
    assert_eq!(fs::read_to_string(target).unwrap(), "#!/bin/sh\n");
}
