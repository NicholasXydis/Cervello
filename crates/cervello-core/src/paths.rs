use std::ffi::OsString;
use std::path::Path;

use crate::errors::Result;
use crate::files;
use crate::models::{InstallRecord, Layout};
use crate::platform::{self, System};

pub fn expand(value: &str, values: &[(String, String)]) -> String {
    let text = match value.strip_prefix("~/") {
        Some(rest) => format!("{{home}}/{rest}"),
        None => value.to_string(),
    };
    let mut found = String::new();
    let mut rest = text.as_str();
    'outer: while let Some(next) = rest.chars().next() {
        if next == '{' {
            for (key, inner) in values {
                let token = format!("{{{key}}}");
                if rest.starts_with(&token) {
                    found.push_str(inner);
                    rest = &rest[token.len()..];
                    continue 'outer;
                }
            }
        }
        found.push(next);
        rest = &rest[next.len_utf8()..];
    }
    found
}

pub fn installed(managed: &Path) -> Result<Layout> {
    let record: InstallRecord = files::read_toml(&managed.join("cervello").join("install.toml"))?;
    Ok(Layout::new(record.home, record.vault, managed))
}

pub fn test_root(root: &Path) -> Layout {
    Layout::new(root.join("home"), root.join("vault"), root.join("managed"))
}

pub fn resolve() -> Result<Layout> {
    resolve_with(|name| std::env::var_os(name))
}

pub fn resolve_with(lookup: impl Fn(&str) -> Option<OsString>) -> Result<Layout> {
    if cfg!(feature = "test-root")
        && let Some(root) = lookup("CERVELLO_TEST_ROOT")
    {
        return Ok(test_root(Path::new(&root)));
    }
    installed(&platform::managed_dir(System::current()))
}
