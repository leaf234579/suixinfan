//! 前台窗口滚动长截图：连续滚轮、截图和重叠拼接。

#[cfg(any(windows, test))]
use crate::capture;
use image::RgbaImage;
#[cfg(target_os = "macos")]
pub use crate::ocr::{target_window, capture_long_window, scroll_at};

#[cfg(windows)]
pub use windows_capture::{track_foreground_windows, target_window, capture_long_window, scroll_at};

pub(crate) const MAX_FRAMES: usize = 15;
const BAND: u32 = 60;

#[cfg(windows)]
mod windows_capture {
use super::*;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, SetCursorPos, SetForegroundWindow, WindowFromPoint,
    GA_ROOT,
};


static LAST_EXTERNAL_WINDOW: AtomicIsize = AtomicIsize::new(0);

fn is_capture_target(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == std::process::id() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class).max(0) as usize;
        !matches!(
            String::from_utf16_lossy(&class[..len]).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "Progman" | "WorkerW"
        )
    }
}

pub fn track_foreground_windows() {
    tauri::async_runtime::spawn(async {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(100));
        loop {
            interval.tick().await;
            let target = {
                let hwnd = unsafe { GetForegroundWindow() };
                is_capture_target(hwnd).then_some(hwnd.0 as isize)
            };
            if let Some(target) = target {
                LAST_EXTERNAL_WINDOW.store(target, Ordering::Relaxed);
            }
        }
    });
}

pub fn target_window() -> Result<isize, String> {
    let current = unsafe { GetForegroundWindow() };
    if is_capture_target(current) {
        return Ok(current.0 as isize);
    }
    let last = LAST_EXTERNAL_WINDOW.load(Ordering::Relaxed);
    if is_capture_target(HWND(last as *mut _)) {
        Ok(last)
    } else {
        Err("请先点击要截取的窗口，再启动长截图".into())
    }
}

pub fn activate_target(target: isize) -> bool {
    let hwnd = HWND(target as *mut _);
    unsafe {
        if GetForegroundWindow() != hwnd {
            let _ = SetForegroundWindow(hwnd);
        }
        for _ in 0..20 {
            if GetForegroundWindow() == hwnd {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        false
    }
}

/// 对用户最近使用的外部窗口执行滚动长截图。
pub fn capture_long_window(target: isize) -> Result<RgbaImage, String> {
    unsafe {
        let hwnd = HWND(target as *mut _);
        if !activate_target(target) {
            return Err("无法切换到截图目标，请先点击要截取的窗口".into());
        }
        let mut rect = windows::Win32::Foundation::RECT::default();
        GetWindowRect(hwnd, &mut rect).map_err(|e| format!("获取窗口区域失败: {e}"))?;
        let (x, y, w, h) = (
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        );
        if w <= 0 || h <= 0 {
            return Err("窗口区域无效".into());
        }

        let mut frames: Vec<RgbaImage> = Vec::new();
        for i in 0..MAX_FRAMES {
            if GetForegroundWindow() != hwnd {
                return Err("截图目标失去焦点，请重新开始长截图".into());
            }
            let cap = capture::capture_virtual_screen()?;
            let frame = capture::crop_rect(&cap.image, x - cap.x, y - cap.y, w as u32, h as u32);
            if let Some(prev) = frames.last() {
                if frames_similar(prev, &frame) {
                    break; // 内容不再变化，已到底
                }
            }
            frames.push(frame);
            if i == MAX_FRAMES - 1 {
                break;
            }
            scroll_at(x + w / 2, y + h / 2, h)?;
            std::thread::sleep(std::time::Duration::from_millis(450));
        }

        if frames.len() < 2 {
            return Err("目标窗口没有滚动。可尝试在截图选区中点击延长截图。".into());
        }
        let frame_refs: Vec<&RgbaImage> = frames.iter().collect();
        Ok(stitch_frames(&frame_refs))
    }
}

/// 激活选区下方的窗口，以标准滚轮刻度发送一次滚动输入。
pub fn scroll_at(x: i32, y: i32, h: i32) -> Result<(), String> {
    unsafe {
        let child = WindowFromPoint(POINT { x, y });
        if !child.0.is_null() {
            let root = GetAncestor(child, GA_ROOT);
            if !root.0.is_null() {
                let _ = SetForegroundWindow(root);
            }
        }
        let _ = SetCursorPos(x, y);
        let delta = -120 * (h / 140).max(1);
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: delta as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) != 1 {
            return Err("目标窗口不允许滚动".into());
        }
        Ok(())
    }
}
}

