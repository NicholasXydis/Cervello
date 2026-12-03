#![allow(dead_code)]

pub fn broken(valid: &[u8], toml: bool) -> Vec<(&'static str, Vec<u8>)> {
    let half = valid.len() / 2;
    let mut encoding = valid[..half].to_vec();
    encoding.extend_from_slice(&[0xff, 0xfe, 0x00]);
    encoding.extend_from_slice(&valid[half..]);
    let hostile = if toml {
        format!("a = {}", "[".repeat(100_000)).into_bytes()
    } else {
        "[".repeat(100_000).into_bytes()
    };
    vec![
        ("empty", Vec::new()),
        ("cut short", valid[..half].to_vec()),
        ("bad encoding", encoding),
        ("hostile", hostile),
    ]
}

pub fn huge(valid: &[u8], toml: bool) -> Vec<u8> {
    let mut grown = valid.to_vec();
    let filler: &[u8] = if toml {
        b"\n# padding\n"
    } else {
        b"          "
    };
    while grown.len() < 8_000_000 {
        grown.extend_from_slice(filler);
    }
    if toml {
        grown
    } else {
        let mut wrapped = b"          ".repeat(800_000);
        wrapped.extend_from_slice(valid);
        wrapped
    }
}
