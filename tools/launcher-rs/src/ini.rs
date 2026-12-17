//! mugimido.ini editor that keeps comments, blank lines, unknown keys and their order.
//! Parsing matches the DLL: text after '#' is a comment, key and value are trimmed, last occurrence wins.

use std::path::Path;

pub const DISK_CACHE: &str = "disk_cache";
pub const GUEST_ASTC: &str = "guest_astc";
pub const ASTC_DECODER: &str = "astc_decoder";
pub const ASTC_THREADS: &str = "astc_threads";
pub const TEXTURE_CACHE: &str = "texture_cache";
pub const TEXTURE_CACHE_MAX_MB: &str = "texture_cache_max_mb";
pub const TEXTURE_CACHE_MIN_PIXELS: &str = "texture_cache_min_pixels";
/// Parent folder of angle-blob-cache and angle-texture-cache (absolute, UTF-8, no quotes; empty = default).
/// Changed only through the cache-location row (WSA stopped), never through IniValues.
pub const CACHE_DIR: &str = "cache_dir";

/// Environment variables the DLL reads before the file (the env value wins). The blob-cache folder
/// variable has no ini key.
pub const ENV_OVERRIDES: [(&str, &str); 9] = [
    (DISK_CACHE, "ANGLE_WSA_DISK_CACHE"),
    (GUEST_ASTC, "ANGLE_WSA_GUEST_ASTC"),
    (ASTC_DECODER, "ANGLE_WSA_ASTC_DECODER"),
    (ASTC_THREADS, "ANGLE_WSA_ASTC_THREADS"),
    (TEXTURE_CACHE, "ANGLE_WSA_TEXTURE_CACHE"),
    (TEXTURE_CACHE_MAX_MB, "ANGLE_WSA_TEXTURE_CACHE_MAX_MB"),
    (TEXTURE_CACHE_MIN_PIXELS, "ANGLE_WSA_TEXTURE_CACHE_MIN_PIXELS"),
    (CACHE_DIR, crate::paths::CACHE_DIR_ENV),
    ("", crate::paths::BLOB_CACHE_DIR_ENV),
];

pub struct IniFile {
    lines: Vec<String>,
    newline: &'static str,
}

fn split(line: &str) -> Option<(String, String, String)> {
    let (body, comment) = match line.find('#') {
        Some(h) => (&line[..h], &line[h..]),
        None => (line, ""),
    };
    let eq = body.find('=')?;
    let key = body[..eq].trim();
    if key.is_empty() {
        return None;
    }
    Some((key.to_string(), body[eq + 1..].trim().to_string(), comment.to_string()))
}

impl IniFile {
    pub fn load(path: &Path) -> std::io::Result<IniFile> {
        if !path.exists() {
            return Ok(IniFile::parse(""));
        }
        let bytes = std::fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        Ok(IniFile::parse(text))
    }

    pub fn parse(text: &str) -> IniFile {
        let newline = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
        let norm = text.replace("\r\n", "\n");
        let mut lines: Vec<String> = norm.split('\n').map(str::to_string).collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop(); // trailing newline
        }
        IniFile { lines, newline }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        let mut found = None;
        for l in &self.lines {
            if let Some((k, v, _)) = split(l) {
                if k == key {
                    found = Some(v);
                }
            }
        }
        found.filter(|v| !v.is_empty())
    }

    /// Sets every occurrence of the key (keeping an inline comment); appends if missing.
    pub fn set(&mut self, key: &str, value: &str) {
        let mut any = false;
        for l in self.lines.iter_mut() {
            if let Some((k, _, c)) = split(l) {
                if k == key {
                    any = true;
                    *l = if c.is_empty() { format!("{key}={value}") } else { format!("{key}={value} {c}") };
                }
            }
        }
        if !any {
            self.lines.push(format!("{key}={value}"));
        }
    }

    pub fn to_text(&self) -> String {
        if self.lines.is_empty() {
            return String::new();
        }
        let mut s = self.lines.join(self.newline);
        s.push_str(self.newline);
        s
    }

    /// UTF-8 without BOM.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, self.to_text())
    }
}

pub fn parse_bool(v: Option<&str>, def: bool) -> bool {
    match v {
        None => def,
        Some(v) => !matches!(v, "0" | "false" | "off" | "no"),
    }
}

pub fn parse_int(v: Option<&str>, def: i64) -> i64 {
    let Some(v) = v else { return def };
    let b = v.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i > start { v[..i].parse().unwrap_or(def) } else { def }
}

