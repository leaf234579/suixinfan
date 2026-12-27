import { useEffect, useRef, useState } from "react";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import TitleBar from "./shared/TitleBar";
import {
  api,
  formatRelativeTime,
  onCaptureFailed,
  onExpandDashboard,
  onHistoryChanged,
  onLongshotFinished,
  onSettingsUpdated,
  onTranslationFailed,
  onTranslationUpdated,
} from "../lib/tauri";
import { useHistoryStore } from "../stores/history";
import { useSettingsStore } from "../stores/settings";
import Ball3D from "./Ball3D";
import { useUpdates } from "./SoftwareUpdate";

const BALL_W = 72; // 折叠后窗口宽度（逻辑 px，球体 ≈ 快捷方式图标大小）
const BALL_H = 84; // 折叠后窗口高度（标语 + 球）

export default function Dashboard() {
  const { status: update } = useUpdates(true);
  const { config, load: loadSettings, save: saveSettings } = useSettingsStore();
  const { recent, refreshRecent } = useHistoryStore();
  const [status, setStatus] = useState("准备就绪");
  const [collapsed, setCollapsed] = useState<boolean | null>(null);
  const statusTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const collapsedRef = useRef(false);
  const fullStateRef = useRef<{
    pos: { x: number; y: number };
    size: { width: number; height: number };
  } | null>(null);

  const win = getCurrentWindow();

  // ============ 折叠 / 展开 ============

  const collapseToBall = async () => {
    if (collapsedRef.current) return;
    try {
      const pos = await win.outerPosition();
      const outer = await win.outerSize();
      const size = await win.innerSize();
      // 记住面板位置/大小；球出现在面板中心
      fullStateRef.current = { pos, size };
      const scale = await win.scaleFactor();
      const ballX = pos.x + Math.round((outer.width - BALL_W * scale) / 2);
      const ballY = pos.y + Math.round((outer.height - BALL_H * scale) / 2);
      await win.setResizable(false);
      await win.setMinSize(new LogicalSize(BALL_W, BALL_H));
      await win.setSize(new LogicalSize(BALL_W, BALL_H));
      await win.setPosition(new PhysicalPosition(ballX, ballY));
      collapsedRef.current = true;
      setCollapsed(true);
      await saveSettings({ dashboardCollapsed: true });
      // 记住球的位置（不覆盖面板尺寸）
      await api.saveDashboardPosition({ x: ballX, y: ballY });
    } catch (e) {
      console.error(e);
    }
  };

  const expandFromBall = async () => {
    if (!collapsedRef.current) return;
    try {
      const ballPos = await win.outerPosition();
      const target = fullStateRef.current;
      const settings = await api.getSettings();
      const size = target?.size ?? settings.dashboardSize;
      await win.setResizable(true);
      await win.setMinSize(new LogicalSize(320, 400));
      await win.setSize(size ? new PhysicalSize(size.width, size.height) : new LogicalSize(360, 520));
      await win.setPosition(new PhysicalPosition(target?.pos.x ?? ballPos.x, target?.pos.y ?? ballPos.y));
      collapsedRef.current = false;
      setCollapsed(false);
      await saveSettings({ dashboardCollapsed: false });
    } catch (e) {
      console.error(e);
    }
  };

  useEffect(() => {
    loadSettings().then(() => {
      const cfg = useSettingsStore.getState().config;
      collapsedRef.current = !!cfg.dashboardCollapsed;
      setCollapsed(!!cfg.dashboardCollapsed);
      if (cfg.dashboardCollapsed) {
        // 启动即为悬浮球形态
        win.setResizable(false);
        win.setMinSize(new LogicalSize(BALL_W, BALL_H));
        win.setSize(new LogicalSize(BALL_W, BALL_H));
      }
    });
    refreshRecent();
    let un1: (() => void) | undefined;
    let un2: (() => void) | undefined;
    let un3: (() => void) | undefined;
    let un4: (() => void) | undefined;
    let un5: (() => void) | undefined;
    let un6: (() => void) | undefined;
    let un7: (() => void) | undefined;
    let unSettings: (() => void) | undefined;
    let unHistory: (() => void) | undefined;
    onTranslationUpdated(() => refreshRecent()).then((u) => (un1 = u));
    onTranslationFailed(() => refreshRecent()).then((u) => (un2 = u));
    onSettingsUpdated(() => loadSettings()).then((u) => (unSettings = u));
    onHistoryChanged(() => refreshRecent()).then((u) => (unHistory = u));
    // 截图失败（含快捷键触发）→ 主浮窗状态栏显示原因
    onCaptureFailed((msg) => flashStatus(`截图失败：${msg}`)).then((u) => (un6 = u));
    // 长截图结果（托盘入口触发时主浮窗可能已隐藏，恢复后展示）
    onLongshotFinished((p) => {
      if (p.id) flashStatus("长截图已进入翻译");
      else if (p.error) flashStatus(`长截图失败：${p.error}`);
    }).then((u) => (un7 = u));
    // 托盘双击 → 展开
    onExpandDashboard(() => {
      if (collapsedRef.current) expandFromBall();
    }).then((u) => (un5 = u));
    // 窗口位置/大小记忆（防抖后持久化）
    let moveTimer: ReturnType<typeof setTimeout> | null = null;
    try {
      win.onMoved(() => {
        if (moveTimer) clearTimeout(moveTimer);
        moveTimer = setTimeout(() => persistWindowState(), 600);
      }).then((u) => (un3 = u));
      win.onResized(() => {
        if (moveTimer) clearTimeout(moveTimer);
        moveTimer = setTimeout(() => persistWindowState(), 600);
      }).then((u) => (un4 = u));
    } catch (e) {
      console.error(e);
    }
    async function persistWindowState() {
      try {
        // 隐藏时坐标是脏值必须过滤
        if (!(await win.isVisible())) return;
        const pos = await win.outerPosition();
        if (pos.x < -10000 || pos.y < -10000 || pos.x > 30000 || pos.y > 30000) return;
        // 悬浮球形态：只记住球的位置，不覆盖面板尺寸
        if (collapsedRef.current) {
          await api.saveDashboardPosition({ x: pos.x, y: pos.y });
          return;
        }
        const size = await win.innerSize();
        if (size.width < 300 || size.height < 300 || size.width > 2000 || size.height > 2000) return;
        // 窗口主体至少 60% 在某个显示器内才保存（防止半屏外的脏位置）
        const mon = await currentMonitor();
        if (mon) {
          const mLeft = mon.position.x;
          const mTop = mon.position.y;
          const mRight = mLeft + mon.size.width;
          const mBottom = mTop + mon.size.height;
          const visibleW = Math.min(pos.x + size.width, mRight) - Math.max(pos.x, mLeft);
          const visibleH = Math.min(pos.y + size.height, mBottom) - Math.max(pos.y, mTop);
          if (visibleW < size.width * 0.6 || visibleH < size.height * 0.4) return;
        }
        await api.saveDashboardState(
          { x: pos.x, y: pos.y },
          { width: size.width, height: size.height }
        );
      } catch (e) {
        console.error(e);
      }
    }
    return () => {
      un1?.();
      un2?.();
      un3?.();
      un4?.();
      un5?.();
      un6?.();
      un7?.();
      unSettings?.();
      unHistory?.();
      if (moveTimer) clearTimeout(moveTimer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const flashStatus = (msg: string) => {
    setStatus(msg);
    if (statusTimer.current) clearTimeout(statusTimer.current);
    statusTimer.current = setTimeout(() => setStatus("准备就绪"), 3000);
  };

  const handleCapture = async () => {
    try {
      await api.startCapture();
    } catch (e) {
      flashStatus(`截图失败：${e}`);
    }
  };

  const handlePaste = async () => {
    flashStatus("正在翻译剪贴板内容…");
    try {
      await api.pasteTranslate();
    } catch (e) {
      flashStatus(`粘贴翻译失败：${e}`);
    }
  };

  const handleLongShot = async () => {
    flashStatus("长截图翻译进行中…（主浮窗将暂时隐藏）");
    try {
      await api.longScreenshotTranslate();
      flashStatus("长截图已进入翻译");
    } catch (e) {
      if (statusTimer.current) clearTimeout(statusTimer.current);
      setStatus(`长截图失败：${e}`);
    }
  };

  const handleReopen = async (id: string) => {
    try {
      await api.openResultWindow(id);
    } catch (e) {
      console.error(e);
    }
  };

  // ============ 悬浮球形态（3D 模型，加载失败自动回退 2D 猫球） ============
  if (collapsed) {
    return <Ball3D onExpand={expandFromBall} />;
  }

  return (
    <div className="window-frame">
      <div
        className="window-card"
        style={{
          background: "var(--lavender-500)",
          opacity: Math.min(Math.max(config.windowOpacity, 0.7), 1),
        }}
      >
        <TitleBar
          title="随心翻 Translation"
          onMinimize={() => win.minimize()}
          onCollapse={collapseToBall}
          onClose={() => api.hideToTray()}
        />

        {/* 状态提示 */}
        <div className="px-5 pb-2 flex items-center gap-2">
          <span className="text-white/90">✦</span>
          <span className="text-[12px] text-white/80">{status}</span>
          {update?.available && (
            <button
              className="ml-auto shrink-0 rounded-full bg-white px-2 py-1 text-[11px] font-semibold text-[var(--lavender-800)]"
              onClick={() => api.openSettings()}
            >
              新版本 v{update.latest} →
            </button>
          )}
        </div>

        {/* CTA 卡片 */}
        <div className="px-4">
          <button
            className="w-full card-white py-7 flex flex-col items-center gap-2 transition-all duration-150 hover:-translate-y-px hover:shadow-[0_6px_20px_rgba(107,91,127,0.22)] active:scale-[0.98]"
            onClick={handleCapture}
          >
            <span className="text-[26px] leading-none">📸</span>
            <span className="text-[14px] font-semibold text-[var(--lavender-800)]">
              开始截图翻译
            </span>
            <span className="text-[11px] text-[var(--lavender-600)] bg-[var(--lavender-50)] rounded-full px-3 py-0.5">
              {config.shortcutKey}
            </span>
          </button>
        </div>

        {/* 最近翻译 */}
        <div className="flex-1 min-h-0 flex flex-col px-4 mt-4">
          <div className="flex items-center justify-between mb-2 px-1">
            <span className="text-[12px] font-semibold text-white/80">
              最近翻译
            </span>
            <button
              className="text-[11px] text-white/60 hover:text-white/90 transition-colors"
              onClick={() => api.openHistory()}
            >
              查看全部 →
            </button>
          </div>
          <div className="flex-1 min-h-0 overflow-y-auto flex flex-col gap-2 pb-2">
            {recent.length === 0 ? (
              <div className="text-center text-[12px] text-white/50 py-8 leading-6">
                还没有翻译记录
                <br />
                按下 {config.shortcutKey} 开始第一次翻译 ✨
              </div>
            ) : (
              recent.map((r) => (
                <button
                  key={r.id}
                  className="card-white text-left px-4 py-2.5 transition-all duration-150 hover:-translate-y-px active:scale-[0.98]"
                  onClick={() => handleReopen(r.id)}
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
                </button>
              ))
            )}
          </div>
        </div>

        {/* 底部工具栏 */}
        <div className="px-4 pb-4 pt-2 border-t border-white/20 flex items-center justify-around">
          <button
            className="flex flex-col items-center gap-0.5 px-2 py-1 rounded-xl text-[11px] text-white/85 hover:bg-white/15 transition-colors"
            onClick={handlePaste}
            title="翻译剪贴板中的文字"
          >
            <span className="text-[16px]">📎</span>
            粘贴翻译
          </button>
          <button
            className="flex flex-col items-center gap-0.5 px-2 py-1 rounded-xl text-[11px] text-white/85 hover:bg-white/15 transition-colors"
            onClick={handleLongShot}
            title="自动滚动当前窗口截取长图并直接翻译"
          >
            <span className="text-[16px]">📜</span>
            长截图翻译
          </button>
          <button
            className="flex flex-col items-center gap-0.5 px-2 py-1 rounded-xl text-[11px] text-white/85 hover:bg-white/15 transition-colors"
            onClick={() => api.openSettings()}
          >
            <span className="text-[16px]">⚙️</span>
            设置
          </button>
          <button
            className="flex flex-col items-center gap-0.5 px-2 py-1 rounded-xl text-[11px] text-white/85 hover:bg-white/15 transition-colors"
            onClick={() => api.openHistory()}
          >
            <span className="text-[16px]">🕐</span>
            历史
          </button>
        </div>
      </div>
    </div>
  );
}
