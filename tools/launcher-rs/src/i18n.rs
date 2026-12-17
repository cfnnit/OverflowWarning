//! UI language: Korean or English. Every user-visible string goes through `tr!(ko, en)` (a
//! `&'static str`) or `trf!(ko, en, args…)` (a formatted `String`); both pick the language that
//! is current at the moment of the call, so a switch applies on the next frame. Log lines and
//! messages already produced stay in the language they were made in.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// True when the UI is in English.
pub fn en() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// The setting in launcher.json (`Language`: "auto" / "ko" / "en").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    /// Korean when the Windows display language is Korean, else English.
    #[default]
    Auto,
    Ko,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "" => Some(Lang::Auto),
            "ko" | "kor" | "korean" => Some(Lang::Ko),
            "en" | "eng" | "english" => Some(Lang::En),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Lang::Auto => "auto",
            Lang::Ko => "ko",
            Lang::En => "en",
        }
    }

    /// Whether this choice means English on this PC.
    pub fn is_english(self) -> bool {
        match self {
            Lang::Auto => !system_is_korean(),
            Lang::Ko => false,
            Lang::En => true,
        }
    }
}

impl Serialize for Lang {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.key())
    }
}

/// Lenient: any value that is not a known language string (wrong type, unknown code) means auto,
/// so a hand-edited file never makes the other settings fall back to their defaults.
impl<'de> Deserialize<'de> for Lang {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Lang, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(v.as_str().and_then(Lang::parse).unwrap_or_default())
    }
}

/// Windows display language is Korean (primary language id LANG_KOREAN = 0x12).
pub fn system_is_korean() -> bool {
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
    let id = unsafe { GetUserDefaultUILanguage() };
    id & 0x3ff == 0x12
}

/// Makes `lang` the current UI language.
pub fn apply(lang: Lang) {
    ENGLISH.store(lang.is_english(), Ordering::Relaxed);
}

/// `--lang ko|en|auto` on the command line (review renders and the elevated helper).
pub fn from_args(args: &[String]) -> Option<Lang> {
    let i = args.iter().position(|a| a == "--lang")?;
    args.get(i + 1).and_then(|s| Lang::parse(s))
}

/// The current language as a `--lang` value (passed on to the elevated helper).
pub fn current_key() -> &'static str {
    if en() { "en" } else { "ko" }
}

/// `tr!("한국어", "English")` -> `&'static str` in the current language.
macro_rules! tr {
    ($ko:literal, $en:literal $(,)?) => {{
        const _: () = assert!(!$ko.is_empty() && !$en.is_empty(), "tr!: both languages are required");
        if $crate::i18n::en() { $en } else { $ko }
    }};
}

