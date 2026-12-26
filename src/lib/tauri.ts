import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  CaptureState,
  SelectionRect,
  TranslationRecord,
  UserConfig,
} from "./types";

// ========== 命令封装 ==========

export const api = {
  // 设置
  getSettings: (): Promise<UserConfig> => invoke("get_settings"),
  saveSettings: (config: UserConfig): Promise<void> =>
    invoke("save_settings", { config }),
  setShortcut: (key: string): Promise<void> =>
    invoke("set_shortcut", { key }),
  suspendShortcut: (): Promise<void> => invoke("suspend_shortcut"),
  resumeShortcut: (): Promise<void> => invoke("resume_shortcut"),
  setAutostart: (enabled: boolean): Promise<void> =>
    invoke("set_autostart", { enabled }),

  // 截图
  startCapture: (): Promise<void> => invoke("start_capture"),
  longScreenshotTranslate: (): Promise<string> => invoke("long_screenshot_translate"),
  longCaptureBegin: (x: number, y: number, width: number, height: number): Promise<void> =>
    invoke("long_capture_begin", { x, y, width, height }),
  longCaptureStep: (): Promise<{ strip: string; height: number; done: boolean }> =>
    invoke("long_capture_step"),
  getCaptureState: (): Promise<CaptureState | null> =>
    invoke("get_capture_state"),
  captureCancel: (): Promise<void> => invoke("capture_cancel"),
  captureConfirm: (rect: SelectionRect): Promise<string> =>
    invoke("capture_confirm", { rect }),

  // 翻译
  getTranslation: (id: string): Promise<TranslationRecord | null> =>
    invoke("get_translation", { id }),
  retranslate: (id: string): Promise<TranslationRecord> =>
    invoke("retranslate", { id }),
  editSource: (id: string, text: string): Promise<TranslationRecord> =>
    invoke("edit_source", { id, text }),
  pasteTranslate: (): Promise<string> => invoke("paste_translate"),

  // 历史
  getHistory: (
    limit: number,
    offset: number,
    query: string
  ): Promise<TranslationRecord[]> =>
    invoke("get_history", { limit, offset, query }),
  deleteHistory: (id: string): Promise<void> =>
    invoke("delete_history", { id }),
  clearHistory: (): Promise<void> => invoke("clear_history"),

  // 窗口
  openSettings: (): Promise<void> => invoke("open_settings"),
  openHistory: (): Promise<void> => invoke("open_history"),
  openResultWindow: (id: string): Promise<void> =>
    invoke("open_result_window", { id }),
  saveDashboardState: (
    pos: { x: number; y: number },
    size: { width: number; height: number }
  ): Promise<void> => invoke("save_dashboard_state", { pos, size }),
  saveDashboardPosition: (pos: { x: number; y: number }): Promise<void> =>
    invoke("save_dashboard_position", { pos }),
  hideToTray: (): Promise<void> => invoke("hide_to_tray"),
  quitApp: (): Promise<void> => invoke("quit_app"),
  getScreenshotBase64: (id: string): Promise<string | null> =>
    invoke("get_screenshot_base64", { id }),

  // 剪贴板 / 朗读
  copyText: (text: string): Promise<void> =>
    invoke("copy_to_clipboard", { text }),
  speak: (text: string, language: string): Promise<void> => invoke("speak", { text, language }),
};

// ========== 事件 ==========

export interface TranslationUpdatedPayload {
  id: string;
  record: TranslationRecord;
  thumb: string | null;
}

export function onTranslationUpdated(
  cb: (p: TranslationUpdatedPayload) => void
): Promise<() => void> {
  return listen<TranslationUpdatedPayload>("translation-updated", (e) =>
    cb(e.payload)
  );
}

export function onTranslationFailed(
  cb: (p: { id: string; message: string }) => void
): Promise<() => void> {
  return listen<{ id: string; message: string }>("translation-failed", (e) =>
    cb(e.payload)
  );
}

export function onCaptureStarted(cb: () => void): Promise<() => void> {
  return listen("capture-started", () => cb());
}

export function onExpandDashboard(cb: () => void): Promise<() => void> {
  return listen("expand-dashboard", () => cb());
}

export function onSettingsUpdated(cb: () => void): Promise<() => void> {
  return listen("settings-updated", () => cb());
}

export function onHistoryChanged(cb: () => void): Promise<() => void> {
  return listen("history-changed", () => cb());
}

export function onCaptureFailed(
  cb: (message: string) => void
): Promise<() => void> {
  return listen<{ message: string }>("capture-failed", (e) => cb(e.payload.message));
}

export function onLongshotFinished(
  cb: (p: { id?: string; error?: string }) => void
): Promise<() => void> {
  return listen<{ id?: string; error?: string }>("longshot-finished", (e) =>
    cb(e.payload)
  );
}

// ========== 环境判断 ==========
export function isTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export function formatRelativeTime(ts: number): string {
  const diff = Date.now() - ts;
  if (diff < 60_000) return "刚刚";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}分钟前`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}小时前`;
  const d = new Date(ts);
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}
