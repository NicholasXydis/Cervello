pub fn run() -> &'static str {
    // a line comment
    let text = "a // inside a string";
    /* a block */
    let raw = r#"no // comment "here" either"#;
    let quote = '"';
    let life: &'static str = text;
    /// doc on a statement
    let url = "https://example.com/a";
    let slash = '/';
    life
}
