use std::process::ExitCode;

fn guard_off(minutes: &str) -> Result<String, String> {
    let minutes: u32 = minutes
        .parse()
        .map_err(|_| "Give the minutes as a whole number, such as 15".to_string())?;
    let layout = cervello_core::paths::resolve().map_err(|error| error.to_string())?;
    cervello_guard::off::switch_off(&layout, minutes, cervello_core::clock::now())
}

fn answer(args: &[String]) -> (u8, String) {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        ["--version"] => Ok(format!("cervello {}", env!("CARGO_PKG_VERSION"))),
        ["guard-off", minutes] => guard_off(minutes),
        _ => Err("cervello answers only --version and guard-off until its other verbs arrive in later port steps".to_string()),
    };
    match result {
        Ok(text) => (0, text),
        Err(text) => (
            if words.first() == Some(&"guard-off") {
                1
            } else {
                2
            },
            text,
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if words == ["hook"] {
        let text = cervello::hooks::hook();
        if !text.is_empty() {
            println!("{text}");
        }
        return ExitCode::SUCCESS;
    }
    if let ["check", "quote", note, page, quote] = words.as_slice() {
        let (code, message) =
            cervello::checks::quotes::command(std::path::Path::new(note), page, quote);
        if !message.is_empty() {
            println!("{message}");
        }
        return ExitCode::from(code);
    }
    if words == ["status-line"] {
        println!("{}", cervello::hooks::status_line());
        return ExitCode::SUCCESS;
    }
    let (code, text) = answer(&args);
    if code == 0 {
        println!("{text}");
    } else {
        eprintln!("{text}");
    }
    ExitCode::from(code)
}
