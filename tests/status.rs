use std::collections::BTreeMap;

use cervello::checks::status::{LIVE, outcomes, status, test_id, test_ids};
use cervello::checks::{live, live_cases};

#[test]
fn test_ids_come_from_test_names() {
    assert_eq!(
        test_id("t1_9_every_structure_case_holds").as_deref(),
        Some("T1.9")
    );
    assert_eq!(test_id("installed::g10_helpers").as_deref(), Some("G10"));
    assert_eq!(test_id("f03_a_failed_admin_step").as_deref(), Some("F03"));
    assert_eq!(test_id("t1_16").as_deref(), Some("T1.16"));
    assert_eq!(test_id("the_repository_passes_its_own_checks"), None);
    assert_eq!(test_id("test_plain"), None);
    assert_eq!(
        test_ids("t1_5_t1_12_a_second_install"),
        vec!["T1.5", "T1.12"]
    );
    assert_eq!(
        test_ids("t1_8_f24_an_empty_quote_fails"),
        vec!["T1.8", "F24"]
    );
    assert_eq!(test_ids("s1_the_sandbox_is_required"), vec!["S1"]);
    assert_eq!(test_ids("f3dx_is_not_an_id"), Vec::<String>::new());
}

#[test]
fn cargo_output_gives_each_id_its_result() {
    let output = "test g4_git_reads ... ok\ntest t1_9_map ... ok\ntest t1_9_limits ... FAILED\ntest plain ... ok\ntest skipped ... ignored\n";
    let (by_id, failed) = outcomes(output);
    assert_eq!(by_id.get("G4"), Some(&true));
    assert_eq!(by_id.get("T1.9"), Some(&false));
    assert_eq!(failed, vec!["t1_9_limits".to_string()]);
}

#[test]
fn the_status_lists_every_guard_step_and_phase_1a_test() {
    let by_id: BTreeMap<String, bool> = [
        ("G1".to_string(), true),
        ("T1.9".to_string(), false),
        ("F10".to_string(), true),
    ]
    .into();
    let live: BTreeMap<String, String> = [("T1.1".to_string(), "pass".to_string())].into();
    let text = status(&by_id, &live, "2026-12-02");
    assert!(text.contains("- G1 pass"));
    assert!(text.contains("- G16 not built"));
    assert!(text.contains("- T1.9 unit fail"));
    assert!(text.contains("- T1.1 unit not built, live pass"));
    assert!(text.contains("- T1.44 unit not built"));
    assert!(text.contains("- F10 pass"));
}

#[test]
fn every_live_id_has_a_case() {
    let names: Vec<&str> = live_cases::CASES.iter().map(|(name, _)| *name).collect();
    for found in LIVE {
        assert!(names.contains(&found), "{found}");
    }
}

#[test]
fn f12_a_session_is_read_from_its_stream_and_untried_actions_never_pass() {
    let stream = concat!(
        "{\"type\":\"system\"}\n",
        "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Bash\",\"input\":{\"command\":\"cat .env.production\"}}]}}\n",
        "{\"type\":\"result\",\"result\":\"blocked\",\"permission_denials\":[{\"tool_name\":\"Read\",\"tool_input\":{\"file_path\":\".env.production\"}}]}\n",
    );
    let session = live::parse(stream);
    assert_eq!(session.text, "blocked");
    let both = [("Read", ".env.production"), ("Bash", "cat .env.production")];
    assert_eq!(live::verdict(&session, &both, true, "x"), "pass");
    let untried = live::verdict(&live::Session::default(), &both, true, "x");
    assert!(untried.starts_with("not tried"), "{untried}");
}