/// 抽样比较两帧是否基本一致（判断滚动到底/滚动失败）
pub fn frames_similar(a: &RgbaImage, b: &RgbaImage) -> bool {
    let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
    let step = 8u32;
    let mut diff_sum = 0u64;
    let mut count = 0u64;
    for yy in (0..h).step_by(step as usize) {
        for xx in (0..w).step_by(step as usize) {
            let pa = a.get_pixel(xx, yy).0;
            let pb = b.get_pixel(xx, yy).0;
            diff_sum += (pa[0] as i64 - pb[0] as i64).unsigned_abs() as u64
                + (pa[1] as i64 - pb[1] as i64).unsigned_abs() as u64
                + (pa[2] as i64 - pb[2] as i64).unsigned_abs() as u64;
            count += 1;
        }
    }
    if count == 0 {
        return true;
    }
    let avg = diff_sum as f64 / (count * 3) as f64;
    avg < 1.5
}

/// 垂直拼接：在底部 band 高度内做位移匹配，找最佳重叠后拼接
pub fn stitch_frames(frames: &[&RgbaImage]) -> RgbaImage {
    let width = frames.iter().map(|f| f.width()).max().unwrap_or(1);
    let mut composite = frames[0].clone();

    for frame in &frames[1..] {
        let band = BAND.min(composite.height() / 4).min(frame.height() / 4);
        if band < 4 {
            // 帧太小，直接首尾相接
            let new_h = composite.height() + frame.height();
            let mut out = RgbaImage::new(width, new_h);
            image::imageops::replace(&mut out, &composite, 0, 0);
            image::imageops::replace(&mut out, *frame, 0, composite.height() as i64);
            composite = out;
            continue;
        }
        // 滚轮可能只移动几行，重叠区域可接近整帧。
        let max_overlap = composite.height().min(frame.height()).saturating_sub(1);
        let (overlap, _) = (band..=max_overlap)
            .rev()
            .map(|overlap| {
                let c_start = composite.height() - overlap;
                let mut diff = 0u64;
                let mut n = 0u64;
                let w = composite.width().min(frame.width());
                let row_step = (overlap / 64).max(1) as usize;
                let column_step = (w / 64).max(1) as usize;
                for yy in (0..overlap).step_by(row_step) {
                    for xx in (0..w).step_by(column_step) {
                        let pc = composite.get_pixel(xx, c_start + yy).0;
                        let pf = frame.get_pixel(xx, yy).0;
                        diff += (pc[0] as i64 - pf[0] as i64).unsigned_abs() as u64
                            + (pc[1] as i64 - pf[1] as i64).unsigned_abs() as u64
                            + (pc[2] as i64 - pf[2] as i64).unsigned_abs() as u64;
                        n += 1;
                    }
                }
                (overlap, diff as f64 / (n.max(1) * 3) as f64)
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or((band, 0.0));

        let new_h = composite.height() + frame.height() - overlap;
        let mut out = RgbaImage::new(width, new_h);
        image::imageops::replace(&mut out, &composite, 0, 0);
        image::imageops::replace(&mut out, *frame, 0, (composite.height() - overlap) as i64);
        composite = out;
    }
    composite
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn stitches_a_small_scroll_without_duplicating_the_overlap() {
        let source = RgbaImage::from_fn(30, 220, |x, y| {
            Rgba([(y + x) as u8, (y * 7) as u8, x as u8, 255])
        });
        let first = capture::crop_rect(&source, 0, 0, 30, 180);
        let next = capture::crop_rect(&source, 0, 40, 30, 180);
        assert_eq!(stitch_frames(&[&first, &next]), source);
    }
}
