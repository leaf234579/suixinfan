use crate::config::UserConfig;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

const MAX_RESULT_WINDOWS: usize = 20;
const OFFSET_STEP: i32 = 28;

/// 打开（或聚焦）翻译结果窗口
pub fn open_result_window(app: &AppHandle, id: &str) -> Result<(), String> {
    let label = format!("result-{}", id);
    if let Some(win) = app.get_webview_window(&label) {
        win.show().map_err(|e| e.to_string())?;
        win.set_focus().map_err(|e| e.to_string())?;
        // 按当前配置同步置顶状态
        let state = app.state::<crate::AppState>();
        let cfg = state.config.lock().unwrap().clone();
        let _ = win.set_always_on_top(cfg.result_window_always_on_top);
        return Ok(());
    }
    let record = {
        let state = app.state::<crate::AppState>();
        let db = state.db.lock().unwrap();
        db.get(id).map_err(|e| e.to_string())?
    };
    let near = record
        .as_ref()
        .and_then(|r| r.window_x.zip(r.window_y))
        .unwrap_or((120, 120));
    create_result_window(app, id, near)
}

/// 创建新的翻译结果窗口，位置按偏移策略防完全重叠
pub fn create_result_window(app: &AppHandle, id: &str, near: (i32, i32)) -> Result<(), String> {
    let label = format!("result-{}", id);
    let state = app.state::<crate::AppState>();

    // 数量限制：达到上限时关闭最旧的窗口（数据保留在 SQLite）
    let mut labels: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|l| l.starts_with("result-"))
        .cloned()
        .collect();
    labels.sort();
    if labels.len() >= MAX_RESULT_WINDOWS {
        if let Some(oldest) = labels.first() {
            if let Some(w) = app.get_webview_window(oldest) {
                let _ = w.close();
            }
        }
    }

    let offset = OFFSET_STEP * (labels.len() as i32 % 8);
    let mut pos = (near.0 + offset, near.1 + offset);
    let monitor = app
        .monitor_from_point(near.0 as f64, near.1 as f64)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let area = monitor.work_area();
        let scale = monitor.scale_factor();
        let max_x = (area.size.width as i32 - (420.0 * scale).round() as i32).max(0);
        let max_y = (area.size.height as i32 - (480.0 * scale).round() as i32).max(0);
        pos.0 = pos.0.clamp(area.position.x, area.position.x + max_x);
        pos.1 = pos.1.clamp(area.position.y, area.position.y + max_y);
    }

    let cfg = state.config.lock().unwrap().clone();
    let always_top = cfg.result_window_always_on_top;
    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("随心翻 Translation")
        .inner_size(420.0, 480.0)
        .min_inner_size(360.0, 320.0)
        .visible(false)
        .decorations(false)
        .transparent(true)
        .resizable(true)
        .always_on_top(always_top);
    let win = builder.build().map_err(|e| format!("创建窗口失败: {e}"))?;
    win.set_position(PhysicalPosition::new(pos.0, pos.1))
        .map_err(|e| e.to_string())?;
    let _ = win.set_shadow(true);
    // 动态创建的透明窗口在 Windows 上 builder 的置顶参数可能丢失，创建后显式补设
    if always_top {
        let _ = win.set_always_on_top(true);
    }
    win.show().map_err(|e| e.to_string())?;
    let _ = win.set_focus();

    // 记录窗口位置（用于历史重新打开）
    let wpos = win
        .outer_position()
        .map(|p| (p.x, p.y))
        .unwrap_or(pos);
    if let Ok(db) = state.db.lock() {
        if let Ok(Some(mut rec)) = db.get(id) {
            rec.window_x = Some(wpos.0);
            rec.window_y = Some(wpos.1);
            let _ = db.insert(&rec);
        }
    }
    Ok(())
}

/// 显示/聚焦截图覆盖层并覆盖整个虚拟屏幕
pub fn show_capture_overlay(
    app: &AppHandle,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Result<(), String> {
    let win = app
        .get_webview_window("capture-overlay")
        .ok_or("截图覆盖层窗口不存在")?;
    win.set_position(PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())?;
    win.set_size(PhysicalSize::new(width as u32, height as u32))
        .map_err(|e| e.to_string())?;
    win.show().map_err(|e| e.to_string())?;
    win.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn hide_capture_overlay(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("capture-overlay") {
        let _ = win.hide();
    }
}

pub fn show_center_window(app: &AppHandle, label: &str) -> Result<(), String> {
    let win = app
        .get_webview_window(label)
        .ok_or(format!("窗口 {label} 不存在"))?;
    win.show().map_err(|e| e.to_string())?;
    win.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

/// 应用窗口相关配置
pub fn apply_window_config(app: &AppHandle, cfg: &UserConfig) {
    if let Some(dash) = app.get_webview_window("dashboard") {
        let _ = dash.set_always_on_top(cfg.dashboard_always_on_top);
    }
}
