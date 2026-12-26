import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import TitleBar from "./shared/TitleBar";
import { api, onSettingsUpdated, onTranslationFailed, onTranslationUpdated } from "../lib/tauri";
import { useSettingsStore } from "../stores/settings";
import type { TranslationRecord } from "../lib/types";

type Status = "loading" | "done" | "error";

export default function ResultWindow({ id }: { id: string }) {
  const { config, load: loadSettings } = useSettingsStore();
  const [record, setRecord] = useState<TranslationRecord | null>(null);
  const [status, setStatus] = useState<Status>("loading");
  const [errorMsg, setErrorMsg] = useState("");
  const [thumb, setThumb] = useState<string | null>(null);
  const [thumbLarge, setThumbLarge] = useState(false);
  const [editing, setEditing] = useState(false);
  const [editText, setEditText] = useState("");
  const [copied, setCopied] = useState(false);
  const [actionError, setActionError] = useState("");
  const [speaking, setSpeaking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [pinned, setPinned] = useState(false);
  const win = getCurrentWindow();

  useEffect(() => {
    loadSettings().then(() => {
      const cfg = useSettingsStore.getState().config;
      if (cfg.resultWindowAlwaysOnTop) {
        win.setAlwaysOnTop(true).then(() => setPinned(true)).catch(() => {});
        // 延迟重试兜底（窗口完全初始化后再设一次，Windows 置顶偶发丢失）
        setTimeout(() => {
          win.setAlwaysOnTop(true).then(() => setPinned(true)).catch(() => {});
        }, 600);
      }
    });
    let disposed = false;
    let receivedEvent = false;
    const refresh = async () => {
      const rec = await api.getTranslation(id);
      if (disposed) return;
      if (!receivedEvent) {
        setRecord(rec);
        if (!rec || rec.errorMessage) {
          setErrorMsg(rec?.errorMessage ?? "记录不存在");
          setStatus("error");
        } else {
          setStatus(rec.translatedText ? "done" : "loading");
        }
      }
      if (rec?.screenshotPath) {
        const b64 = await api
          .getScreenshotBase64(id)
          .catch(() => null);
        if (b64 && !disposed) setThumb(b64);
      }
    };

    const updates = onTranslationUpdated(({ id: eid, record: rec, thumb: t }) => {
      if (disposed || eid !== id) return;
      receivedEvent = true;
      setRecord(rec);
      setStatus(rec.translatedText ? "done" : "error");
      if (!rec.translatedText) setErrorMsg("翻译失败，请重试");
      if (t) setThumb(t);
    });

    const failures = onTranslationFailed(({ id: eid, message }) => {
      if (disposed || eid !== id) return;
      receivedEvent = true;
      setStatus("error");
      setErrorMsg(message);
      api.getTranslation(id).then((rec) => {
        if (rec && !disposed) setRecord(rec);
      }).catch(() => {});
    });

    const settings = onSettingsUpdated(() => loadSettings());
    Promise.all([updates, failures]).then(refresh).catch((e) => {
      if (disposed || receivedEvent) return;
      setErrorMsg(String(e));
      setStatus("error");
    });

    return () => {
      disposed = true;
      for (const subscription of [updates, failures, settings]) {
        subscription.then((stop) => stop()).catch(() => {});
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

  const retranslate = useCallback(async () => {
    setBusy(true);
    setStatus("loading");
    try {
      const rec = await api.retranslate(id);
      setRecord(rec);
      setStatus(rec.translatedText ? "done" : "error");
      if (!rec.translatedText) setErrorMsg("翻译失败，请重试");
    } catch (e) {
      setStatus("error");
      setErrorMsg(String(e));
    } finally {
      setBusy(false);
    }
  }, [id]);

  const saveEdit = useCallback(async () => {
    const text = editText.trim();
    if (!text) return;
    setBusy(true);
    setEditing(false);
    setStatus("loading");
    try {
      const rec = await api.editSource(id, text);
      setRecord(rec);
      setStatus(rec.translatedText ? "done" : "error");
      if (!rec.translatedText) setErrorMsg("翻译失败，请重试");
    } catch (e) {
      setStatus("error");
      setErrorMsg(String(e));
      setEditing(true);
    } finally {
      setBusy(false);
    }
  }, [editText, id]);

  const copy = async () => {
    const text = record?.translatedText || record?.sourceText || "";
    if (!text) return;
    setActionError("");
    try {
      await api.copyText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e) {
      setActionError(`复制失败：${e}`);
    }
  };

  const togglePin = async () => {
    const next = !pinned;
    try {
      await win.setAlwaysOnTop(next);
      setPinned(next);
    } catch (e) {
      setActionError(`无法更改置顶状态：${e}`);
    }
  };

  const speak = async () => {
    if (!record?.translatedText || speaking) return;
    setActionError("");
    setSpeaking(true);
    try {
      await api.speak(record.translatedText, record.targetLang);
    } catch (e) {
      setActionError(String(e));
    } finally {
      setSpeaking(false);
    }
  };

  const useArtistic = config.useArtisticFont;

  return (
    <div className="window-frame">
      <div
        className="window-card animate-result-pop"
        style={{
          background:
            "linear-gradient(160deg, var(--lavender-400) 0%, var(--lavender-300) 100%)",
        }}
      >
        <TitleBar
          title="随心翻 Translation"
          onTogglePin={togglePin}
          pinned={pinned}
          onClose={() => getCurrentWindow().destroy()}
        />

        <div className="flex-1 min-h-0 flex flex-col px-5 pb-4 overflow-hidden">
          {/* 截图缩略图（可点击放大，R2 保险A） */}
          {thumb && (
            <button
              className="mb-2 self-start rounded-lg overflow-hidden shadow-card transition-transform hover:scale-105"
              style={{ maxWidth: 100 }}
              onClick={() => setThumbLarge((v) => !v)}
              title="查看截图"
            >
              <img
                src={`data:image/jpeg;base64,${thumb}`}
                alt="截图缩略图"
                draggable={false}
                style={{ width: "100%", display: "block" }}
              />
            </button>
          )}

          {/* 原文区 */}
          <div className="mb-1.5 flex items-center gap-1.5 shrink-0">
            <span className="text-[11px] font-semibold tracking-wide text-[var(--lavender-700)]">
              Source · Original
            </span>
            {!editing && !busy && status !== "loading" && record && (
              <button
                className="text-[10px] text-[var(--lavender-600)] underline decoration-dotted hover:text-[var(--lavender-800)]"
                onClick={() => {
                  setEditText(record.sourceText);
                  setEditing(true);
                }}
                title="点击编辑识别结果（OCR 修正）"
              >
                编辑
              </button>
            )}
          </div>

          {editing ? (
            <div className="shrink-0">
              <textarea
                className="w-full text-[13px] leading-relaxed p-3 rounded-[var(--radius-sm)] bg-white/90 outline-none resize-none"
                style={{
                  border: "2px solid var(--lavender-500)",
                  height: 88,
                  fontFamily: "var(--font-ui)",
                  color: "var(--lavender-800)",
                }}
                value={editText}
                onChange={(e) => setEditText(e.target.value)}
                autoFocus
              />
              <div className="flex gap-2 mt-1.5 justify-end">
                <button
                  className="btn-pill !py-1 !px-3 !text-[12px] !bg-[var(--lavender-800)] !text-white"
                  onClick={saveEdit}
                >
                  ✓ 确认并重新翻译
                </button>
                <button
                  className="btn-pill !py-1 !px-3 !text-[12px]"
                  onClick={() => setEditing(false)}
                >
                  ✕ 取消编辑
                </button>
              </div>
            </div>
          ) : (
            <div
              className="rounded-[var(--radius-sm)] bg-[rgba(255,255,255,0.85)] px-4 py-3 overflow-y-auto shrink-0 text-selectable"
              style={{ maxHeight: "38%", fontFamily: "var(--font-ui)" }}
            >
              <span className="text-[13px] leading-relaxed whitespace-pre-wrap break-words text-[var(--lavender-800)]">
                {record?.sourceText || "…"}
              </span>
            </div>
          )}

          {/* ✦ 分隔符 */}
          <div className="flex items-center justify-center py-1.5 shrink-0">
            <span className="text-[var(--lavender-700)] text-[13px]">✦</span>
          </div>

          {/* 译文区 */}
          <div className="mb-1.5 shrink-0">
            <span className="text-[11px] font-semibold tracking-wide text-[var(--lavender-700)]">
              Translation · 译文
            </span>
          </div>
          <div
            className="flex-1 min-h-0 rounded-[var(--radius-sm)] bg-white px-4 py-3 overflow-y-auto shadow-card text-selectable"
            style={{ fontFamily: useArtistic ? "var(--font-artistic)" : "var(--font-ui)" }}
          >
            {status === "loading" ? (
              <div className="h-full flex flex-col items-center justify-center gap-2.5 text-[var(--lavender-600)]">
                <span className="text-[18px] animate-pulse-soft">✦</span>
                <span className="text-[12px] animate-pulse-soft">翻译中…</span>
              </div>
            ) : status === "error" ? (
              <div className="h-full flex flex-col items-center justify-center gap-2.5 text-center px-3">
                <span className="text-[22px]">🌧️</span>
                <span className="text-[12.5px] text-[var(--lavender-600)] leading-5">
                  {errorMsg}
                </span>
                <button
                  className="btn-pill !py-1.5 !px-4 !text-[12px] !bg-[var(--lavender-800)] !text-white"
                  disabled={busy || !record?.sourceText}
                  onClick={retranslate}
                >
                  重试
                </button>
              </div>
            ) : (
              <span className="text-[14px] leading-relaxed whitespace-pre-wrap break-words text-[var(--lavender-800)]">
                {record?.translatedText}
              </span>
            )}
          </div>

          {/* 操作按钮 */}
          {actionError && <p role="alert" className="pt-2 text-[12px]">{actionError}</p>}
          <div className="flex items-center justify-center gap-2.5 pt-3 shrink-0">
            <button className="btn-pill !py-1.5 !px-4 !text-[12px]" disabled={!record?.translatedText && !record?.sourceText} onClick={copy}>
              {copied ? "✓ 已复制" : "📋 复制"}
            </button>
            <button
              className="btn-pill !py-1.5 !px-4 !text-[12px]"
              disabled={busy || !record?.sourceText}
              onClick={retranslate}
            >
              🔄 重译
            </button>
            <button
              className="btn-pill !py-1.5 !px-4 !text-[12px]"
              disabled={!record?.translatedText || speaking}
              onClick={speak}
              title="朗读译文"
            >
              {speaking ? "📢 朗读中…" : "📢 朗读"}
            </button>
          </div>
        </div>

        {/* 缩略图放大预览 */}
        {thumbLarge && thumb && (
          <div
            className="absolute inset-0 z-20 bg-black/60 flex items-center justify-center p-6"
            onClick={() => setThumbLarge(false)}
          >
            <img
              src={`data:image/jpeg;base64,${thumb}`}
              alt="截图大图"
              draggable={false}
              style={{
                maxWidth: "100%",
                maxHeight: "100%",
                borderRadius: 8,
                boxShadow: "0 12px 48px rgba(0,0,0,0.4)",
              }}
            />
          </div>
        )}
      </div>
    </div>
  );
}