/// The values the settings view edits.
#[derive(Clone, Debug, PartialEq)]
pub struct IniValues {
    pub disk_cache: bool,
    pub guest_astc: bool,
    pub decoder_gfxstream: bool,
    pub astc_threads: i64,
    pub texture_cache: bool,
    pub texture_cache_max_mb: i64,
    pub texture_cache_min_pixels: i64,
}

pub const MAX_MB: i64 = 10_000_000;
pub const MAX_PIXELS: i64 = 1_000_000_000;

impl IniValues {
    pub fn from_ini(ini: &IniFile) -> IniValues {
        let g = |k| ini.get(k);
        IniValues {
            disk_cache: parse_bool(g(DISK_CACHE).as_deref(), true),
            guest_astc: parse_bool(g(GUEST_ASTC).as_deref(), true),
            decoder_gfxstream: g(ASTC_DECODER).as_deref() == Some("gfxstream"),
            astc_threads: parse_int(g(ASTC_THREADS).as_deref(), 4).clamp(1, 16),
            texture_cache: parse_bool(g(TEXTURE_CACHE).as_deref(), true),
            texture_cache_max_mb: parse_int(g(TEXTURE_CACHE_MAX_MB).as_deref(), 8192).clamp(0, MAX_MB),
            texture_cache_min_pixels: parse_int(g(TEXTURE_CACHE_MIN_PIXELS).as_deref(), 1_048_576).clamp(0, MAX_PIXELS),
        }
    }

    pub fn defaults() -> IniValues {
        IniValues::from_ini(&IniFile::parse(""))
    }

    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        let b = |v: bool| if v { "1" } else { "0" }.to_string();
        vec![
            (DISK_CACHE, b(self.disk_cache)),
            (GUEST_ASTC, b(self.guest_astc)),
            (ASTC_DECODER, if self.decoder_gfxstream { "gfxstream" } else { "fork" }.to_string()),
            (ASTC_THREADS, self.astc_threads.to_string()),
            (TEXTURE_CACHE, b(self.texture_cache)),
            (TEXTURE_CACHE_MAX_MB, self.texture_cache_max_mb.to_string()),
            (TEXTURE_CACHE_MIN_PIXELS, self.texture_cache_min_pixels.to_string()),
        ]
    }
}

/// Re-reads the file and changes only the given keys (comments and unknown keys survive).
pub fn save_values(path: &Path, values: &[(&str, String)]) -> std::io::Result<()> {
    let mut ini = IniFile::load(path)?;
    for (k, v) in values {
        ini.set(k, v);
    }
    ini.save(path)
}

pub fn env_overrides() -> Vec<String> {
    ENV_OVERRIDES
        .iter()
        .filter_map(|(_, env)| std::env::var(env).ok().filter(|v| !v.is_empty()).map(|v| format!("{env}={v}")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_comments_and_unknown_keys() {
        let mut ini = IniFile::parse("# head\r\ndisk_cache=0 # inline\r\nfoo=bar\r\n\r\nastc_threads=2\r\nastc_threads=3\r\n");
        assert_eq!(ini.get("astc_threads").as_deref(), Some("3"));
        ini.set("disk_cache", "1");
        ini.set("astc_threads", "8");
        ini.set("texture_cache", "1");
        assert_eq!(
            ini.to_text(),
            "# head\r\ndisk_cache=1 # inline\r\nfoo=bar\r\n\r\nastc_threads=8\r\nastc_threads=8\r\ntexture_cache=1\r\n"
        );
    }

    #[test]
    fn cache_dir_korean_round_trip() {
        let dir = std::env::temp_dir().join(format!("oww-ini-test-{}", std::process::id()));
        let path = dir.join("mugimido.ini");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "# 설정\r\ndisk_cache=1\r\nfoo=바\r\n").unwrap();
        save_values(&path, &[(CACHE_DIR, r"D:\게임 캐시\Oww".to_string())]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "# 설정\r\ndisk_cache=1\r\nfoo=바\r\ncache_dir=D:\\게임 캐시\\Oww\r\n"
        );
        let ini = IniFile::load(&path).unwrap();
        assert_eq!(ini.get(CACHE_DIR).as_deref(), Some(r"D:\게임 캐시\Oww"));
        save_values(&path, &[(CACHE_DIR, String::new())]).unwrap();
        assert_eq!(IniFile::load(&path).unwrap().get(CACHE_DIR), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_helpers() {
        assert_eq!(parse_int(Some("12abc"), 4), 12);
        assert_eq!(parse_int(Some("x"), 4), 4);
        assert!(!parse_bool(Some("off"), true));
        assert!(parse_bool(None, true));
        let v = IniValues::defaults();
        assert_eq!(v.texture_cache_max_mb, 8192);
        assert!(!v.decoder_gfxstream);
    }
}
