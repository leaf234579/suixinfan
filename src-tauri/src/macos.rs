use crate::capture::{self, VirtualScreenCapture};
use crate::longshot::{MAX_FRAMES, frames_similar, stitch_frames};
use image::{ImageEncoder, RgbaImage};
use std::ffi::{CStr, CString, c_char};
use std::io::Write;
use std::process::{Command, Stdio};

unsafe extern "C" {
    fn sx_recognize(data: *const u8, len: usize, language: *const c_char) -> *mut c_char;
    fn sx_free(text: *mut c_char);
    fn sx_screen_access() -> bool;
    fn sx_window(bounds: *mut i32) -> i64;
    fn sx_scroll(x: i32, y: i32, height: i32) -> bool;
    fn sx_autostart(enabled: bool) -> bool;
}

pub fn ocr_image_for_language(image: &RgbaImage, source: &str) -> Result<String, String> {
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(image, image.width(), image.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    let language = CString::new(match source {
        "zh-CN" => "zh-Hans", "en" => "en-US", "ja" => "ja-JP", "ko" => "ko-KR",
        "es" => "es-ES", "fr" => "fr-FR", "de" => "de-DE", "ru" => "ru-RU",
        other => other,
    }).map_err(|e| e.to_string())?;
    // Vision uses the borrowed PNG synchronously and returns a strdup-owned string.
    unsafe {
        let ptr = sx_recognize(png.as_ptr(), png.len(), language.as_ptr());
        if ptr.is_null() {
            return Err("Apple Vision 无法识别图片，请尝试自动检测语言或缩小选区".into());
        }
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        sx_free(ptr);
        Ok(text)
    }
}

pub fn capture_virtual_screen() -> Result<VirtualScreenCapture, String> {
    if !unsafe { sx_screen_access() } {
        return Err("请在系统设置的隐私与安全性中允许随心翻录制屏幕，然后重新打开应用".into());
    }
    let path = std::env::temp_dir().join(format!("suixinfan-{}.png", uuid::Uuid::new_v4()));
    let result = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-m", "-t", "png"])
        .arg(&path)
        .status()
        .map_err(|e| e.to_string())
        .and_then(|status| {
            if !status.success() {
                return Err("主屏幕截图失败，请检查屏幕录制权限".into());
            }
            image::open(&path).map_err(|e| e.to_string())
        });
    let _ = std::fs::remove_file(path);
    Ok(VirtualScreenCapture { image: result?.into_rgba8(), x: 0, y: 0 })
}

pub fn target_window() -> Result<i64, String> {
    let mut bounds = [0; 4];
    let target = unsafe { sx_window(bounds.as_mut_ptr()) };
    if target == 0 {
        return Err("请将目标窗口放在主显示器上并允许屏幕录制".into());
    }
    Ok(target)
}

pub fn scroll_at(x: i32, y: i32, height: i32) -> Result<(), String> {
    if unsafe { sx_scroll(x, y, height) } {
        Ok(())
    } else {
        Err("请在系统设置的隐私与安全性中允许随心翻使用辅助功能".into())
    }
}

pub fn capture_long_window(target: i64) -> Result<RgbaImage, String> {
    let mut frames = Vec::new();
    for _ in 0..MAX_FRAMES {
        let mut bounds = [0; 4];
        if unsafe { sx_window(bounds.as_mut_ptr()) } != target {
            return Err("截图目标发生变化，请重新开始".into());
        }
        let [x, y, width, height] = bounds;
        let screen = capture_virtual_screen()?;
        let frame = capture::crop_rect(&screen.image, x, y, width as u32, height as u32);
        if frames.last().is_some_and(|prev| frames_similar(prev, &frame)) {
            break;
        }
        frames.push(frame);
        if frames.len() < MAX_FRAMES {
            scroll_at(x + width / 2, y + height / 2, height)?;
            std::thread::sleep(std::time::Duration::from_millis(550));
        }
    }
    if frames.len() < 2 {
        return Err("目标窗口没有滚动，请检查辅助功能权限或重新选择窗口".into());
    }
    Ok(stitch_frames(&frames.iter().collect::<Vec<_>>()))
}

pub fn speak(text: &str, language: &str) -> Result<(), String> {
    let list = Command::new("/usr/bin/say").args(["-v", "?"]).output().map_err(|e| e.to_string())?;
    let voices = String::from_utf8_lossy(&list.stdout);
    let prefix = format!("{}_", language.split('-').next().unwrap_or(language));
    let mut command = Command::new("/usr/bin/say");
    for line in voices.lines() {
        if let Some((name, _)) = line.split_once(&format!(" {prefix}")) {
            command.args(["-v", name.trim()]);
            break;
        }
    }
    let mut process = command.stdin(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let input = process.stdin.take().ok_or("无法启动朗读")?.write_all(text.as_bytes());
    let status = process.wait().map_err(|e| e.to_string())?;
    input.map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("朗读失败，请检查系统语音设置".into());
    }
    Ok(())
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    if unsafe { sx_autostart(enabled) } {
        Ok(())
    } else {
        Err("请将随心翻移至应用程序文件夹，并检查系统设置中的登录项".into())
    }
}
