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
