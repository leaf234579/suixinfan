import { useCallback, useEffect, useRef, useState } from "react";
import { api, onCaptureStarted } from "../lib/tauri";
import type { CaptureState, SelectionRect } from "../lib/types";

type Phase = "idle" | "selecting" | "selected" | "moving" | "resizing";
type HandleId = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

const MIN_SIZE = 3; // CSS px
const MIN_PHYSICAL = 50; // 物理 px，过小提示

const clamp = (v: number, min: number, max: number) =>
  Math.min(Math.max(v, min), max);

export default function CaptureOverlay() {
  const [state, setState] = useState<CaptureState | null>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [rect, setRectState] = useState<Rect | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const confirmingRef = useRef(false);
  // 长截图：拖到底边自动滚动拼接
  const [strips, setStrips] = useState<{ img: string; top: number; h: number }[]>([]);
  const [longActive, setLongActive] = useState(false);
  const [longHint, setLongHint] = useState<string | null>(null);
  const longActiveRef = useRef(false);
  const steppingRef = useRef(false);
  const lastStepRef = useRef(0);

  // ref 镜像：供事件处理器读取最新值，避免 effect 重复订阅
  const phaseRef = useRef<Phase>("idle");
  const rectRef = useRef<Rect | null>(null);
  const stateRef = useRef<CaptureState | null>(null);

  const dpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;

  const dragRef = useRef<{
    mode: "select" | "move" | "resize";
    handle?: HandleId;
    startX: number;
    startY: number;
    orig: Rect;
  } | null>(null);
  const lastMouse = useRef({ x: -1, y: -1 });
  const pendingMove = useRef<React.PointerEvent | null>(null);
  const rafId = useRef(0);

  const setPhaseBoth = (p: Phase) => {
    phaseRef.current = p;
    setPhase(p);
  };
  const setRectBoth = (r: Rect | null | ((prev: Rect | null) => Rect | null)) => {
    const next = typeof r === "function" ? r(rectRef.current) : r;
    rectRef.current = next;
    setRectState(next);
  };

  const flashWarning = (msg: string) => {
    setWarning(msg);
    setTimeout(() => setWarning(null), 2000);
  };

  const confirmSelection = useCallback(
    (r: Rect) => {
      if (confirmingRef.current || steppingRef.current) return;
      const pw = Math.round(r.w * dpr);
      const ph = Math.round(r.h * dpr);
      if (pw < MIN_PHYSICAL || ph < MIN_PHYSICAL) {
        flashWarning("选区太小，请重新选择");
        return;
      }
      setConfirming(true);
      confirmingRef.current = true;
      const physical: SelectionRect = {
        x: Math.round(r.x * dpr),
        y: Math.round(r.y * dpr),
        width: pw,
        height: ph,
      };
      api
        .captureConfirm(physical)
        .then(() => {
          /* Rust 端会隐藏覆盖层并弹出结果窗口 */
        })
        .catch((e) => {
          confirmingRef.current = false;
          setConfirming(false);
          flashWarning(`处理失败：${e}，请重新选择`);
        });
    },
    [dpr]
  );
  const confirmRef = useRef(confirmSelection);
  confirmRef.current = confirmSelection;

  const fetchState = useCallback(() => {
    api
      .getCaptureState()
      .then((s) => {
        if (!s) {
          api.captureCancel();
          return;
        }
        stateRef.current = s;
        setState(s);
        setPhaseBoth("idle");
        setRectBoth(null);
        setConfirming(false);
        confirmingRef.current = false;
        dragRef.current = null;
        lastStepRef.current = 0;
        setWarning(null);
        // 重置长截图状态
        setStrips([]);
        setLongActive(false);
        setLongHint(null);
        longActiveRef.current = false;
        steppingRef.current = false;
      })
      .catch(() => api.captureCancel());
  }, []);

  // 挂载时（仅一次）：订阅截图事件 + 初始拉取 + 键盘
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    onCaptureStarted(fetchState).then((u) => (unlisten = u));
    fetchState();

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        api.captureCancel();
      } else if (
        e.key === "Enter" &&
        phaseRef.current === "selected" &&
        rectRef.current
      ) {
        e.preventDefault();
        confirmRef.current(rectRef.current);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      unlisten?.();
      window.removeEventListener("keydown", onKey);
      if (rafId.current) cancelAnimationFrame(rafId.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // PointerEvent 保留缩放后的亚像素坐标，避免先取整 CSS 坐标再转换到物理像素。
  const onPointerDown = (e: React.PointerEvent) => {
    if (!e.isPrimary || e.button !== 0 || !stateRef.current || confirming || longActiveRef.current || steppingRef.current) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const px = e.clientX;
    const py = e.clientY;
    const cur = rectRef.current;
    // 长截图视口偏移：交互坐标跟随可见选区
    const st0 = stateRef.current;
    const viewOffset =
      cur && st0 ? Math.max(0, cur.y + cur.h - st0.virtualHeight / dpr) : 0;
    const vTop = cur ? cur.y + viewOffset : 0;
    const vH = cur ? cur.h - viewOffset : 0;
    const insideRect =
      cur &&
      px >= cur.x &&
      px <= cur.x + cur.w &&
      py >= vTop &&
      py <= vTop + vH;
    const onHandle = (id: HandleId): boolean => {
      if (!cur) return false;
      const hx: Record<HandleId, number> = {
        nw: cur.x,
        n: cur.x + cur.w / 2,
        ne: cur.x + cur.w,
        e: cur.x + cur.w,
        se: cur.x + cur.w,
        s: cur.x + cur.w / 2,
        sw: cur.x,
        w: cur.x,
      };
      const hy: Record<HandleId, number> = {
        nw: vTop,
        n: vTop,
        ne: vTop,
        e: vTop + vH / 2,
        se: vTop + vH,
        s: vTop + vH,
        sw: vTop + vH,
        w: vTop + vH / 2,
      };
      return Math.abs(px - hx[id]) <= 7 && Math.abs(py - hy[id]) <= 7;
    };

    if (cur) {
      for (const id of ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as HandleId[]) {
        if (onHandle(id)) {
          dragRef.current = {
            mode: "resize",
            handle: id,
            startX: px,
            startY: py,
            orig: cur,
          };
          setPhaseBoth("resizing");
          return;
        }
      }
      if (insideRect) {
        dragRef.current = { mode: "move", startX: px, startY: py, orig: cur };
        setPhaseBoth("moving");
        return;
      }
    }
    // 空白处开始新选区
    dragRef.current = {
      mode: "select",
      startX: px,
      startY: py,
      orig: { x: px, y: py, w: 0, h: 0 },
    };
    setRectBoth({ x: px, y: py, w: 0, h: 0 });
    setPhaseBoth("selecting");
  };

  // 长截图：拖到底边自动滚动拼接
  const triggerLongStep = useCallback(() => {
    const now = Date.now();
    if (steppingRef.current || now - lastStepRef.current < 1000) return;
    const r = rectRef.current;
    if (!r || r.w < MIN_SIZE) return;
    lastStepRef.current = now;
    const doStep = async () => {
      steppingRef.current = true;
      try {
        if (!longActiveRef.current) {
          await api.longCaptureBegin(
            Math.round(r.x * dpr),
            Math.round(r.y * dpr),
            Math.round(r.w * dpr),
            Math.round(r.h * dpr)
          );
          longActiveRef.current = true;
          setLongActive(true);
        }
        const res = await api.longCaptureStep();
        if (res.done) {
          setLongHint("已滚动到底部或无法继续滚动");
          setTimeout(() => setLongHint(null), 1800);
          return;
        }
        const hCss = res.height / dpr;
        const latest = rectRef.current;
        if (!latest) return;
        const top = latest.y + latest.h;
        setStrips((s) => [...s, { img: res.strip, top, h: hCss }]);
        setRectBoth((r) => (r ? { ...r, h: r.h + hCss } : r));
      } catch (e) {
        setWarning(`长截图失败：${e}`);
        setTimeout(() => setWarning(null), 2000);
      } finally {
        steppingRef.current = false;
      }
    };
    doStep();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dpr]);

  const processPointerMove = (e: React.PointerEvent) => {
    lastMouse.current = { x: e.clientX, y: e.clientY };
    const st = stateRef.current;
    const d = dragRef.current;
    if (!d || !st) return;
    // 遮罩隐藏/恢复后鼠标键状态可能丢失：未按住左键则结束拖拽，防止选区乱跳
    if (e.type === "pointermove" && (e.buttons & 1) === 0) {
      dragRef.current = null;
      setPhaseBoth("selected");
      return;
    }
    // 长截图视口偏移：屏幕坐标 + 偏移 = 虚拟选区坐标
    const vo = rectRef.current
      ? Math.max(0, rectRef.current.y + rectRef.current.h - st.virtualHeight / dpr)
      : 0;
    const px = clamp(e.clientX, 0, st.virtualWidth / dpr);
    const py = clamp(e.clientY, 0, st.virtualHeight / dpr) + vo;
    if (d.mode === "select") {
      const x = Math.min(d.startX, px);
      const y = Math.min(d.startY, py);
      const w = Math.abs(px - d.startX);
      const h = Math.abs(py - d.startY);
      setRectBoth({ x, y, w, h });
    } else if (d.mode === "move") {
      const dx = px - d.startX;
      const dy = py - d.startY;
      setRectBoth({
        x: clamp(d.orig.x + dx, 0, st.virtualWidth / dpr - d.orig.w),
        y: clamp(d.orig.y + dy, 0, st.virtualHeight / dpr - d.orig.h),
        w: d.orig.w,
        h: d.orig.h,
      });
    } else if (d.mode === "resize" && d.handle) {
      let { x, y, w, h } = d.orig;
      const dx = px - d.startX;
      const dy = py - d.startY;
      const hd = d.handle;
      if (hd.includes("w")) {
        x = Math.min(d.orig.x + dx, d.orig.x + d.orig.w - MIN_SIZE);
        w = d.orig.x + d.orig.w - x;
      }
      if (hd.includes("e")) {
        w = Math.max(d.orig.w + dx, MIN_SIZE);
      }
      if (hd.includes("n")) {
        y = Math.min(d.orig.y + dy, d.orig.y + d.orig.h - MIN_SIZE);
        h = d.orig.y + d.orig.h - y;
      }
      if (hd.includes("s")) {
        h = Math.max(d.orig.h + dy, MIN_SIZE);
      }
      setRectBoth({ x, y, w, h });
    }
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!e.isPrimary) return;
    pendingMove.current = e;
    if (!rafId.current) {
      rafId.current = requestAnimationFrame(() => {
        rafId.current = 0;
        const ev = pendingMove.current;
        pendingMove.current = null;
        if (ev) processPointerMove(ev);
      });
    }
  };

  const finishDrag = (e: React.PointerEvent) => {
    if (!e.isPrimary) return;
    const d = dragRef.current;
    if (!d) return;
    // 快速松手时最后一帧可能尚未绘制，按实际释放位置提交。
    pendingMove.current = null;
    if (e.type === "pointerup") processPointerMove(e);
    dragRef.current = null;
    if (d.mode === "select") {
      const cur = rectRef.current;
      if (!cur || cur.w < MIN_SIZE || cur.h < MIN_SIZE) {
        setRectBoth(null);
        setPhaseBoth("idle");
      } else {
        setPhaseBoth("selected");
      }
    } else if (phaseRef.current === "moving" || phaseRef.current === "resizing") {
      setPhaseBoth("selected");
    }
  };

  const onDoubleClick = () => {
    if (phaseRef.current === "selected" && rectRef.current) {
      confirmRef.current(rectRef.current);
    }
  };

  // 光标样式
  const cursorFor = (): string => {
    switch (phase) {
      case "moving":
        return "move";
      case "resizing":
        return "crosshair";
      case "selected":
      case "selecting": {
        const { x, y } = lastMouse.current;
        return rect &&
          x >= rect.x &&
          x <= rect.x + rect.w &&
          y >= rect.y &&
          y <= rect.y + rect.h
          ? "move"
          : "crosshair";
      }
      default:
        return "crosshair";
    }
  };

  if (!state) {
    return (
      <div
        className="fixed inset-0 flex items-center justify-center"
        style={{ background: "rgba(0,0,0,0.45)" }}
      >
        <div className="text-white/90 text-[13px]">正在捕获屏幕…</div>
      </div>
    );
  }

  const pw = (v: number) => v / dpr;

  // 选区渲染（遮罩/长截图视口/手柄/工具栏）
  const renderSelection = (r: Rect) => {

  const totalW = state.virtualWidth / dpr;
  const totalH = state.virtualHeight / dpr;
  // 长截图时选区超过一屏：视口自动上移，显示最新截到的内容
  const viewOffset = Math.max(0, r.y + r.h - totalH);
  const vTop = r.y + viewOffset;
  const vH = r.h - viewOffset;
  const mask = {
    background: "rgba(0,0,0,0.35)",
    pointerEvents: "none" as const,
    position: "absolute" as const,
  };
  const toolbarFixed = viewOffset > 0;
  const toolbarTop = toolbarFixed
    ? totalH - 64
    : r.y + r.h + 12 > totalH
      ? r.y - 46
      : r.y + r.h + 12;
  return (
    <>
      <div style={{ ...mask, left: 0, top: 0, width: totalW, height: Math.max(vTop, 0) }} />
      <div style={{ ...mask, left: 0, top: vTop + vH, width: totalW, height: Math.max(totalH - vTop - vH, 0) }} />
      <div style={{ ...mask, left: 0, top: vTop, width: Math.max(r.x, 0), height: vH }} />
      <div style={{ ...mask, left: r.x + r.w, top: vTop, width: Math.max(totalW - r.x - r.w, 0), height: vH }} />

      {/* 长截图拼接带（可见选区部分裁剪显示） */}
      {strips.length > 0 && (
        <div
          className="absolute"
          style={{
            left: r.x,
            top: vTop,
            width: r.w,
            height: vH,
            overflow: "hidden",
            pointerEvents: "none",
          }}
        >
          {strips.map((s, i) => (
            <img
              key={i}
              src={`data:image/jpeg;base64,${s.img}`}
              draggable={false}
              alt=""
              className="no-drag"
              style={{
                position: "absolute",
                left: 0,
                top: s.top - vTop,
                width: r.w,
                height: s.h,
                pointerEvents: "none",
              }}
            />
          ))}
        </div>
      )}

      <div
        className="absolute"
        style={{
          left: r.x,
          top: vTop,
          width: r.w,
          height: vH,
          border: `2px solid ${warning ? "var(--color-error)" : "var(--lavender-500)"}`,
          boxShadow: "0 0 12px rgba(184,169,201,0.35)",
          transition: warning ? "border-color 120ms ease" : undefined,
        }}
      >
        {warning && (
          <div className="absolute -top-7 left-1/2 -translate-x-1/2 whitespace-nowrap bg-[var(--color-error)] text-white text-[11px] px-2.5 py-0.5 rounded-full max-w-[90vw] overflow-hidden text-ellipsis">
            {warning}
          </div>
        )}
      </div>

      {/* 长截图提示 */}
      {longHint && !warning && (
        <div
          className="absolute left-1/2 -translate-x-1/2 whitespace-nowrap bg-[var(--lavender-800)] text-white text-[11px] px-3 py-1 rounded-full"
          style={{ top: toolbarFixed ? totalH - 96 : toolbarTop - 34, zIndex: 7 }}
        >
          {longHint}
        </div>
      )}

      {/* 8 个控制手柄（跟随可见选区） */}
      {phase !== "selecting" &&
        (
          [
            ["nw", -5, -5, "nwse-resize"],
            ["n", r.w / 2 - 5, -5, "ns-resize"],
            ["ne", r.w - 5, -5, "nesw-resize"],
            ["e", r.w - 5, vH / 2 - 5, "ew-resize"],
            ["se", r.w - 5, vH - 5, "nwse-resize"],
            ["s", r.w / 2 - 5, vH - 5, "ns-resize"],
            ["sw", -5, vH - 5, "nesw-resize"],
            ["w", -5, vH / 2 - 5, "ew-resize"],
          ] as [HandleId, number, number, string][]
        ).map(([id, hx, hy, cur]) => (
          <div
            key={id}
            className="absolute rounded-[3px]"
            style={{
              left: r.x + hx,
              top: vTop + hy,
              width: 10,
              height: 10,
              background: "#fff",
              border: "2px solid var(--lavender-600)",
              cursor: cur,
              zIndex: 5,
            }}
          />
        ))}

      {/* 底部工具栏（长截图时固定屏底） */}
      <div
        className="absolute flex items-center gap-2 px-2.5 py-1.5 rounded-lg bg-[var(--lavender-800)] text-white shadow-lg"
        onPointerDown={(e) => e.stopPropagation()}
        onDoubleClick={(e) => e.stopPropagation()}
        style={{
          left: toolbarFixed ? Math.min(Math.max(r.x, 8), totalW - 280) : r.x,
          top: toolbarTop,
          zIndex: 6,
        }}
      >
        <span className="text-[11px] font-medium whitespace-nowrap px-1">
          {Math.round(r.w * dpr)} × {Math.round(r.h * dpr)} px
        </span>
        <div className="w-px h-4 bg-white/25" />
        <button
          className={`w-6 h-6 rounded-md flex items-center justify-center text-[13px] transition-colors ${
            longActive ? "bg-[var(--lavender-700)]" : "bg-white/15 hover:bg-[var(--lavender-700)]"
          }`}
          title="长截图：滚动并截取下方内容（可多次点击，长度由你控制）"
          aria-label="延长截图"
          onClick={() => {
            setLongHint("长截图：继续点击 ⏬ 截取下方内容");
            triggerLongStep();
          }}
        >
          ⏬
        </button>
        <div className="w-px h-4 bg-white/25" />
        <button
          className="w-6 h-6 rounded-md flex items-center justify-center text-[13px] bg-white/15 hover:bg-[var(--color-success)] transition-colors"
          title="确定 (Enter / 双击)"
          aria-label="确认截图"
          onClick={() => confirmRef.current(r)}
        >
          ✓
        </button>
        <button
          className="w-6 h-6 rounded-md flex items-center justify-center text-[13px] bg-white/15 hover:bg-[var(--color-error)] transition-colors"
          title="取消 (Esc)"
          aria-label="取消截图"
          onClick={() => api.captureCancel()}
        >
          ✕
        </button>
      </div>
    </>
  );
    };

  return (
    <div
      className="fixed inset-0 overflow-hidden"
      style={{ cursor: cursorFor(), background: "#000", touchAction: "none" }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={finishDrag}
      onPointerCancel={finishDrag}
      onLostPointerCapture={finishDrag}
      onDoubleClick={onDoubleClick}
      onContextMenu={(e) => e.preventDefault()}
    >
      {/* 虚拟屏幕截图（物理像素 → CSS 像素） */}
      <img
        src={`data:image/jpeg;base64,${state.image}`}
        draggable={false}
        alt=""
        className="no-drag"
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          width: pw(state.virtualWidth),
          height: pw(state.virtualHeight),
          pointerEvents: "none",
        }}
      />

      {/* 全屏暗色遮罩（无选区时） */}
      {!rect && (
        <div
          className="absolute inset-0"
          style={{ background: "rgba(0,0,0,0.35)", pointerEvents: "none" }}
        />
      )}

      {/* 选区（四块矩形遮罩 + 长截图视口偏移） */}
      {/* 选区（四块矩形遮罩 + 长截图视口偏移） */}
      {rect && renderSelection(rect)}

      {/* 确认后遮罩 */}
      {confirming && (
        <div className="absolute inset-0 bg-black/30 flex items-center justify-center z-10">
          <div className="text-white/90 text-[13px]">正在处理…</div>
        </div>
      )}
    </div>
  );
}
