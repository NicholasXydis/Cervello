use crate::context::{Context, Event};
use crate::decision::Decision;

pub fn check(event: &Event, ctx: &Context) -> Decision {
    let Some(site) = event.text("url").and_then(host) else {
        return Decision::ask(
            "G16",
            "this address has no plain site name, so reading it needs your yes",
        );
    };
    if ctx.sites.contains(&site) {
        return Decision::allow("G16", format!("{site} is on Cervello's site list"));
    }
    Decision::ask(
        "G16",
        format!("{site} is not on Cervello's site list, so reading it needs your yes"),
    )
}

fn host(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    let server = authority.rsplit('@').next()?;
    let name = server.split(':').next()?;
    let name = name.strip_suffix('.').unwrap_or(name).to_ascii_lowercase();
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || char == '-' || char == '.');
    plain.then_some(name)
}
