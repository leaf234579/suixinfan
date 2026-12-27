pub mod capture;
mod clipboard;
mod config;
mod db;
mod longshot;
#[cfg(windows)]
pub mod ocr;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
pub mod ocr;
mod shortcut;
pub mod translate;
mod updates;
mod window_manager;

use config::UserConfig;
use db::{Db, TranslationRecord};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// 当前截图会话数据：原始图像（裁剪用）+ 预编码 JPEG（覆盖层展示用）
struct CaptureData {
    raw: image::RgbaImage,
    jpeg: String,
    x: i32,
    y: i32,
}

impl CaptureData {
    fn clone_raw(&self) -> (image::RgbaImage, i32, i32) {
        (self.raw.clone(), self.x, self.y)
    }
}

/// 长截图会话：选区拖到底边自动滚动，拼接为一张高图
struct LongCap {
    composite: image::RgbaImage, // 已拼接内容（左上角对应初始选区）
    x: i32,
    y: i32,
    w: u32,
    window_h: u32,
}

impl LongCap {
    fn clone_fields(&self) -> (image::RgbaImage, i32, i32, u32, u32) {
        (
            self.composite.clone(),
            self.x,
            self.y,
            self.w,
            self.window_h,
        )
    }
}

pub struct AppState {
    config: Mutex<UserConfig>,
    db: Mutex<Db>,
    capture: Mutex<Option<CaptureData>>,
    long: Mutex<Option<LongCap>>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CaptureStateOut {
    image: String,
    virtual_x: i32,
    virtual_y: i32,
    virtual_width: i32,
    virtual_height: i32,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SelectionRect {
    // 物理像素，坐标相对于截图图像左上角。
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UpdatedPayload {
    id: String,
    record: TranslationRecord,
    thumb: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct FailedPayload {
    id: String,
    message: String,
}

fn report_translation_failure(app: &AppHandle, id: String, message: String) {
    let state = app.state::<AppState>();
    if let Ok(db) = state.db.lock() {
        if let Ok(Some(mut record)) = db.get(&id) {
            record.error_message = Some(message.clone());
            let _ = db.insert(&record);
        }
    }
    let _ = app.emit("translation-failed", FailedPayload { id, message });
}

// ==================== 翻译流水线 ====================

/// 目标语言自动换向：内容已是目标语言（中文内容 + 目标中文）→ 改为译成英语
fn resolve_target(text: &str, source_lang: &str, target_lang: &str) -> String {
    let source_auto = source_lang.is_empty() || source_lang == "auto";
    if source_auto && target_lang.starts_with("zh") && translate::is_mostly_cjk(text) {
        "en".to_string()
    } else {
        target_lang.to_string()
    }
}

/// 读取配置中的 AI 接口信息
fn read_ai_config(state: &State<'_, AppState>) -> translate::AiConfig {
    let cfg = state.config.lock().unwrap();
    translate::AiConfig {
        base_url: cfg.custom_ai_base_url.clone(),
        api_key: cfg.custom_ai_api_key.clone(),
        model: cfg.custom_ai_model.clone(),
    }
}

/// 读取记录 → 翻译 → 更新数据库 → 广播事件
async fn run_translation(app: AppHandle, id: String, thumb: Option<String>) {
    let record = {
        let state = app.state::<AppState>();
        let db = state.db.lock().unwrap();
        match db.get(&id) {
            Ok(Some(r)) => r,
            _ => return,
        }
    };
    let ai = {
        let state = app.state::<AppState>();
        read_ai_config(&state)
    };

    if record.source_text.is_empty() {
        report_translation_failure(
            &app,
            id,
            "未检测到文字内容，请尝试重新截图或手动输入原文".into(),
        );
        return;
    }

    let target = resolve_target(&record.source_text, &record.source_lang, &record.target_lang);
    match translate::translate(
        &record.source_text,
        &record.source_lang,
        &target,
        &record.engine,
        &ai,
    )
    .await
    {
        Ok((text, detected)) => {
            let mut rec = record;
            rec.translated_text = text;
            rec.error_message = None;
            if rec.source_lang.is_empty() || rec.source_lang == "auto" {
                rec.source_lang = detected;
            }
            if rec.target_lang != target {
                rec.target_lang = target;
            }
            {
                let state = app.state::<AppState>();
                let db = state.db.lock().unwrap();
                if !matches!(db.get(&id), Ok(Some(_))) {
                    return;
                }
                let _ = db.insert(&rec);
            }
            let _ = app.emit(
                "translation-updated",
                UpdatedPayload {
                    id,
                    record: rec,
                    thumb,
                },
            );
        }
        Err(e) => {
            report_translation_failure(&app, id, e);
        }
    }
}

// ==================== 命令 ====================

#[tauri::command]
fn get_settings(state: State<AppState>) -> UserConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<AppState>, config: UserConfig) -> Result<(), String> {
    let cfg_path = config_path(&app)?;
    let mut current = state.config.lock().unwrap();
    let gs = app.global_shortcut();
    let old_shortcut = shortcut::parse(&current.shortcut_key).ok();
    let new_shortcut = shortcut::parse(&config.shortcut_key)?;
    let register = Some(new_shortcut) != old_shortcut && !gs.is_registered(new_shortcut);
    if register {
        gs.register(new_shortcut)
            .map_err(|e| format!("快捷键注册失败（可能被占用）: {e}"))?;
    }
    let autostart_changed = current.auto_start != config.auto_start;
    let save = || {
        if autostart_changed {
            clipboard::set_autostart(config.auto_start)?;
        }
        if let Err(error) = config::save(&cfg_path, &config) {
            if autostart_changed {
                let _ = clipboard::set_autostart(current.auto_start);
            }
            return Err(error);
        }
        Ok(())
    };
    if let Err(error) = save() {
        if register {
            let _ = gs.unregister(new_shortcut);
        }
        return Err(error);
    }
    if let Some(old) = old_shortcut.filter(|old| *old != new_shortcut) {
        let _ = gs.unregister(old);
    }
    *current = config.clone();
    drop(current);
    window_manager::apply_window_config(&app, &config);
    let _ = app.emit("settings-updated", ());
    Ok(())
}

#[tauri::command]
fn set_shortcut(app: AppHandle, state: State<AppState>, key: String) -> Result<(), String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.shortcut_key = key;
    save_settings(app, state, cfg)
}

/// 录制新快捷键期间挂起全局热键（避免按到旧键触发截图打断设置）
#[tauri::command]
fn suspend_shortcut(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let cfg = state.config.lock().unwrap().clone();
    if let Ok(sc) = shortcut::parse(&cfg.shortcut_key) {
        let _ = app.global_shortcut().unregister(sc);
    }
    Ok(())
}

/// 录制结束恢复全局热键（配置中已是新键时重复注册会被忽略）
#[tauri::command]
fn resume_shortcut(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let cfg = state.config.lock().unwrap().clone();
    if let Ok(sc) = shortcut::parse(&cfg.shortcut_key) {
        let _ = app.global_shortcut().register(sc);
    }
    Ok(())
}

#[tauri::command]
fn set_autostart(app: AppHandle, state: State<AppState>, enabled: bool) -> Result<(), String> {
    clipboard::set_autostart(enabled)?;
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.auto_start = enabled;
    let cfg_path = config_path(&app)?;
    config::save(&cfg_path, &cfg)?;
    *state.config.lock().unwrap() = cfg;
    Ok(())
}

/// 截图会话核心流程（异步：屏幕采集/编码走阻塞任务池，窗口操作不在主线程执行）
/// 失败时广播 capture-failed 事件 + 写日志，快捷键触发时错误也不可静默
async fn capture_flow(app: AppHandle) -> Result<(), String> {
    let result = capture_flow_inner(&app).await;
    if let Err(e) = &result {
        let _ = app.emit("capture-failed", serde_json::json!({ "message": e.clone() }));
        if let Ok(dir) = app.path().app_config_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(
                dir.join("capture.log"),
                format!("截图失败: {e}\n时间: {:?}", std::time::SystemTime::now()),
            );
        }
    }
    result
}

async fn capture_flow_inner(app: &AppHandle) -> Result<(), String> {
    let cap = tauri::async_runtime::spawn_blocking(capture::capture_virtual_screen)
        .await
        .map_err(|e| e.to_string())??;
    let (jpeg, raw, x, y, w, h) = tauri::async_runtime::spawn_blocking(move || {
        let p = capture::to_payload(&cap)?;
        let x = cap.x;
        let y = cap.y;
        let raw = cap.image;
        Ok::<_, String>((p.image, raw, x, y, p.virtual_width, p.virtual_height))
    })
    .await
    .map_err(|e| e.to_string())??;

    {
        let state = app.state::<AppState>();
        *state.capture.lock().unwrap() = Some(CaptureData { raw, jpeg, x, y });
    }
    window_manager::show_capture_overlay(&app, x, y, w, h)?;
    // 通知覆盖层前端拉取截图状态（覆盖层窗口在应用启动时已加载，不会自动刷新）
    let _ = app.emit("capture-started", ());
    Ok(())
}

#[tauri::command]
async fn start_capture(app: AppHandle) -> Result<(), String> {
    capture_flow(app).await
}

/// 长截图翻译：自动滚动前台窗口到底，拼接后直接创建翻译记录 + 结果窗口（缓存存储，不落桌面）
#[tauri::command]
async fn long_screenshot_translate(app: AppHandle) -> Result<String, String> {
    let target = longshot::target_window()?;
    // 先隐藏悬浮窗，等待窗口系统恢复之前的前台应用。
    let was_visible = app
        .get_webview_window("dashboard")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    if let Some(dash) = app.get_webview_window("dashboard") {
        let _ = dash.hide();
    }
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    let capture = tauri::async_runtime::spawn_blocking(move || longshot::capture_long_window(target)).await;
    if was_visible {
        if let Some(dash) = app.get_webview_window("dashboard") {
            let _ = dash.show();
        }
    }
    let composite = capture.map_err(|e| e.to_string())??;

    // 保存截图到缓存 + 创建记录 + 结果窗口 + OCR/翻译
    let state = app.state::<AppState>();
    let id = uuid::Uuid::new_v4().to_string();
    let cfg = state.config.lock().unwrap().clone();
    let shot_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("screenshots");
    let shot_path = shot_dir.join(format!("{id}.png"));
    let shot_path_str = shot_path.to_string_lossy().to_string();
    let (thumb, composite) = tauri::async_runtime::spawn_blocking(move || {
        let thumb = capture::to_jpeg_base64(&composite, 400).ok();
        std::fs::create_dir_all(&shot_dir).map_err(|e| format!("创建截图目录失败: {e}"))?;
        composite
            .save(&shot_path)
            .map_err(|e| format!("保存截图失败: {e}"))?;
        Ok::<_, String>((thumb, composite))
    })
    .await
    .map_err(|e| e.to_string())??;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let rec = TranslationRecord {
        id: id.clone(),
        source_text: String::new(),
        translated_text: String::new(),
        source_lang: cfg.default_source_lang.clone(),
        target_lang: cfg.default_target_lang.clone(),
        engine: cfg.default_engine.clone(),
        screenshot_path: Some(shot_path_str),
        ocr_confidence: 0.0,
        timestamp: now,
        window_x: None,
        window_y: None,
        error_message: None,
    };
    {
        let db = state.db.lock().unwrap();
        db.insert(&rec).map_err(|e| e.to_string())?;
    }
    window_manager::create_result_window(&app, &id, (160, 120))?;

    // OCR + 翻译
    spawn_ocr_translate(&app, id.clone(), composite, thumb, cfg.default_source_lang);

    Ok(id)
}

#[tauri::command]
async fn get_capture_state(state: State<'_, AppState>) -> Result<Option<CaptureStateOut>, String> {
    let (jpeg, x, y, w, h) = {
        let guard = state.capture.lock().unwrap();
        let Some(cap) = guard.as_ref() else {
            return Ok(None);
        };
        (
            cap.jpeg.clone(),
            cap.x,
            cap.y,
            cap.raw.width() as i32,
            cap.raw.height() as i32,
        )
    };
    Ok(Some(CaptureStateOut {
        image: jpeg,
        virtual_x: x,
        virtual_y: y,
        virtual_width: w,
        virtual_height: h,
    }))
}

#[tauri::command]
async fn capture_cancel(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    *state.capture.lock().unwrap() = None;
    *state.long.lock().unwrap() = None;
    window_manager::hide_capture_overlay(&app);
    Ok(())
}

// ==================== 长截图（选区拖底自动滚动） ====================

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct LongStepOut {
    strip: String, // 新增部分 jpeg base64（空串表示已到底）
    height: u32,   // 新增部分物理像素高度
    done: bool,
}

/// 开始长截图：以当前选区为基础，记录滚动目标窗口
#[tauri::command]
async fn long_capture_begin(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<(), String> {
    let (raw, ox, oy) = {
        let guard = state.capture.lock().unwrap();
        let cap = guard
            .as_ref()
            .ok_or("截图状态已失效，请重新截图")?
            .clone_raw();
        cap
    };
    let composite = tauri::async_runtime::spawn_blocking(move || {
        capture::crop_rect(&raw, x, y, width, height)
    })
    .await
    .map_err(|e| e.to_string())?;
    if composite.width() == 0 || composite.height() == 0 {
        return Err("选区无效".into());
    }
    let window_h = composite.height(); // 滚轮步长基准
    let w = composite.width();
    *state.long.lock().unwrap() = Some(LongCap {
        composite,
        x: ox + x.max(0),
        y: oy + y.max(0),
        w,
        window_h,
    });
    Ok(())
}

/// 长截图滚动一步：滚动窗口 → 重新截取 → 重叠拼接 → 返回新增部分
#[tauri::command]
async fn long_capture_step(app: AppHandle, state: State<'_, AppState>) -> Result<LongStepOut, String> {
    let long = {
        let guard = state.long.lock().unwrap();
        guard
            .as_ref()
            .ok_or("长截图会话不存在")?
            .clone_fields()
    };
    let step = tauri::async_runtime::spawn_blocking(move || {
        let (composite, x, y, w, window_h) = long;
        let cx = x + w as i32 / 2;
        let cy = y + window_h as i32 / 2;

        // 隐藏覆盖层，让滚轮事件进入选区下方的窗口。
        let overlay = app.get_webview_window("capture-overlay");
        if let Some(o) = &overlay {
            let _ = o.hide();
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
        let capture = longshot::scroll_at(cx, cy, window_h as i32).and_then(|_| {
            std::thread::sleep(std::time::Duration::from_millis(380));
            capture::capture_virtual_screen()
        });
        if let Some(o) = &overlay {
            let _ = o.show();
            let _ = o.set_focus();
        }
        let cap = capture?;
        let frame = capture::crop_rect(&cap.image, x - cap.x, y - cap.y, w, window_h);

        // 3. 滚动失败检测：新帧与合成图底部一致 → 视为已到底/滚不动，不再拼接重复内容
        let old_h = composite.height();
        let comp_bottom = if old_h >= window_h {
            capture::crop_rect(&composite, 0, (old_h - window_h) as i32, w, window_h)
        } else {
            composite.clone()
        };
        if longshot::frames_similar(&comp_bottom, &frame) {
            return Ok::<_, String>((composite, String::new(), 0u32, true));
        }

        // 4. 重叠拼接
        let new_composite = longshot::stitch_frames(&[&composite, &frame]);
        let added = new_composite.height().saturating_sub(old_h);
        let done = added == 0;
        let strip = if done {
            String::new()
        } else {
            let strip_img = capture::crop_rect(&new_composite, 0, old_h as i32, w, added);
            capture::to_jpeg_base64(&strip_img, 1200)?
        };
        Ok::<_, String>((new_composite, strip, added, done))
    })
    .await
    .map_err(|e| e.to_string())??;

    let (composite, strip, added, done) = step;
    {
        let mut guard = state.long.lock().unwrap();
        if let Some(l) = guard.as_mut() {
            l.composite = composite;
        }
    }
    Ok(LongStepOut {
        strip,
        height: added,
        done,
    })
}

#[tauri::command]
async fn capture_confirm(
    app: AppHandle,
    state: State<'_, AppState>,
    rect: SelectionRect,
) -> Result<String, String> {
    let id = uuid::Uuid::new_v4().to_string();

    // 1. 取裁剪源：长截图会话激活时用拼接图，否则用静态截图
    let long_crop = {
        let guard = state.long.lock().unwrap();
        guard.as_ref().map(|l| (l.composite.clone(), l.x, l.y, l.w))
    };
    let (raw, screen_x, screen_y, crop_x, crop_y, crop_w, crop_h) = if let Some((image, x, y, w)) = long_crop
    {
        (image, x, y, 0, 0, w, rect.height)
    } else {
        let guard = state.capture.lock().unwrap();
        let cap = guard
            .as_ref()
            .ok_or("截图状态已失效，请重新截图")?
            .clone_raw();
        (
            cap.0,
            cap.1 + rect.x.max(0),
            cap.2 + rect.y.max(0),
            rect.x,
            rect.y,
            rect.width,
            rect.height,
        )
    };
    let cfg = state.config.lock().unwrap().clone();
    let shot_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("screenshots");
    let shot_path = shot_dir.join(format!("{id}.png"));
    let shot_path_str = shot_path.to_string_lossy().to_string();

    // 2. 裁剪 + 保存 + 缩略图（阻塞任务池）
    let (crop, thumb) = tauri::async_runtime::spawn_blocking(move || {
        let crop = capture::crop_rect(&raw, crop_x, crop_y, crop_w, crop_h);
        if crop.width() == 0 || crop.height() == 0 {
            return Err("选区无效".into());
        }
        std::fs::create_dir_all(&shot_dir).map_err(|e| format!("创建截图目录失败: {e}"))?;
        crop.save(&shot_path)
            .map_err(|e| format!("保存截图失败: {e}"))?;
        let thumb = capture::to_jpeg_base64(&crop, 400).ok();
        Ok::<_, String>((crop, thumb))
    })
    .await
    .map_err(|e| e.to_string())??;

    // 3. 创建记录 + 结果窗口（异步上下文创建窗口，避免主线程死锁）
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let rec = TranslationRecord {
        id: id.clone(),
        source_text: String::new(),
        translated_text: String::new(),
        source_lang: cfg.default_source_lang.clone(),
        target_lang: cfg.default_target_lang.clone(),
        engine: cfg.default_engine.clone(),
        screenshot_path: Some(shot_path_str),
        ocr_confidence: 0.0,
        timestamp: now,
        window_x: None,
        window_y: None,
        error_message: None,
    };
    {
        let db = state.db.lock().unwrap();
        db.insert(&rec).map_err(|e| e.to_string())?;
    }

    // 窗口位置：靠近选区中心
    let near = (
        screen_x + crop.width() as i32 / 2 - 210,
        screen_y + crop.height() as i32 / 2 - 240,
    );
    window_manager::create_result_window(&app, &id, near)?;

    // 4. 隐藏覆盖层、释放截图内存
    window_manager::hide_capture_overlay(&app);
    *state.capture.lock().unwrap() = None;
    *state.long.lock().unwrap() = None;

    // 5. 后台：OCR → 翻译 → 广播结果
    spawn_ocr_translate(&app, id.clone(), crop, thumb, cfg.default_source_lang);

    Ok(id)
}

/// 后台 OCR + 翻译流水线（截图确认 / 长截图翻译共用）
fn spawn_ocr_translate(
    app: &AppHandle,
    id: String,
    crop: image::RgbaImage,
    thumb: Option<String>,
    source_lang: String,
) {
    let app2 = app.clone();
    let bg_id = id;
    tauri::async_runtime::spawn_blocking(move || {
        let ocr_text = ocr::ocr_image_for_language(&crop, &source_lang);
        tauri::async_runtime::spawn(async move {
            match ocr_text {
                Ok(text) => {
                    if text.is_empty() {
                        report_translation_failure(
                            &app2,
                            bg_id,
                            "未检测到文字内容，请尝试重新截图或手动输入原文".into(),
                        );
                        return;
                    }
                    // 更新原文
                    {
                        let state = app2.state::<AppState>();
                        let db = state.db.lock().unwrap();
                        if let Ok(Some(mut rec)) = db.get(&bg_id) {
                            rec.source_text = text;
                            rec.ocr_confidence = 1.0;
                            let _ = db.insert(&rec);
                        }
                    }
                    run_translation(app2.clone(), bg_id, thumb).await;
                }
                Err(e) => {
                    report_translation_failure(&app2, bg_id, format!("OCR 失败：{e}"));
                }
            }
        });
    });
}

#[tauri::command]
fn get_translation(state: State<AppState>, id: String) -> Result<Option<TranslationRecord>, String> {
    let db = state.db.lock().unwrap();
    db.get(&id)
}

#[tauri::command]
async fn retranslate(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<TranslationRecord, String> {
    let rec = {
        let db = state.db.lock().unwrap();
        db.get(&id)?.ok_or("记录不存在")?
    };
    let target = resolve_target(&rec.source_text, &rec.source_lang, &rec.target_lang);
    let ai = read_ai_config(&state);
    let (text, detected) = translate::translate(
        &rec.source_text,
        &rec.source_lang,
        &target,
        &rec.engine,
        &ai,
    )
    .await?;
    let mut rec = rec;
    rec.translated_text = text;
    rec.error_message = None;
    if rec.source_lang.is_empty() || rec.source_lang == "auto" {
        rec.source_lang = detected;
    }
    if rec.target_lang != target {
        rec.target_lang = target;
    }
    {
        let db = state.db.lock().unwrap();
        db.insert(&rec)?;
    }
    let _ = app.emit(
        "translation-updated",
        UpdatedPayload {
            id: id.clone(),
            record: rec.clone(),
            thumb: None,
        },
    );
    Ok(rec)
}

#[tauri::command]
async fn edit_source(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    text: String,
) -> Result<TranslationRecord, String> {
    let mut rec = {
        let db = state.db.lock().unwrap();
        db.get(&id)?.ok_or("记录不存在")?
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("原文不能为空".into());
    }
    rec.source_text = text.clone();
    let target = resolve_target(&text, &rec.source_lang, &rec.target_lang);
    let ai = read_ai_config(&state);
    let (translated, detected) =
        translate::translate(&text, &rec.source_lang, &target, &rec.engine, &ai).await?;
    rec.translated_text = translated;
    rec.error_message = None;
    if rec.source_lang.is_empty() || rec.source_lang == "auto" {
        rec.source_lang = detected;
    }
    if rec.target_lang != target {
        rec.target_lang = target;
    }
    {
        let db = state.db.lock().unwrap();
        db.insert(&rec)?;
    }
    let _ = app.emit(
        "translation-updated",
        UpdatedPayload {
            id: id.clone(),
            record: rec.clone(),
            thumb: None,
        },
    );
    Ok(rec)
}

#[tauri::command]
async fn paste_translate(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let text = clipboard::get_text()?;
    let text = text.trim();
    if text.is_empty() {
        return Err("剪贴板中没有文字内容".into());
    }
    create_text_record(&app, &state, text.to_string()).await
}

/// 以纯文本创建翻译记录（粘贴翻译/文本入口共用）
async fn create_text_record(
    app: &AppHandle,
    state: &State<'_, AppState>,
    text: String,
) -> Result<String, String> {
    let id = uuid::Uuid::new_v4().to_string();
    let cfg = state.config.lock().unwrap().clone();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let rec = TranslationRecord {
        id: id.clone(),
        source_text: text,
        translated_text: String::new(),
        source_lang: cfg.default_source_lang.clone(),
        target_lang: cfg.default_target_lang.clone(),
        engine: cfg.default_engine.clone(),
        screenshot_path: None,
        ocr_confidence: 0.0,
        timestamp: now,
        window_x: None,
        window_y: None,
        error_message: None,
    };
    {
        let db = state.db.lock().unwrap();
        db.insert(&rec)?;
    }
    window_manager::create_result_window(app, &id, (160, 140))?;
    tauri::async_runtime::spawn(run_translation(app.clone(), id, None));
    Ok(rec.id)
}

#[tauri::command]
fn get_history(
    state: State<AppState>,
    limit: i64,
    offset: i64,
    query: String,
) -> Result<Vec<TranslationRecord>, String> {
    let db = state.db.lock().unwrap();
    db.list(limit, offset, &query)
}

#[tauri::command]
fn delete_history(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    state.db.lock().unwrap().delete(&id)?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

#[tauri::command]
fn clear_history(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.db.lock().unwrap().clear()?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

#[tauri::command]
fn open_settings(app: AppHandle) -> Result<(), String> {
    window_manager::show_center_window(&app, "settings")
}

#[tauri::command]
fn open_history(app: AppHandle) -> Result<(), String> {
    window_manager::show_center_window(&app, "history")
}

#[tauri::command]
async fn open_result_window(app: AppHandle, id: String) -> Result<(), String> {
    window_manager::open_result_window(&app, &id)
}

#[tauri::command]
fn save_dashboard_state(
    app: AppHandle,
    state: State<AppState>,
    pos: config::Position,
    size: config::Size,
) -> Result<(), String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.dashboard_position = Some(pos);
    cfg.dashboard_size = Some(size);
    let cfg_path = config_path(&app)?;
    config::save(&cfg_path, &cfg)?;
    *state.config.lock().unwrap() = cfg;
    Ok(())
}

/// 只保存悬浮球位置（不覆盖面板尺寸）
#[tauri::command]
fn save_dashboard_position(
    app: AppHandle,
    state: State<AppState>,
    pos: config::Position,
) -> Result<(), String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.dashboard_position = Some(pos);
    let cfg_path = config_path(&app)?;
    config::save(&cfg_path, &cfg)?;
    *state.config.lock().unwrap() = cfg;
    Ok(())
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    if let Some(win) = app.get_webview_window("dashboard") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn copy_to_clipboard(text: String) -> Result<(), String> {
    clipboard::set_text(&text)
}

#[tauri::command]
async fn speak(text: String, language: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || clipboard::speak(&text, &language))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_screenshot_base64(
    state: State<AppState>,
    id: String,
) -> Result<Option<String>, String> {
    let db = state.db.lock().unwrap();
    let Some(rec) = db.get(&id)? else {
        return Ok(None);
    };
    let Some(path) = rec.screenshot_path else {
        return Ok(None);
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(None);
    };
    let Ok(img) = image::load_from_memory(&bytes) else {
        return Ok(None);
    };
    capture::to_jpeg_base64(&img.to_rgba8(), 600).map(Some)
}

/// 校验保存的窗口位置是否仍在虚拟屏幕内（防止 -32000 隐藏哨兵值等脏数据）
/// small=true 用于悬浮球（小尺寸，允许贴边）
fn position_in_virtual_screen(pos: &config::Position, small: bool) -> bool {
    if pos.x < -10000 || pos.y < -10000 || pos.x > 30000 || pos.y > 30000 {
        return false;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
        };
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let (mx, my) = if small { (90, 90) } else { (150, 100) };
        // 左上角必须基本在屏幕内，且离屏幕边缘留有安全距离（防止窗口主体在屏幕外）
        return pos.x + mx >= vx && pos.x + mx < vx + vw && pos.y + my >= vy && pos.y + my < vy + vh;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (pos, small);
        true
    }
}

fn config_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("config.json"))
}

// ==================== 入口 ====================

/// 应用初始化（配置/数据库/快捷键/窗口位置/托盘），失败时由 setup 写入 startup.log
fn run_setup(app_handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    longshot::track_foreground_windows();
    // 配置
    let cfg_path = config_path(app_handle)?;
    let cfg = config::load(&cfg_path);

    // 数据库
    let db_path = app_handle
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("tranilation.db");
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let db = Db::open(&db_path).map_err(|e| e.to_string())?;

    // 注册全局快捷键（失败不阻断启动：其他软件占用时静默降级，
    // 用户仍可用托盘/主浮窗按钮触发截图，之后在设置中换键）
    let sc = shortcut::parse(&cfg.shortcut_key)
        .unwrap_or_else(|_| shortcut::parse("Ctrl+Shift+A").expect("默认快捷键必须有效"));
    if let Err(e) = app_handle.global_shortcut().register(sc) {
        eprintln!("[tranilation] 全局快捷键注册失败（可能被占用）: {e}");
    }

    // 应用窗口配置 + 位置记忆
    window_manager::apply_window_config(app_handle, &cfg);
    if let Some(dash) = app_handle.get_webview_window("dashboard") {
        let saved_pos_ok = cfg
            .dashboard_position
            .as_ref()
            .is_some_and(|p| position_in_virtual_screen(p, cfg.dashboard_collapsed));
        if let (Some(pos), true) = (&cfg.dashboard_position, saved_pos_ok) {
            let _ = dash.set_position(PhysicalPosition::new(pos.x, pos.y));
        }
        // 上次退出时是悬浮球形态 → 直接以小尺寸启动，避免面板闪现
        if cfg.dashboard_collapsed {
            let _ = dash.set_resizable(false);
            let _ = dash.set_min_size(Some(tauri::LogicalSize::new(72.0, 84.0)));
            let _ = dash.set_size(tauri::LogicalSize::new(72.0, 84.0));
        }
        let size_ok = cfg
            .dashboard_size
            .as_ref()
            .is_some_and(|s| (300..=1200).contains(&s.width) && (300..=1500).contains(&s.height));
        if let (Some(size), true) = (&cfg.dashboard_size, size_ok && !cfg.dashboard_collapsed) {
            let _ = dash.set_size(PhysicalSize::new(size.width, size.height));
        }
        // 无有效记忆位置 → 延迟停靠主显示器右侧（用 tauri Monitor API，坐标体系与 set_position 一致）
        if !saved_pos_ok {
            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                if let Some(d) = handle.get_webview_window("dashboard") {
                    if let Ok(Some(monitor)) = d.primary_monitor() {
                        let mpos = monitor.position();
                        let msize = monitor.size();
                        if let Ok(wsize) = d.outer_size() {
                            let x = mpos.x + msize.width as i32 - wsize.width as i32 - 16;
                            let y = mpos.y + 60;
                            let _ = d.set_position(PhysicalPosition::new(x, y));
                        }
                    }
                }
            });
        }
    }

