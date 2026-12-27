import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import TitleBar from "./shared/TitleBar";
import SoftwareUpdate from "./SoftwareUpdate";
import { api } from "../lib/tauri";
import { useSettingsStore } from "../stores/settings";
import { SOURCE_LANGS, TARGET_LANGS, DEFAULT_CONFIG, type UserConfig } from "../lib/types";

const VALID_CODES = /^(Key[A-Z]|Digit[0-9]|F[1-9]|F1[0-2])$/;
const VALID_KEYS = /^([A-Z0-9]|F[1-9]|F1[0-2])$/;

export default function Settings() {
  const { load, save } = useSettingsStore();
  const [draft, setDraft] = useState<UserConfig>(DEFAULT_CONFIG);
  const [recording, setRecording] = useState(false);
  const [shortcutError, setShortcutError] = useState("");
  const [saved, setSaved] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState("");

  useEffect(() => {
    load().then(() => {
      setDraft(useSettingsStore.getState().config);
    });
  }, [load]);

  const persist = async (next: UserConfig) => {
    setSaving(true);
    setSaveError("");
    try {
      const {
        dashboardPosition,
        dashboardSize,
        dashboardCollapsed,
        ...preferences
      } = next;
      await save(preferences);
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
    } catch (e) {
      setSaved(false);
      setSaveError(`设置保存失败：${e}`);
    } finally {
      setSaving(false);
    }
  };

  const patch = (p: Partial<UserConfig>) => {
    setSaved(false);
    setDraft((current) => ({ ...current, ...p }));
  };

  const handleReset = () => {
    const next = { ...DEFAULT_CONFIG };
    setDraft(next);
    persist(next);
    setShortcutError("");
  };

  const startRecord = async () => {
    setShortcutError("");
    try {
      await api.suspendShortcut();
      setRecording(true);
    } catch (e) {
      setShortcutError(`无法开始录制：${e}`);
    }
  };

  const stopRecord = async () => {
    setRecording(false);
    try {
      await api.resumeShortcut();
    } catch (e) {
      setShortcutError(`恢复快捷键失败：${e}`);
    }
  };

  useEffect(() => {
    if (!recording) return;
    const onKey = async (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        await stopRecord();
        return;
      }
      if (!e.ctrlKey && !e.altKey) return; // 必须含修饰键
      const key = VALID_CODES.test(e.code) ? e.code.replace(/^(Key|Digit)/, "") : e.key.toUpperCase();
      if (!VALID_KEYS.test(key) || e.repeat) return;
      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      parts.push(key);
      const combo = parts.join("+");
      try {
        await api.setShortcut(combo);
        setDraft((current) => ({ ...current, shortcutKey: combo }));
      } catch (err) {
        setShortcutError(`快捷键注册失败：${err}`);
      }
      await stopRecord();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recording]);

  const sectionTitle = (icon: string, text: string) => (
    <div className="flex items-center gap-2 mb-2 mt-4 first:mt-0">
      <span className="text-[14px]">{icon}</span>
      <span
        className="text-[13px] font-semibold text-[var(--lavender-700)]"
        style={{ fontFamily: "var(--font-artistic)" }}
      >
        {text}
      </span>
    </div>
  );

  const radio = (
    label: string,
    desc: string,
    checked: boolean,
    disabled: boolean,
    onSelect: () => void
  ) => (
    <button
      className={`w-full text-left px-3.5 py-2.5 rounded-xl transition-colors flex items-start gap-2.5 ${
        checked ? "bg-[var(--lavender-50)]" : "hover:bg-[var(--lavender-50)]"
      } ${disabled ? "opacity-50 cursor-not-allowed" : ""}`}
      disabled={disabled}
      onClick={onSelect}
    >
      <span
        className="mt-0.5 w-4 h-4 rounded-full border-2 flex items-center justify-center shrink-0"
        style={{ borderColor: "var(--lavender-600)" }}
      >
        {checked && (
          <span
            className="w-2 h-2 rounded-full"
            style={{ background: "var(--lavender-700)" }}
          />
        )}
      </span>
      <span>
        <span
          className={`block text-[13px] ${checked ? "font-bold" : "font-medium"} text-[var(--lavender-800)]`}
        >
          {label}
        </span>
        <span className="block text-[11px] text-[var(--lavender-600)]">
          {desc}
        </span>
      </span>
    </button>
  );

  const toggle = (
    label: string,
    checked: boolean,
    onChange: (v: boolean) => void
  ) => (
    <button
      className="w-full px-3.5 py-2 rounded-xl hover:bg-[var(--lavender-50)] transition-colors flex items-center justify-between"
      onClick={() => onChange(!checked)}
    >
      <span className="text-[13px] text-[var(--lavender-800)]">{label}</span>
      <span
        className="w-9 h-5 rounded-full relative transition-colors"
        style={{ background: checked ? "var(--lavender-600)" : "#d8d3e2" }}
      >
        <span
          className="absolute top-0.5 w-4 h-4 rounded-full bg-white shadow transition-all"
          style={{ left: checked ? 18 : 2 }}
        />
      </span>
    </button>
  );

  const inputRow = (
    label: string,
    value: string,
    placeholder: string,
    onChange: (v: string) => void,
    type = "text"
  ) => (
    <div className="flex items-center justify-between gap-3 py-1">
      <span className="text-[12px] text-[var(--lavender-600)] shrink-0">{label}</span>
      <input
        type={type}
        className="flex-1 min-w-0 text-[12.5px] px-3 py-1.5 rounded-lg bg-[var(--lavender-50)] text-[var(--lavender-800)] outline-none border border-[var(--lavender-100)] focus:border-[var(--lavender-500)]"
        style={{ fontFamily: "var(--font-ui)" }}
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );

  return (
    <div className="window-frame">
      <div
        className="window-card"
        style={{ background: "var(--lavender-500)" }}
      >
        <TitleBar
          title="Settings · 设置"
          onClose={async () => {
            if (recording) await stopRecord();
            await getCurrentWindow().hide();
          }}
        />

        <SoftwareUpdate />
        <div className="flex-1 min-h-0 overflow-y-auto px-5 pb-4">
          {/* 快捷键 */}
          {sectionTitle("⌨️", "快捷键")}
          <div className="card-white p-3">
            <div className="flex items-center justify-between gap-3">
              <span className="text-[12px] text-[var(--lavender-600)]">
                截图翻译
              </span>
              {recording && (
                <input
                  autoFocus
                  readOnly
                  aria-label="录制快捷键"
                  value="请按下新快捷键…"
                  className="w-36 px-2 py-1.5 rounded-lg text-[12.5px] bg-[var(--lavender-700)] text-white"
                />
              )}
              <button
                className={`px-3.5 py-1.5 rounded-lg text-[12.5px] font-medium transition-all ${
                  recording
                    ? "bg-[var(--lavender-700)] text-white animate-pulse-soft"
                    : "bg-[var(--lavender-50)] text-[var(--lavender-800)] hover:bg-[var(--lavender-100)]"
                }`}
                onClick={recording ? stopRecord : startRecord}
                disabled={saving}
              >
                {recording ? "取消录制" : `${draft.shortcutKey}  ✏️`}
              </button>
            </div>
            {shortcutError && (
              <div className="mt-2 text-[11px] text-[var(--color-error)]">
                {shortcutError}
              </div>
            )}
          </div>

          {/* 翻译引擎 */}
          {sectionTitle("🌐", "翻译引擎")}
          <div className="card-white p-1.5 flex flex-col gap-0.5">
            {radio(
              "Google Translate",
              "推荐，质量最佳；自动走系统代理，失败时降级备用引擎",
              draft.defaultEngine === "google",
              false,
              () => patch({ defaultEngine: "google" })
            )}
            {radio(
              "MyMemory",
              "免费直连备用引擎，无需代理",
              draft.defaultEngine === "mymemory",
              false,
              () => patch({ defaultEngine: "mymemory" })
            )}
            {radio(
              "自定义 AI 大模型",
              "OpenAI 兼容接口（下方配置），质量最佳",
              draft.defaultEngine === "custom",
              false,
              () => patch({ defaultEngine: "custom" })
            )}
          </div>

          {/* AI 大模型接口 */}
          {sectionTitle("🔌", "AI 大模型接口（OpenAI 兼容）")}
          <div className="card-white p-3 flex flex-col">
            {inputRow(
              "接口地址",
              draft.customAiBaseUrl,
              "https://api.openai.com/v1",
              (v) => patch({ customAiBaseUrl: v })
            )}
            {inputRow(
              "API Key",
              draft.customAiApiKey,
              "sk-...",
              (v) => patch({ customAiApiKey: v }),
              "password"
            )}
            {inputRow(
              "模型名",
              draft.customAiModel,
              "gpt-4o-mini",
              (v) => patch({ customAiModel: v })
            )}
            <div className="text-[10.5px] text-[var(--lavender-600)] mt-1.5 leading-4">
              兼容 OpenAI Chat Completions 格式（如 OpenAI / DeepSeek / 通义千问 / Kimi
              等），密钥只保存在本机配置文件中。
            </div>
          </div>

          {/* 语言 */}
          {sectionTitle("🗣️", "语言")}
          <div className="card-white p-3 flex gap-3">
            <div className="flex-1">
              <div className="text-[11px] text-[var(--lavender-600)] mb-1">
                源语言
              </div>
              <select
                className="w-full text-[12.5px] p-2 rounded-lg bg-[var(--lavender-50)] text-[var(--lavender-800)] outline-none border border-[var(--lavender-100)] focus:border-[var(--lavender-500)]"
                value={draft.defaultSourceLang}
                onChange={(e) => patch({ defaultSourceLang: e.target.value })}
              >
                {SOURCE_LANGS.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.label}
                  </option>
                ))}
              </select>
            </div>
            <div className="flex-1">
              <div className="text-[11px] text-[var(--lavender-600)] mb-1">
                目标语言
              </div>
              <select
                className="w-full text-[12.5px] p-2 rounded-lg bg-[var(--lavender-50)] text-[var(--lavender-800)] outline-none border border-[var(--lavender-100)] focus:border-[var(--lavender-500)]"
                value={draft.defaultTargetLang}
                onChange={(e) => patch({ defaultTargetLang: e.target.value })}
              >
                {TARGET_LANGS.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* 窗口与外观 */}
          {sectionTitle("🪟", "窗口与外观")}
          <div className="card-white p-1.5 flex flex-col">
            {toggle("主浮窗置顶 (Always on Top)", draft.dashboardAlwaysOnTop, (v) =>
              patch({ dashboardAlwaysOnTop: v })
            )}
            {toggle("翻译结果窗口默认置顶", draft.resultWindowAlwaysOnTop, (v) =>
              patch({ resultWindowAlwaysOnTop: v })
            )}
            {toggle("开机自启", draft.autoStart, (v) => patch({ autoStart: v }))}
            {toggle("翻译结果使用艺术字体", draft.useArtisticFont, (v) =>
              patch({ useArtisticFont: v })
            )}
          </div>

          {/* OCR */}
          {sectionTitle("🤖", "OCR 设置")}
          <div className="card-white p-1.5 flex flex-col gap-0.5">
            <p className="px-3.5 py-2.5 text-[13px] text-[var(--lavender-800)]">
              使用系统内置 OCR 离线识别
            </p>
          </div>
        </div>

        {/* 底部按钮 */}
        {saveError && <p role="alert" className="px-5 pb-2 text-[12px] text-white">{saveError}</p>}
        <div className="px-5 pb-4 pt-2 border-t border-white/20 flex gap-2.5">
          <button
            className="btn-pill primary flex-1 justify-center"
            disabled={saving || recording}
            onClick={() => persist(draft)}
          >
            {saved ? "✓ 已保存" : "保存设置"}
          </button>
          <button className="btn-pill flex-1 justify-center" disabled={saving || recording} onClick={handleReset}>
            恢复默认
          </button>
        </div>
      </div>
    </div>
  );
}
