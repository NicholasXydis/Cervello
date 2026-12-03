use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(20);

pub trait Probe {
    fn run(&self, program: &str, args: &[&str]) -> Option<(i32, String)>;
    fn read(&self, path: &Path) -> Option<String>;
    fn exists(&self, path: &Path) -> bool;
    fn found(&self, program: &str) -> bool;
}

pub struct Real;

impl Probe for Real {
    fn run(&self, program: &str, args: &[&str]) -> Option<(i32, String)> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut stdout = child.stdout.take()?;
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stdout.read_to_string(&mut text);
            let _ = sender.send(text);
        });
        let started = Instant::now();
        let status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status;
            }
            if started.elapsed() > LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let left = LIMIT
            .saturating_sub(started.elapsed())
            .max(Duration::from_secs(1));
        let text = receiver.recv_timeout(left).ok()?;
        Some((status.code().unwrap_or(1), text))
    }

    fn read(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn found(&self, program: &str) -> bool {
        super::release::which(program).is_some()
    }
}

pub fn free_bytes(probe: &dyn Probe, path: &Path) -> Option<u64> {
    let place = path.to_string_lossy();
    let (code, text) = probe.run("df", &["-k", "-P", &place])?;
    if code != 0 {
        return None;
    }
    let words: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let capacity = words.iter().position(|word| word.ends_with('%'))?;
    let kilobytes: u64 = words.get(capacity.checked_sub(1)?)?.parse().ok()?;
    Some(kilobytes * 1024)
}
