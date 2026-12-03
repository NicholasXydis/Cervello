use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--version"] {
        println!("cervello-guard {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    std::panic::set_hook(Box::new(|_| {
        eprintln!("cervello-guard blocked this call, it stopped on an internal error");
        std::process::exit(2);
    }));
    match cervello_guard::hook::run() {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("cervello-guard blocked this call, {error}");
            ExitCode::from(2)
        }
    }
}