/// `trf!("{n}개", "{n} files", n = …)` -> `String` (format! in the current language). Named and
/// inline arguments work as in `format!`.
macro_rules! trf {
    ($ko:literal, $en:literal $(, $($arg:tt)*)?) => {{
        const _: () = assert!(!$ko.is_empty() && !$en.is_empty(), "trf!: both languages are required");
        if $crate::i18n::en() { format!($en $(, $($arg)*)?) } else { format!($ko $(, $($arg)*)?) }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_setting_round_trip() {
        assert_eq!(serde_json::to_string(&Lang::En).unwrap(), "\"en\"");
        for (text, want) in [("\"ko\"", Lang::Ko), ("\"EN\"", Lang::En), ("\"auto\"", Lang::Auto), ("\"fr\"", Lang::Auto), ("3", Lang::Auto)] {
            assert_eq!(serde_json::from_str::<Lang>(text).unwrap(), want, "{text}");
        }
    }

    #[test]
    fn macros_pick_the_language() {
        let n = 3;
        ENGLISH.store(true, Ordering::Relaxed);
        assert_eq!(tr!("예", "Yes"), "Yes");
        assert_eq!(trf!("{n}개 / {}", "{n} files / {}", "x"), "3 files / x");
        ENGLISH.store(false, Ordering::Relaxed);
        assert_eq!(tr!("예", "Yes"), "예");
        assert_eq!(trf!("{n}개 / {}", "{n} files / {}", "x"), "3개 / x");
    }

    // ---------------------------------------------------------------- source scan

    const SOURCES: [(&str, &str); 11] = [
        ("app.rs", include_str!("app.rs")),
        ("i18n.rs", include_str!("i18n.rs")),
        ("ini.rs", include_str!("ini.rs")),
        ("main.rs", include_str!("main.rs")),
        ("paths.rs", include_str!("paths.rs")),
        ("proc.rs", include_str!("proc.rs")),
        ("settings.rs", include_str!("settings.rs")),
        ("setup.rs", include_str!("setup.rs")),
        ("theme.rs", include_str!("theme.rs")),
        ("update.rs", include_str!("update.rs")),
        ("wsa.rs", include_str!("wsa.rs")),
    ];

    fn hangul(s: &str) -> bool {
        s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c))
    }

    /// One `tr!` / `trf!` call: its string literals in order.
    struct Call {
        line: usize,
        literals: Vec<String>,
    }

    /// The part of a file after its first `#[cfg(test)]` holds only test modules: every line
    /// that starts at column 0 opens or closes such a module (or is a comment / blank).
    fn tail_is_only_test_modules(tail: &str) -> Result<(), String> {
        for (k, l) in tail.lines().enumerate() {
            let top = l.chars().next().is_some_and(|c| !c.is_whitespace());
            let ok = ["#[cfg(test)]", "mod ", "}", "//"].iter().any(|p| l.starts_with(p));
            if top && !ok {
                return Err(format!("line {} after #[cfg(test)] is not in a test module: {l}", k + 1));
            }
        }
        Ok(())
    }

    /// Minimal Rust lexer: returns (tr calls, Hangul string literals that are not the text of a
    /// tr call, with their line). A literal is a text only when it sits directly in the call's
    /// parentheses; a Korean literal nested deeper (e.g. in a format argument) counts as loose
    /// unless it is itself a text of a nested tr!/trf!. Comments and `#[cfg(test)]` modules
    /// (always at the end of a file here, see `tail_is_only_test_modules`) are skipped.
    fn scan(src: &str) -> (Vec<Call>, Vec<(usize, String)>) {
        let src = match src.find("#[cfg(test)]") {
            Some(i) => &src[..i],
            None => src,
        };
        let b: Vec<char> = src.chars().collect();
        let (mut calls, mut loose): (Vec<Call>, Vec<(usize, String)>) = (Vec::new(), Vec::new());
        let mut i = 0;
        let mut line = 1;
        // bracket depth, and the open tr!/trf! calls (index into `calls`, depth of their
        // parentheses), innermost last
        let mut depth: i32 = 0;
        let mut open: Vec<(usize, i32)> = Vec::new();
        while i < b.len() {
            let c = b[i];
            if c == '\n' {
                line += 1;
                i += 1;
            } else if c == '/' && b.get(i + 1) == Some(&'/') {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            } else if c == '/' && b.get(i + 1) == Some(&'*') {
                i += 2;
                while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                    if b[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i += 2;
            } else if c == '"' || (c == 'r' && matches!(b.get(i + 1), Some('"') | Some('#')) && (i == 0 || !b[i - 1].is_alphanumeric())) {
                // string literal (normal or raw)
                let start_line = line;
                let mut s = String::new();
                if c == 'r' {
                    let mut j = i + 1;
                    let mut hashes = 0;
                    while b.get(j) == Some(&'#') {
                        hashes += 1;
                        j += 1;
                    }
                    if b.get(j) != Some(&'"') {
                        i += 1;
                        continue;
                    }
                    j += 1;
                    loop {
                        if j >= b.len() {
                            break;
                        }
                        if b[j] == '"' && (0..hashes).all(|k| b.get(j + 1 + k) == Some(&'#')) {
                            j += 1 + hashes;
                            break;
                        }
                        if b[j] == '\n' {
                            line += 1;
                        }
                        s.push(b[j]);
                        j += 1;
                    }
                    i = j;
                } else {
                    let mut j = i + 1;
                    while j < b.len() && b[j] != '"' {
                        if b[j] == '\\' {
                            j += 1;
                        }
                        if j < b.len() {
                            if b[j] == '\n' {
                                line += 1;
                            }
                            s.push(b[j]);
                        }
                        j += 1;
                    }
                    i = j + 1;
                }
                match open.last() {
                    Some(&(k, d)) if d == depth => calls[k].literals.push(s),
                    _ => {
                        if hangul(&s) {
                            loose.push((start_line, s));
                        }
                    }
                }
            } else if c == '\'' {
                // char literal or lifetime
                if b.get(i + 1) == Some(&'\\') {
                    let mut j = i + 2;
                    while j < b.len() && b[j] != '\'' {
                        j += 1;
                    }
                    i = j + 1;
                } else if b.get(i + 2) == Some(&'\'') {
                    i += 3;
                } else {
                    i += 1;
                }
            } else {
                let at = |w: &str| w.chars().enumerate().all(|(k, ch)| b.get(i + k) == Some(&ch));
                let word_start = i == 0 || !(b[i - 1].is_alphanumeric() || b[i - 1] == '_');
                if word_start && (at("tr!(") || at("trf!(")) {
                    let skip = if at("tr!(") { 4 } else { 5 };
                    depth += 1;
                    open.push((calls.len(), depth));
                    calls.push(Call { line, literals: Vec::new() });
                    i += skip;
                    continue;
                }
                if c == '(' || c == '[' || c == '{' {
                    depth += 1;
                } else if c == ')' || c == ']' || c == '}' {
                    if open.last().is_some_and(|&(_, d)| d == depth) {
                        open.pop();
                    }
                    depth -= 1;
                }
                i += 1;
            }
        }
        (calls, loose)
    }

    /// Every tr!/trf! call has a Korean and an English text, both non-empty, and the English one
    /// has no Hangul; no Korean string literal is left outside tr!/trf! (so nothing shows Korean
    /// in the English UI).
    /// Korean literals that are meant to show in both languages.
    const BOTH: [&str; 2] = [
        "언어 · Language", // heading of the language choice
        "한국어",          // the language's own name in the choice
    ];

    #[test]
    fn every_string_has_both_languages() {
        let mut problems = Vec::new();
        let mut total = 0;
        for (file, src) in SOURCES {
            if let Some(cut) = src.find("#[cfg(test)]") {
                if let Err(e) = tail_is_only_test_modules(&src[cut..]) {
                    problems.push(format!("{file}: {e}"));
                }
            }
            let (calls, loose) = scan(src);
            for c in &calls {
                if file == "i18n.rs" {
                    continue; // the macro definitions and doc examples
                }
                total += 1;
                if c.literals.len() < 2 {
                    problems.push(format!("{file}:{}: tr!/trf! without two string literals", c.line));
                    continue;
                }
                let (ko, en) = (&c.literals[0], &c.literals[1]);
                if ko.trim().is_empty() || en.trim().is_empty() {
                    problems.push(format!("{file}:{}: empty text", c.line));
                }
                if hangul(en) {
                    problems.push(format!("{file}:{}: Hangul in the English text: {en}", c.line));
                }
            }
            for (line, s) in loose.into_iter().filter(|(_, s)| !BOTH.contains(&s.as_str())) {
                problems.push(format!("{file}:{line}: Korean text outside tr!/trf!: {s}"));
            }
        }
        assert!(total > 200, "only {total} tr!/trf! calls found: the scanner is broken");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// Quoted names in README-English.md (the guide in the zip) that are not launcher texts:
    /// WSA-Next, Windows, Android and Google Play wording, and project names.
    const GUIDE_NOT_LAUNCHER: [&str; 16] = [
        "0 apps found",
        "Android Files",
        "Android Settings",
        "Developer Mode",
        "Overflow Warning",
        "Oww",
        "Register this PC with Google Play",
        "Update app",
        "Updating Google Play for you … Couldn't finish the update",
        "Virtual Machine Platform",
        "WSA-Next original",
        "cmd",
        "new uncertified device",
        "sign-in from a new Android device",
        "uncertified device",
        "언어 · Language",
    ];

    /// Every button / option name the English guide quotes is an English text of the launcher, so
    /// the guide does not send users looking for labels that do not exist.
    #[test]
    fn english_guide_quotes_real_labels() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README-English.md");
        let guide = std::fs::read_to_string(&path).expect("README-English.md is missing");
        let mut english = std::collections::HashSet::new();
        for (_, src) in SOURCES {
            for c in scan(src).0 {
                if let Some(en) = c.literals.get(1) {
                    english.insert(en.clone());
                }
            }
        }
        let mut missing = Vec::new();
        let mut line = 1;
        for (k, part) in guide.split('"').enumerate() {
            // a quote may be wrapped onto the next line: compare it with single spaces
            let q = part.split_whitespace().collect::<Vec<_>>().join(" ");
            if k % 2 == 1 && !english.contains(&q) && !GUIDE_NOT_LAUNCHER.contains(&q.as_str()) {
                missing.push(format!("README-English.md:{line}: \"{q}\""));
            }
            line += part.matches('\n').count();
        }
        assert!(missing.is_empty(), "labels in the guide that the launcher does not show:\n{}", missing.join("\n"));
    }

    #[test]
    fn scanner_sees_loose_korean() {
        let (calls, loose) = scan("let a = tr!(\"가\", \"A\");\n// 주석\nlet b = \"나\";\nlet c = trf!(\"{x}다\", \"{x}D\", x = f(\"라\"));");
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].literals, vec!["가", "A"]);
        assert_eq!(calls[1].literals, vec!["{x}다", "{x}D"]); // nested literals are not texts
        // a Korean literal nested in a format argument is loose (it would show in English)
        assert_eq!(loose, vec![(3, "나".to_string()), (4, "라".to_string())]);
    }

    #[test]
    fn scanner_handles_nested_calls() {
        let src = "trf!(\"{}다\", \"{}D\", if ok { tr!(\"예\", \"Yes\") } else { \"아니요\" });\nlet z = \"마\";";
        let (calls, loose) = scan(src);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].literals, vec!["{}다", "{}D"]);
        assert_eq!(calls[1].literals, vec!["예", "Yes"]);
        assert_eq!(loose, vec![(1, "아니요".to_string()), (2, "마".to_string())]);
    }

    #[test]
    fn test_tail_check() {
        assert!(tail_is_only_test_modules("#[cfg(test)]\nmod tests {\n    fn a() {}\n}\n\n#[cfg(test)]\nmod live {\n}\n").is_ok());
        assert!(tail_is_only_test_modules("#[cfg(test)]\nmod tests {\n}\npub fn shipped() { \"한\"; }\n").is_err());
    }
}
