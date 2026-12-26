import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import TitleBar from "./shared/TitleBar";
import { api, formatRelativeTime, onHistoryChanged, onTranslationFailed, onTranslationUpdated } from "../lib/tauri";
import { listen } from "@tauri-apps/api/event";
import { useHistoryStore } from "../stores/history";

export default function History() {
  const { all, refreshAll, remove, clearAll } = useHistoryStore();
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [confirmClear, setConfirmClear] = useState(false);

  useEffect(() => {
    let disposed = false;
    const refresh = () => {
      if (!disposed) refreshAll(query).catch((e) => {
        if (!disposed) setError(String(e));
      });
    };
    refresh();
    const subscriptions = [
      onHistoryChanged(refresh),
      onTranslationUpdated(refresh),
      onTranslationFailed(refresh),
      listen("tauri://focus", refresh),
    ];
    return () => {
      disposed = true;
      subscriptions.forEach((subscription) => subscription.then((stop) => stop()));
    };
  }, [query, refreshAll]);

  const handleClear = async () => {
    try {
      setError("");
      await clearAll();
      setConfirmClear(false);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="window-frame">
      <div
        className="window-card"
        style={{ background: "var(--lavender-500)" }}
      >
        <TitleBar
          title="翻译历史"
          onClose={() => getCurrentWindow().hide()}
        />

        {/* 搜索框 */}
        <div className="px-4 pb-3 flex gap-2">
          <input
            className="flex-1 text-[12.5px] px-3.5 py-2 rounded-full bg-white/90 outline-none placeholder:text-[var(--lavender-600)] placeholder:opacity-60"
            style={{ color: "var(--lavender-800)" }}
            placeholder="搜索原文或译文…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <button
            className="text-[11.5px] text-white/80 hover:text-white px-2 rounded-full hover:bg-white/15 transition-colors"
            onClick={() => setConfirmClear(true)}
            title="清空历史"
          >
            清空
          </button>
        </div>
        {confirmClear && (
          <div role="alertdialog" aria-label="清空翻译历史" className="px-4 pb-3 text-[12px] text-white">
            <p>确定清空全部翻译历史吗？此操作不可恢复。</p>
            <div className="mt-2 flex gap-2">
              <button className="btn-pill" onClick={handleClear}>确认清空</button>
              <button className="btn-pill" onClick={() => setConfirmClear(false)}>取消</button>
            </div>
          </div>
        )}

        {/* 列表 */}
        {error && <p role="alert" className="px-4 pb-2 text-[12px] text-white">{error}</p>}
        <div className="flex-1 min-h-0 overflow-y-auto px-4 pb-4 flex flex-col gap-2">
          {all.length === 0 ? (
            <div className="text-center text-[12px] text-white/50 py-10">
              {query ? "没有匹配的记录" : "暂无翻译历史"}
            </div>
          ) : (
            all.map((r) => (
              <div key={r.id} className="card-white px-4 py-2.5 group relative">
                <button
                  className="w-full text-left"
                  onClick={async () => {
                    setBusy(true);
                    try {
                      setError("");
                      await api.openResultWindow(r.id);
                    } catch (e) {
                      setError(String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                  disabled={busy}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[12.5px] text-[var(--lavender-800)] font-medium truncate">
                      {r.sourceText || "(无文字)"}
                    </span>
                    <span className="text-[10.5px] text-[var(--lavender-600)] shrink-0">
                      {formatRelativeTime(r.timestamp)}
                    </span>
                  </div>
                  <div className="text-[12px] text-[var(--lavender-600)] truncate mt-0.5">
                    {r.translatedText || "翻译失败"}
                  </div>
                  <div className="text-[10px] text-[var(--lavender-600)] opacity-70 mt-0.5">
                    {r.sourceLang} → {r.targetLang} · {r.engine}
                  </div>
                </button>
                <button
                  className="absolute top-2 right-2 w-5 h-5 rounded-full bg-[var(--lavender-100)] text-[11px] leading-none flex items-center justify-center text-[var(--lavender-700)] hover:bg-[var(--color-error)] hover:text-white transition-colors"
                  title="删除此记录"
                  aria-label="删除此记录"
                  onClick={async () => {
                    setError("");
                    try {
                      await remove(r.id);
                    } catch (e) {
                      setError(String(e));
                    }
                  }}
                >
                  ✕
                </button>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
