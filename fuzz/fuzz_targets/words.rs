#![no_main]

use cervello_core::lesson_words::{self, Heard, Words};
use libfuzzer_sys::fuzz_target;

fn words() -> Words {
    toml::from_str(include_str!("../../policy/words/en.toml")).unwrap()
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Heard::Lesson(lesson) = lesson_words::heard(text, &words()) {
        assert!(!lesson.is_empty());
        let _ = lesson_words::refused(&lesson, &["examplevalue".to_string()]);
        let _ = lesson_words::category(&lesson);
    }
    let _ = lesson_words::refused(text, &[]);
    let items = cervello_core::options::declarations(include_str!("../../policy/options.toml")).unwrap();
    for item in &items {
        if let Ok(value) = cervello_core::options::parse(item, text) {
            assert!(cervello_core::options::check(item, &value).is_ok());
            let _ = cervello_core::options::looser(item, &item.default, &value);
        }
    }
    let _ = cervello_core::options::declarations(text);
});
