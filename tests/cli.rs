use std::process::Command;

fn cervello(args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_cervello"))
        .args(args)
        .env_clear()
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

#[test]
fn g6_the_program_refuses_shortened_flags_and_unknown_verbs() {
    assert_eq!(cervello(&["test", "--liv"]).0, Some(2));
    assert_eq!(cervello(&["rollback", "--prot"]).0, Some(2));
    assert_eq!(cervello(&["nothing"]).0, Some(2));
}

#[test]
fn the_program_names_its_version() {
    let (code, text) = cervello(&["--version"]);
    assert_eq!(code, Some(0));
    assert!(text.starts_with("cervello "));
}
