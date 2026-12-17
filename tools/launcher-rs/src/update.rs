//! "업데이트 확인": this launcher's latest GitHub release + `WSA-Next.exe check`. Read-only: nothing is
//! downloaded or installed.

use std::time::Duration;

use crate::paths;
use crate::proc;

pub const REPO: &str = "cfnnit/mugimido-wsa";
pub const RELEASES_PAGE: &str = "https://github.com/cfnnit/mugimido-wsa/releases";
const API: &str = "https://api.github.com/repos/cfnnit/mugimido-wsa/releases/latest";

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub enum LauncherUpdate {
    /// A newer release exists.
    Newer { tag: String, url: String },
    UpToDate { tag: String },
    /// No release, private repository, network error...
    Unknown(String),
}

#[derive(Clone, Debug)]
pub struct UpdateReport {
    pub launcher: LauncherUpdate,
    /// Lines describing WSA-Next / Android; empty when nothing to report.
    pub wsa_lines: Vec<String>,
    #[allow(dead_code)]
    pub wsa_update: bool,
}

pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next().unwrap_or("0").parse().ok()?;
    let c = it.next().unwrap_or("0").parse().ok()?;
    Some((a, b, c))
}

#[allow(deprecated)] // ring provider: fine for one GET to api.github.com
fn check_launcher() -> LauncherUpdate {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let resp = agent
        .get(API)
        .header("User-Agent", "mugimido-launcher")
        .header("Accept", "application/vnd.github+json")
        .call();
    let mut resp = match resp {
        Ok(r) => r,
        Err(e) => return LauncherUpdate::Unknown(format!("확인할 수 없음 (네트워크: {e})")),
    };
    let status = resp.status().as_u16();
    if status == 404 {
        return LauncherUpdate::Unknown("확인할 수 없음 (비공개 저장소이거나 릴리스가 아직 없음)".into());
    }
    if status != 200 {
        return LauncherUpdate::Unknown(format!("확인할 수 없음 (GitHub 응답 {status})"));
    }
    let body = match resp.body_mut().with_config().limit(2 * 1024 * 1024).read_to_string() {
        Ok(b) => b,
        Err(e) => return LauncherUpdate::Unknown(format!("확인할 수 없음 ({e})")),
    };
    let v: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => return LauncherUpdate::Unknown("확인할 수 없음 (응답 형식)".into()),
    };
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    // Only ever open this project's own release pages.
    let url = v["html_url"]
        .as_str()
        .filter(|u| u.starts_with(&format!("https://github.com/{REPO}/releases/")))
        .unwrap_or(RELEASES_PAGE)
        .to_string();
    match (parse_version(&tag), parse_version(VERSION)) {
        (Some(remote), Some(local)) if remote > local => LauncherUpdate::Newer { tag, url },
        (Some(_), Some(_)) => LauncherUpdate::UpToDate { tag },
        _ => LauncherUpdate::Unknown(format!("확인할 수 없음 (태그 '{tag}')")),
    }
}

/// Parses `WSA-Next.exe check`. Returns (lines to show, update available).
pub fn parse_wsa_check(out: &str) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut update = false;
    let mut downloads = Vec::new();
    let mut total = None;
    for (i, raw) in out.lines().enumerate() {
        let l = raw.trim();
        if i == 0 && l.starts_with("WSA-Next") {
            lines.push(format!("최신 릴리스: {l}"));
        } else if let Some(rest) = l.strip_prefix("Update") {
            update = true;
            lines.push(format!("업데이트: {}", rest.trim()));
        } else if l.ends_with("download") {
            if let Some(name) = l.split_whitespace().next() {
                downloads.push(name.to_string());
            }
        } else if let Some(t) = l.strip_prefix("To download:") {
            total = Some(t.trim().to_string());
        }
    }
    if !downloads.is_empty() {
        update = true;
        let mut s = format!("새 Android 릴리스: 받을 구성 요소 {}", downloads.join(", "));
        if let Some(t) = total {
            s.push_str(&format!(" ({t})"));
        }
        lines.push(s);
        lines.push("WSA-Next 창에서 설치할 수 있습니다.".into());
    }
    (lines, update)
}

fn check_wsa() -> (Vec<String>, bool) {
    let exe = paths::wsa_next_exe();
    if !exe.is_file() {
        return (vec!["WSA-Next.exe 가 없습니다.".into()], false);
    }
    match proc::run(&exe, &["check"], Duration::from_secs(90), true) {
        Ok(r) if r.timed_out => (vec!["WSA-Next.exe check 가 90초 안에 끝나지 않았습니다.".into()], false),
        Ok(r) => {
            let (mut lines, upd) = parse_wsa_check(&r.stdout);
            if !upd {
                lines.push("WSA-Next와 Android는 최신입니다.".into());
            }
            (lines, upd)
        }
        Err(e) => (vec![e], false),
    }
}

pub fn check() -> UpdateReport {
    let launcher = check_launcher();
    let (wsa_lines, wsa_update) = check_wsa();
    UpdateReport { launcher, wsa_lines, wsa_update }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(parse_version("v1.2.0") > parse_version("1.1.9"));
        assert_eq!(parse_version("v1.0.0-beta"), Some((1, 0, 0)));
        assert_eq!(parse_version("x"), None);
    }

    #[test]
    fn wsa_check() {
        let out = "WSA-Next 15.0.20261216.2  Android 15 (BP1A)  Google Play\nSource  x\nUpdate  WSA-Next 0.4.8 is available (this is 0.4.5)\n\n  system      system.vhdx   410.8 MB ->    1.02 GB  download\n  vendor      vendor.vhdx   67.8 MB ->   272.0 MB  installed\n\nTo download: 1.06 GB, unpacked: 3.23 GB\n";
        let (lines, upd) = parse_wsa_check(out);
        assert!(upd);
        assert!(lines.iter().any(|l| l.contains("0.4.8")));
        assert!(lines.iter().any(|l| l.contains("system") && l.contains("1.06 GB")));
    }
}

#[cfg(test)]
mod live {
    /// Network + `WSA-Next.exe check` (read-only). `cargo test -- --ignored --nocapture live`
    #[test]
    #[ignore]
    fn live_check() {
        let r = super::check();
        println!("{r:#?}");
    }
}
