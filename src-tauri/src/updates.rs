use semver::Version;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};

const LATEST: &str = "https://api.github.com/repos/leaf234579/suixinfan/releases/latest";
const RELEASES: &str = "https://github.com/leaf234579/suixinfan/releases";
#[cfg(windows)]
const INSTALLER: &str = "SuixinTranslate-Setup-x64.exe";
#[cfg(target_os = "macos")]
const INSTALLER: &str = "SuixinTranslate-macOS-universal.dmg";

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    current: String,
    latest: Option<String>,
    available: bool,
    notes: String,
    has_installer: bool,
    #[serde(skip)]
    tag: String,
}

#[derive(Default)]
pub struct ReleaseCache(Mutex<Option<UpdateStatus>>);

fn status_for(current: &Version, release: Release) -> Result<UpdateStatus, String> {
    let tag = release.tag_name;
    let latest = Version::parse(tag.strip_prefix('v').unwrap_or(&tag))
        .map_err(|_| "无法识别版本号".to_string())?;
    if release.draft || release.prerelease || !latest.pre.is_empty() {
        return Err("暂时没有可用的正式版".into());
    }
    let available = latest.cmp_precedence(current).is_gt();
    let has_installer = release.assets.iter().any(|a| {
        a.name == INSTALLER && a.state == "uploaded" && a.size > 0
    });
    Ok(UpdateStatus {
        current: current.to_string(),
        latest: Some(latest.to_string()),
        available,
        notes: release.body.unwrap_or_default().chars().take(2500).collect(),
        has_installer,
        tag,
    })
}

#[tauri::command]
pub fn update_status(app: AppHandle, cache: State<'_, ReleaseCache>) -> UpdateStatus {
    cache.0.lock().unwrap().clone().unwrap_or_else(|| UpdateStatus {
        current: app.package_info().version.to_string(),
        latest: None,
        available: false,
        notes: String::new(),
        has_installer: false,
        tag: String::new(),
    })
}

async fn fetch_latest() -> Result<Release, String> {
    let response = crate::translate::build_client()?
        .get(LATEST)
        .header("User-Agent", "SuixinTranslate-UpdateCheck")
        .header("Accept", "application/vnd.github+json")
        .header("Cache-Control", "no-cache")
        .send().await.map_err(|_| "无法连接 GitHub，请检查网络后重试".to_string())?;
    match response.status().as_u16() {
        200 => {}
        403 | 429 => return Err("GitHub 暂时限制了请求，请稍后重试".into()),
        code => return Err(format!("暂时无法检查更新（HTTP {code}）")),
    }
    response.json::<Release>().await.map_err(|_| "无法读取版本信息".to_string())
}

#[tauri::command]
pub async fn check_update(app: AppHandle, cache: State<'_, ReleaseCache>) -> Result<UpdateStatus, String> {
    let release = fetch_latest().await?;
    let result = status_for(&app.package_info().version, release)?;
    *cache.0.lock().unwrap() = Some(result.clone());
    let _ = app.emit("update-checked", &result);
    Ok(result)
}

// Only open our own HTTPS release URLs, never an address supplied by a webview or release notes.
fn release_url(status: Option<&UpdateStatus>, download: bool) -> Result<String, String> {
    if download {
        let s = status.filter(|s| s.available && s.has_installer)
            .ok_or_else(|| "暂无可下载的更新，请重新检查".to_string())?;
        return Ok(format!("{RELEASES}/download/{}/{INSTALLER}", s.tag));
    }
    Ok(match status {
        Some(s) if s.available => format!("{RELEASES}/tag/{}", s.tag),
        _ => format!("{RELEASES}/latest"),
    })
}

#[tauri::command]
pub fn open_update(cache: State<'_, ReleaseCache>, download: bool) -> Result<(), String> {
    let url = release_url(cache.0.lock().unwrap().as_ref(), download)?;
    #[cfg(windows)]
    let opened = {
        use windows::core::{HSTRING, PCWSTR, w};
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let url = HSTRING::from(url);
        let result = unsafe {
            ShellExecuteW(None, w!("open"), &url, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        };
        result.0 as isize > 32
    };
    #[cfg(target_os = "macos")]
    let opened = std::process::Command::new("/usr/bin/open").arg(url)
        .status().is_ok_and(|s| s.success());
    if opened { Ok(()) } else { Err("无法打开浏览器，请检查默认浏览器设置".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires live GitHub access"]
    fn live_release_includes_platform_installer() {
        tauri::async_runtime::block_on(async {
            let status = status_for(&Version::new(0, 0, 1), fetch_latest().await.unwrap()).unwrap();
            assert!(status.available && status.has_installer);
            println!("{}", release_url(Some(&status), true).unwrap());
        });
    }

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(), prerelease: false, draft: false, body: Some("更新说明".into()),
            assets: vec![Asset { name: INSTALLER.into(), state: "uploaded".into(), size: 10 }],
        }
    }

    #[test]
    fn checks_semantic_versions_and_platform_asset() {
        let current = Version::new(0, 4, 9);
        let s = status_for(&current, release("v0.4.10")).unwrap();
        assert!(s.available && s.has_installer);
        assert_eq!(release_url(Some(&s), true).unwrap(), format!("{RELEASES}/download/v0.4.10/{INSTALLER}"));
        for tag in ["0.4.9", "v0.4.9+build", "v0.4.0"] {
            let equal_or_older = status_for(&current, release(tag)).unwrap();
            assert!(!equal_or_older.available);
            assert!(release_url(Some(&equal_or_older), true).is_err());
        }
    }

    #[test]
    fn rejects_unsafe_or_unpublished_updates() {
        let current = Version::new(0, 4, 0);
        for tag in ["v1.0.0-beta.1", "../unsafe", "v1.0.0?redirect", ""] {
            assert!(status_for(&current, release(tag)).is_err());
        }
        let mut draft = release("v0.4.1");
        draft.draft = true;
        assert!(status_for(&current, draft).is_err());
        let mut missing = release("v0.4.1");
        missing.assets[0].name = "wrong-platform".into();
        let s = status_for(&current, missing).unwrap();
        assert!(s.available && !s.has_installer);
        assert!(release_url(Some(&s), true).is_err());
    }
}
