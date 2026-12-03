use std::fs;

use cervello::worker::server;
use cervello_core::models::Layout;

fn layout(machines: &str) -> (tempfile::TempDir, Layout) {
    let folder = tempfile::tempdir().unwrap();
    let base = folder.path().to_path_buf();
    let layout = Layout::new(base.join("home"), base.join("vault"), base.join("managed"));
    fs::create_dir_all(layout.preset()).unwrap();
    fs::write(layout.preset().join("machines.toml"), machines).unwrap();
    (folder, layout)
}

fn checks() -> Vec<String> {
    let guard: toml::Table =
        toml::from_str(&fs::read_to_string("policy/guard.toml").unwrap()).unwrap();
    guard["server"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

const ONE: &str = "[machines.laptop]\nkind = \"computer\"\n[machines.box]\nkind = \"server\"\naddress = \"box.example\"\nuser = \"ops\"\n";

#[test]
fn t1_6_the_server_check_runs_only_a_listed_check_on_the_listed_server() {
    let (_folder, layout) = layout(ONE);
    let argv = server::command(&layout, &checks(), None, "uptime").unwrap();
    assert_eq!(argv[0], "ssh");
    assert!(argv.contains(&"BatchMode=yes".to_string()));
    assert!(argv.iter().any(|item| item.starts_with("ConnectTimeout=")));
    assert_eq!(
        argv[argv.len() - 3..],
        [
            "--".to_string(),
            "ops@box.example".to_string(),
            "uptime".to_string()
        ]
    );
    assert!(server::command(&layout, &checks(), None, "rm -rf /").is_err());
}

#[test]
fn t1_6_the_server_check_needs_a_server_in_the_preset() {
    let (_folder, layout) = layout("[machines.laptop]\nkind = \"computer\"\n");
    let error = server::command(&layout, &checks(), None, "disk").unwrap_err();
    assert!(error.contains("lists no server"), "{error}");
}

#[test]
fn t1_6_several_servers_need_a_name() {
    let two = format!(
        "{ONE}[machines.spare]\nkind = \"server\"\naddress = \"spare.example\"\nuser = \"ops\"\n"
    );
    let (_folder, layout) = layout(&two);
    let error = server::command(&layout, &checks(), None, "disk").unwrap_err();
    assert!(error.contains("box, spare"), "{error}");
    let argv = server::command(&layout, &checks(), Some("spare"), "disk").unwrap();
    assert!(argv.contains(&"ops@spare.example".to_string()));
    assert!(server::command(&layout, &checks(), Some("other"), "disk").is_err());
}

#[test]
fn t1_6_an_address_that_could_pass_options_is_refused() {
    let bad = "[machines.box]\nkind = \"server\"\naddress = \"-oProxyCommand=x\"\nuser = \"ops\"\n";
    let (_folder, layout) = layout(bad);
    assert!(server::command(&layout, &checks(), None, "disk").is_err());
}

#[cfg(unix)]
#[test]
fn f20_a_server_that_never_answers_is_stopped_with_a_plain_message() {
    let started = std::time::Instant::now();
    let error = server::run(
        &["sleep".to_string(), "30".to_string()],
        std::time::Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(error.contains("did not answer within 1 seconds"), "{error}");
}

#[cfg(unix)]
#[test]
fn the_server_check_passes_on_the_exit_code() {
    let argv = ["sh".to_string(), "-c".to_string(), "exit 3".to_string()];
    assert_eq!(server::run(&argv, server::LIMIT).unwrap(), 3);
}

#[test]
fn r16_a_broken_machines_file_names_its_error_and_ipv6_works() {
    let (_broken, broken) = layout("[machines.box\nkind = ");
    let error = server::command(&broken, &checks(), None, "disk").unwrap_err();
    assert!(error.contains("is not valid TOML"), "{error}");
    let six = "[machines.box]\nkind = \"server\"\naddress = \"fd7a:115c::1\"\nuser = \"ops\"\n";
    let (_fine, fine) = layout(six);
    let argv = server::command(&fine, &checks(), None, "disk").unwrap();
    assert!(argv.contains(&"ops@fd7a:115c::1".to_string()));
}