    // 开机自启状态同步
    if cfg.auto_start {
        let _ = clipboard::set_autostart(true);
    }

    // 托盘
    setup_tray(app_handle)?;

    app_handle.manage(AppState {
        config: Mutex::new(cfg),
        db: Mutex::new(db),
        capture: Mutex::new(None),
        long: Mutex::new(None),
    });
    Ok(())
}

pub fn run() {
    // 必须在窗口系统初始化前设置 Per-Monitor V2 DPI 感知，
    // 保证 GetSystemMetrics / GDI 全程使用物理像素
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::HiDpi::{
            SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let app = tauri::Builder::default()
        .manage(updates::ReleaseCache::default())
        // 单实例：重复启动时唤起已有实例的主浮窗，避免快捷键/托盘冲突
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(dash) = app.get_webview_window("dashboard") {
                let _ = dash.show();
                let _ = dash.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = capture_flow(app).await;
                        });
                    }
                })
                .build(),
        )
        .setup(|app| {
            let app_handle = app.handle().clone();

            // 启动失败时写日志，便于远程排查（release 无控制台输出）
            let startup_log = app_handle
                .path()
                .app_config_dir()
                .map(|p| p.join("startup.log"))
                .unwrap_or_else(|_| std::env::temp_dir().join("tranilation_startup.log"));

            let result: Result<(), Box<dyn std::error::Error>> = (|| {
                run_setup(&app_handle)?;
                Ok(())
            })();

            if let Err(e) = &result {
                if let Some(parent) = startup_log.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(
                    &startup_log,
                    format!("启动失败: {e}\n时间: {:?}", std::time::SystemTime::now()),
                );
            }
            result
        })
        .invoke_handler(tauri::generate_handler![
            updates::update_status,
            updates::check_update,
            updates::open_update,
            get_settings,
            save_settings,
            set_shortcut,
            suspend_shortcut,
            resume_shortcut,
            set_autostart,
            start_capture,
            long_screenshot_translate,
            long_capture_begin,
            long_capture_step,
            get_capture_state,
            capture_cancel,
            capture_confirm,
            get_translation,
            retranslate,
            edit_source,
            paste_translate,
            get_history,
            delete_history,
            clear_history,
            open_settings,
            open_history,
            open_result_window,
            save_dashboard_state,
            save_dashboard_position,
            hide_to_tray,
            quit_app,
            copy_to_clipboard,
            speak,
            get_screenshot_base64,
        ])
        .build(tauri::generate_context!())
        .expect("构建 Tauri 应用失败");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let _ = app_handle;
        }
    });
}

fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "dashboard", "显示随心翻", true, None::<&str>)?,
            &MenuItem::with_id(app, "capture", "📸 截图翻译", true, None::<&str>)?,
            &MenuItem::with_id(app, "paste", "📎 粘贴翻译", true, None::<&str>)?,
            &MenuItem::with_id(app, "longshot", "📜 长截图翻译（自动滚动）", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "settings", "⚙️ 设置...", true, None::<&str>)?,
            &MenuItem::with_id(app, "history", "🕐 翻译历史", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "✕ 退出", true, None::<&str>)?,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .tooltip("随心翻 Translation")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "dashboard" => {
                let _ = window_manager::show_center_window(app, "dashboard");
                let _ = app.emit("expand-dashboard", ());
            }
            "capture" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = capture_flow(app).await;
                });
            }
            "paste" => {
                let app = app.clone();
                let text = clipboard::get_text().unwrap_or_default();
                if !text.trim().is_empty() {
                    let text = text.trim().to_string();
                    tauri::async_runtime::spawn(async move {
                        let state = app.state::<AppState>();
                        let _ = create_text_record(&app, &state, text).await;
                    });
                }
            }
            "longshot" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let payload = match long_screenshot_translate(app.clone()).await {
                        Ok(id) => serde_json::json!({ "id": id }),
                        Err(error) => serde_json::json!({ "error": error }),
                    };
                    let _ = app.emit("longshot-finished", payload);
                });
            }
            "settings" => {
                let _ = window_manager::show_center_window(app, "settings");
            }
            "history" => {
                let _ = window_manager::show_center_window(app, "history");
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick { .. } = event {
                let app = tray.app_handle();
                if let Some(dash) = app.get_webview_window("dashboard") {
                    let _ = dash.show();
                    let _ = dash.set_focus();
                }
                // 若主浮窗处于悬浮球形态则展开
                let _ = app.emit("expand-dashboard", ());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
