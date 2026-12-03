use std::fs;
use std::path::{Component, Path, PathBuf};

pub fn resolve(raw: &str, cwd: &Path, home: &Path) -> PathBuf {
    let expanded = if raw == "~" {
        home.to_path_buf()
    } else if let Some(rest) = raw.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(raw)
    };
    let absolute = if expanded.is_absolute() {
        expanded
    } else {
        cwd.join(expanded)
    };
    real(&absolute)
}

pub fn real(absolute: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => {
                out.push(name);
                if let Ok(real) = fs::canonicalize(&out) {
                    out = real;
                }
            }
        }
    }
    out
}

pub fn text(path: &Path) -> String {
    plain(&path.to_string_lossy())
}

pub fn plain(raw: &str) -> String {
    let plain = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    };
    plain.replace('\\', "/").to_lowercase()
}

pub fn under(path: &Path, dir: &Path) -> bool {
    let path = text(path);
    let dir = text(dir);
    let dir = dir.trim_end_matches('/');
    path == dir || path.starts_with(&format!("{dir}/"))
}

pub fn relative(path: &Path, dir: &Path) -> Option<String> {
    if !under(path, dir) {
        return None;
    }
    let path = text(path);
    let dir = text(dir);
    Some(
        path[dir.trim_end_matches('/').len()..]
            .trim_start_matches('/')
            .to_string(),
    )
}
