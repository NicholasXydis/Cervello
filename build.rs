use std::fmt::Write;
use std::fs;
use std::path::Path;

const FOLDERS: [&str; 7] = [
    "policy", "presets", "rules", "skills", "agents", "starter", "stacks",
];

fn walk(root: &Path, relative: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        let path = format!("{relative}/{name}");
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(root, &path, found);
        } else {
            found.push(path);
        }
    }
}

fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the package folder");
    let root = Path::new(&root);
    let mut files = Vec::new();
    for folder in FOLDERS {
        println!("cargo:rerun-if-changed={folder}");
        walk(root, folder, &mut files);
    }
    files.sort();
    let mut out = String::from("pub const FILES: &[(&str, &[u8])] = &[\n");
    for file in files {
        let full = root.join(&file);
        writeln!(
            out,
            "    ({file:?}, include_bytes!({:?})),",
            full.to_string_lossy()
        )
        .expect("text");
    }
    out.push_str("];\n");
    let target = std::env::var("OUT_DIR").expect("cargo sets the output folder");
    fs::write(Path::new(&target).join("release_files.rs"), out).expect("the list is written");
}
