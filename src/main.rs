use std::process::ExitCode;

enum Shown {
    Out,
    Err,
}

fn guard_off(minutes: &str) -> Result<String, String> {
    let minutes: u32 = minutes
        .parse()
        .map_err(|_| "Give the minutes as a whole number, such as 15".to_string())?;
    let layout = cervello_core::paths::resolve().map_err(|error| error.to_string())?;
    cervello_guard::off::switch_off(&layout, minutes, cervello_core::clock::now())
}

fn doctor() -> (u8, String) {
    match cervello_core::paths::resolve() {
        Ok(layout) => cervello::install::doctor::report(&cervello::install::doctor::run(
            &layout,
            |key| std::env::var(key).ok(),
            cervello_core::clock::now(),
        )),
        Err(error) => (
            1,
            format!("cervello doctor cannot find the install, {error}"),
        ),
    }
}

fn verb(words: &[&str]) -> Option<(u8, String, Shown)> {
    let found = match words {
        ["hook"] => (0, cervello::hooks::hook(), Shown::Out),
        ["status-line"] => (0, cervello::hooks::status_line(), Shown::Out),
        ["check", "quote", note, page, quote] => {
            let (code, text) =
                cervello::checks::quotes::command(std::path::Path::new(note), page, quote);
            (code, text, Shown::Out)
        }
        ["server", check] => {
            let (code, text) = match cervello_core::paths::resolve() {
                Ok(layout) => cervello::worker::server::check(&layout, check),
                Err(error) => (
                    1,
                    format!("cervello server cannot find the install, {error}"),
                ),
            };
            (code, text, Shown::Err)
        }
        ["test"] | ["test", "--live"] => {
            let root = std::env::current_dir().unwrap_or_default();
            let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            let today = cervello_core::clock::day(cervello_core::clock::now());
            let (code, text) =
                cervello::checks::status::command(&root, &home, words.len() == 2, &today);
            (code, text, Shown::Err)
        }
        ["doctor"] => {
            let (code, text) = doctor();
            (code, text, Shown::Out)
        }
        ["init"] => {
            let (code, text) = cervello::install::command::init();
            (code, text, Shown::Err)
        }
        ["rollback"] | ["rollback", "--protected"] => {
            let (code, text) = cervello::install::command::rollback(words.len() == 2);
            (code, text, Shown::Err)
        }
        _ => return None,
    };
    Some(found)
}

fn answer(words: &[&str]) -> (u8, String) {
    let result = match words {
        ["--version"] => Ok(format!("cervello {}", env!("CARGO_PKG_VERSION"))),
        ["guard-off", minutes] => guard_off(minutes),
        _ => Err(
            "cervello does not know that command yet, its other verbs arrive in later steps"
                .to_string(),
        ),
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
    let (code, text, shown) = verb(&words).unwrap_or_else(|| {
        let (code, text) = answer(&words);
        (code, text, if code == 0 { Shown::Out } else { Shown::Err })
    });
    if !text.is_empty() {
        match shown {
            Shown::Out => println!("{text}"),
            Shown::Err => eprintln!("{text}"),
        }
    }
    ExitCode::from(code)
}
