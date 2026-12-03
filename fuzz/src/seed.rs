use std::fs;
use std::path::{Path, PathBuf};

use toml::Value;

const KEYS: [&str; 5] = ["command", "commands", "file_path", "url", "notebook_path"];

fn strings(key: &str, value: &Value, found: &mut Vec<(String, String)>) {
    match value {
        Value::String(text) if KEYS.contains(&key) => found.push((key.to_string(), text.clone())),
        Value::Table(table) => {
            for (name, item) in table {
                strings(name, item, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                strings(key, item, found);
            }
        }
        _ => {}
    }
}

fn toml_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            toml_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            found.push(path);
        }
    }
}

fn hash(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |state: u64, byte| {
            (state ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

fn write(dir: &Path, bytes: &[u8]) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(format!("{:016x}", hash(bytes))), bytes).unwrap();
}

fn main() {
    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
    let corpus = root.join("fuzz").join("corpus");
    let mut files = Vec::new();
    toml_files(&root.join("tests").join("fixtures"), &mut files);
    toml_files(&root.join("policy"), &mut files);
    let mut cases = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        write(&corpus.join("readers"), text.as_bytes());
        if let Ok(table) = toml::from_str::<toml::Table>(&text) {
            strings("", &Value::Table(table), &mut cases);
        }
    }
    for (key, text) in &cases {
        let pick: u8 = match key.as_str() {
            "command" | "commands" => {
                write(&corpus.join("shell"), text.as_bytes());
                0
            }
            "file_path" => 3,
            "url" => 9,
            _ => 6,
        };
        let mut bytes = vec![pick];
        bytes.extend_from_slice(text.as_bytes());
        write(&corpus.join("guard"), &bytes);
    }
    println!("{} seeds from {} files", cases.len(), files.len());
}
