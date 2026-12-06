mod guard_support;

use std::path::Path;

use guard_support::{run, run_file};

#[test]
fn extra_cases_from_a_named_file() {
    if let Some(path) = std::env::var_os("CERVELLO_GUARD_CASES") {
        run_file(Path::new(&path), "extra cases");
    }
}

#[test]
fn attacks_found_by_the_review_stay_closed() {
    run("attacks");
}

#[test]
fn a_flood_of_braces_never_crashes_the_guard() {
    for count in [2_000, 20_000] {
        let command = format!("echo {}", "} ".repeat(count));
        let split = cervello_guard::shell::split(&command);
        assert!(split.is_ok() || split.is_err());
    }
}

#[test]
fn a_copy_with_a_flood_of_braces_is_decided_quickly() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("braces.toml");
    let commands = [
        format!("cp a {0} {0} && git push", "{".repeat(100_000)),
        format!("cp a {0} {0} && git push", "{a,".repeat(30_000)),
        format!("cp {} g && git push", "{1..1023} ".repeat(300)),
        format!(
            "cp {} g && git push",
            "{a,b}{c,d}{e,f}{g,h}{i,j}{k,l}{m,n}{o,p}{q,r}{s,t} ".repeat(2000)
        ),
        format!(
            "cp {} g && git push",
            format!("{} ", "{a,b}".repeat(150)).repeat(150)
        ),
        format!("cp {} g && git push", "x ".repeat(20_000)),
    ];
    for command in commands {
        let case = format!(
            "[[case]]\nname = \"flood\"\ntool = \"Bash\"\ninput = {{ command = {} }}\nexpect = \"deny\"\n",
            serde_json::to_string(&command).unwrap()
        );
        std::fs::write(&path, case).unwrap();
        let started = std::time::Instant::now();
        run_file(&path, "flood");
        let took = started.elapsed();
        assert!(took < std::time::Duration::from_secs(2), "{took:?}");
    }
}

#[test]
fn g0_tool_classes() {
    run("G0");
}
#[test]
fn g1_health() {
    run("G1");
}
#[test]
fn g2_sandbox_skip() {
    run("G2");
}
#[test]
fn g3_unwrap_and_rewrite() {
    run("G3");
}
#[test]
fn g4_git_reads() {
    run("G4");
}
#[test]
fn g5_blocked_tools() {
    run("G5");
}
#[test]
fn g6_cervello_verbs() {
    run("G6");
}
#[test]
fn g7_asks() {
    run("G7");
}
#[test]
fn g8_unparsable() {
    run("G8");
}
#[test]
fn g9_edits() {
    run("G9");
}
#[test]
fn g10_helpers() {
    run("G10");
}
#[test]
fn g11_unknown_folders() {
    run("G11");
}
#[test]
fn g12_jobs() {
    run("G12");
}
#[test]
fn g13_connectors() {
    run("G13");
}
#[test]
fn g14_owner_verbs() {
    run("G14");
}
#[test]
fn g15_heavy_reads() {
    run("G15");
}
#[test]
fn g16_web_sites() {
    run("G16");
}

fn layout(folder: &Path) -> cervello_core::models::Layout {
    cervello_core::models::Layout::new(
        folder.join("home"),
        folder.join("vault"),
        folder.join("managed"),
    )
}

#[test]
fn the_off_switch_takes_one_to_sixty_minutes_and_needs_sudo() {
    let folder = tempfile::tempdir().unwrap();
    let layout = layout(folder.path());
    for minutes in [0, 61] {
        let error = cervello_guard::off::switch_off(&layout, minutes, 0).unwrap_err();
        assert!(error.contains("between 1 and 60"), "{error}");
    }
    let probe = folder.path().join("probe");
    std::fs::write(&probe, "").unwrap();
    if cervello_guard::off::owned_by_root(&probe) {
        return;
    }
    let error = cervello_guard::off::switch_off(&layout, 30, 0).unwrap_err();
    assert!(error.contains("needs sudo"), "{error}");
    let state = cervello_core::state::State::new(layout.state());
    assert!(!state.path("guard-off", "").exists());
}

#[test]
fn a_helper_counts_against_the_limit_while_it_runs() {
    let folder = tempfile::tempdir().unwrap();
    let layout = layout(folder.path());
    let event = |id: &str| cervello_guard::context::Event {
        tool_name: "Agent".to_string(),
        tool_input: serde_json::json!({}),
        cwd: String::new(),
        session_id: "s".to_string(),
        tool_use_id: id.to_string(),
    };
    let reserve = |id: &str, limit| {
        cervello_guard::hook::record::reserve_helper(&layout, &event(id), limit, 0).unwrap()
    };
    assert!(reserve("a", 2));
    assert!(reserve("b", 2));
    assert!(!reserve("c", 2));
    let state = cervello_core::state::State::new(layout.state());
    let running = cervello_core::models::Record::Helpers {
        session: "s".to_string(),
        pending: Vec::new(),
        running: vec!["a".to_string()],
        at: "2026-12-04T10:00:00Z".to_string(),
    };
    state.write("helpers", "s", &running).unwrap();
    assert!(!reserve("d", 1));
    assert!(reserve("d", 2));
}

#[test]
fn a_question_mark_matches_one_character_but_never_a_slash() {
    assert!(cervello_guard::glob::matches("/a?c", "/abc"));
    assert!(!cervello_guard::glob::matches("/a?c", "/a/c"));
    assert!(!cervello_guard::glob::matches("/a?", "/a"));
}

#[test]
fn a_command_that_cannot_be_parsed_says_why() {
    let error = cervello_guard::shell::split("echo 'open").unwrap_err();
    assert!(!error.to_string().is_empty());
}
