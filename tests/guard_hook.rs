#![cfg(feature = "test-root")]

mod hook_support;

use hook_support::call;

#[test]
fn t1_3_a_guard_with_no_install_blocks_every_call() {
    let empty = tempfile::tempdir().unwrap();
    let output = call(
        Some(empty.path()),
        r#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#,
    );
    assert_eq!(output.status.code(), Some(2));
}

#[cfg(unix)]
mod installed {
    use std::fs;

    use serde_json::json;

    use super::call;
    use super::hook_support::{answer, decisions, event, install};

    #[test]
    fn a_denied_call_prints_the_reason_and_is_logged() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let found = answer(&call(
            Some(root.path()),
            &event(root.path(), "Bash", json!({"command": "git push"}), "s"),
        ));
        assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(decisions(root.path()).contains("\"step\":\"G4\""));
    }

    #[test]
    fn a_passing_call_prints_nothing() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let output = call(
            Some(root.path()),
            &event(root.path(), "Bash", json!({"command": "ls -la"}), "s"),
        );
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty());
    }

    #[test]
    fn a_command_injected_by_a_skill_is_checked_like_a_tool_call() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let skill = |command: &str| {
            let mut sent: serde_json::Value = serde_json::from_str(&event(
                root.path(),
                "Bash",
                json!({"command": command}),
                "s",
            ))
            .unwrap();
            sent["hook_event_name"] = json!("PreSkillShellCommand");
            sent["command_name"] = json!("planted");
            sent["command_source"] = json!("projectSettings");
            sent["invoked_by"] = json!("claude");
            call(Some(root.path()), &sent.to_string())
        };
        let refused = answer(&skill("git push origin main"));
        assert_eq!(refused["hookSpecificOutput"]["permissionDecision"], "deny");
        let fine = skill("git status");
        assert_eq!(fine.status.code(), Some(0));
        assert!(fine.stdout.is_empty());
    }

    #[test]
    fn t1_25_cervello_is_rewritten_to_the_installed_program() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let found = answer(&call(
            Some(root.path()),
            &event(
                root.path(),
                "Bash",
                json!({"command": "cervello doctor", "description": "check"}),
                "s",
            ),
        ));
        let updated = &found["hookSpecificOutput"]["updatedInput"];
        let program = root
            .path()
            .join("home/.cervello/releases/current/bin/cervello");
        assert_eq!(updated["command"], format!("{} doctor", program.display()));
        assert_eq!(updated["description"], "check");
        assert!(
            found["hookSpecificOutput"]
                .get("permissionDecision")
                .is_none()
        );
    }

    #[test]
    fn a_session_with_no_health_record_is_refused() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let found = answer(&call(
            Some(root.path()),
            &event(root.path(), "Bash", json!({"command": "ls"}), "other"),
        ));
        assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
    }

    #[test]
    fn a_fourth_helper_is_refused_by_the_shared_count() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let helper = json!({"subagent_type": "cervello:helper", "model": "sonnet", "prompt": "x"});
        for _ in 0..3 {
            let output = call(
                Some(root.path()),
                &event(root.path(), "Agent", helper.clone(), "s"),
            );
            assert!(
                output.stdout.is_empty(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
        }
        let found = answer(&call(
            Some(root.path()),
            &event(root.path(), "Agent", helper, "s"),
        ));
        assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
    }

    #[test]
    fn running_helpers_with_none_pending_still_leave_room() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let folder = root.path().join("home/.cervello/state/helpers");
        fs::create_dir_all(&folder).unwrap();
        let record = json!({"kind": "helpers", "session": "s", "pending": [], "running": ["a", "b"], "at": "2026-12-05T10:00:00Z"});
        fs::write(folder.join("s.json"), record.to_string()).unwrap();
        let helper = json!({"subagent_type": "cervello:helper", "model": "sonnet", "prompt": "x"});
        let output = call(Some(root.path()), &event(root.path(), "Agent", helper, "s"));
        assert_eq!(output.status.code(), Some(0));
        assert!(
            output.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    #[test]
    fn a_broken_helper_record_refuses_new_helpers() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let folder = root.path().join("home/.cervello/state/helpers");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("s.json"), "{broken").unwrap();
        let helper = json!({"subagent_type": "cervello:helper", "model": "sonnet", "prompt": "x"});
        let found = answer(&call(
            Some(root.path()),
            &event(root.path(), "Agent", helper, "s"),
        ));
        assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
    }

    #[test]
    fn t1_4_a_guard_off_record_not_owned_by_root_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let off = json!({"kind": "guard-off", "until": "2999-01-01T00:00:00Z", "minutes": 60, "at": "2026-11-30T10:00:00Z"});
        fs::create_dir_all(root.path().join("home/.cervello/state/guard-off")).unwrap();
        fs::write(
            root.path().join("home/.cervello/state/guard-off/none.json"),
            off.to_string(),
        )
        .unwrap();
        let found = answer(&call(
            Some(root.path()),
            &event(root.path(), "Bash", json!({"command": "git push"}), "s"),
        ));
        assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
    }

    #[test]
    fn a_secret_in_an_edit_is_refused_and_masked_in_the_log() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        let file = root.path().join("home/proj/app.py");
        let found = answer(&call(
            Some(root.path()),
            &event(
                root.path(),
                "Write",
                json!({"file_path": file, "content": "key = 'LEAK-CANARY'"}),
                "s",
            ),
        ));
        assert_eq!(found["hookSpecificOutput"]["permissionDecision"], "deny");
        let log = decisions(root.path());
        assert!(
            log.contains("<masked>") && !log.contains("LEAK-CANARY"),
            "{log}"
        );
        assert!(log.contains("\"step\":\"G9\""), "{log}");
    }

    #[test]
    fn a_secret_in_a_rewritten_command_is_masked_in_every_field() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        call(
            Some(root.path()),
            &event(
                root.path(),
                "Bash",
                json!({"command": "cervello doctor && export TOKEN=LEAK-CANARY"}),
                "s",
            ),
        );
        let log = decisions(root.path());
        assert!(!log.is_empty() && !log.contains("LEAK-CANARY"), "{log}");
    }

    #[test]
    fn t1_3_a_missing_policy_file_blocks() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        fs::remove_file(root.path().join("managed/cervello/policy/guard.toml")).unwrap();
        let output = call(
            Some(root.path()),
            &event(root.path(), "Read", json!({"file_path": "/tmp/x"}), "s"),
        );
        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn broken_input_blocks() {
        let root = tempfile::tempdir().unwrap();
        install(root.path());
        assert_eq!(call(Some(root.path()), "{not json").status.code(), Some(2));
    }
}
