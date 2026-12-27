import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface UpdateStatus {
  current: string;
  latest: string | null;
  available: boolean;
  notes: string;
  hasInstaller: boolean;
}

export function useUpdates(automatic = false) {
  const [status, setStatus] = useState<UpdateStatus>();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const pending = useRef(false);

  const check = useCallback(async () => {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setMessage("");
    try {
      setStatus(await invoke<UpdateStatus>("check_update"));
    } catch (error) {
      setMessage(String(error));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    const subscription = listen<UpdateStatus>("update-checked", ({ payload }) => {
      if (active) {
        setStatus(payload);
        setMessage("");
      }
    });
    subscription.then(async () => {
      if (!active) return;
      const cached = await invoke<UpdateStatus>("update_status");
      if (active) setStatus(previous => previous?.latest ? previous : cached);
    }).catch(() => { if (active) setMessage("读取版本失败，请重新检查"); });
    // 仅主窗口负责定时检查，避免多个 WebView 重复访问 GitHub。
    const first = automatic ? setTimeout(check, 3000) : undefined;
    const timer = automatic ? setInterval(check, 6 * 60 * 60 * 1000) : undefined;
    return () => {
      active = false;
      clearTimeout(first);
      clearInterval(timer);
      subscription.then(stop => stop()).catch(() => {});
    };
  }, [automatic, check]);

  return { status, busy, check, message, setMessage };
}

export default function SoftwareUpdate() {
  const { status, busy, check, message, setMessage } = useUpdates();
  const open = async (download: boolean) => {
    try {
      await invoke("open_update", { download });
      setMessage(download ? "已打开浏览器。下载完成后，请退出随心翻并安装新版。" : "");
    } catch (error) {
      setMessage(String(error));
    }
  };

  return (
    <section aria-label="软件更新" className="card-white mx-5 mb-2 px-3.5 py-3 text-[12px] text-[var(--lavender-800)]">
      <div className="flex items-center justify-between gap-2">
        <div>
          <h2 className="font-semibold text-[13px]">软件更新 {status && <span className="font-normal">· 当前 v{status.current}</span>}</h2>
          <p aria-live="polite" className="mt-1">
            {status?.available ? `发现新版本 v${status.latest}` : busy ? "正在连接 GitHub…" :
              message ? null : status?.latest ? "已是最新版本" : "启动时和每 6 小时自动检查"}
          </p>
        </div>
        <button onClick={check} disabled={busy} className="btn-pill primary shrink-0 !text-[12px]">
          {busy ? "检查中…" : "检查更新"}
        </button>
      </div>
      {status?.available && (
        <>
          {status.notes && <p className="mt-2 max-h-24 overflow-y-auto whitespace-pre-wrap break-words select-text leading-5">{status.notes}</p>}
          <div className="mt-2 flex items-center gap-3">
            {status.hasInstaller && <button className="btn-pill primary !text-[12px]" onClick={() => open(true)}>下载新版 ↗</button>}
            <button className="underline" onClick={() => open(false)}>查看发布页 ↗</button>
          </div>
        </>
      )}
      {message && <p role="status" className="mt-1">{message} {!status?.available && <button className="underline" onClick={() => open(false)}>查看发布页 ↗</button>}</p>}
    </section>
  );
}
