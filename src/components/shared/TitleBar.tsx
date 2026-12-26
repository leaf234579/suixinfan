interface TitleBarProps {
  title: string;
  onClose: () => void;
  onMinimize?: () => void;
  onCollapse?: () => void;
  onTogglePin?: () => void;
  pinned?: boolean;
}

/**
 * 自定义标题栏（无框窗口拖拽区域）
 * 规则：所有交互按钮必须加 data-tauri-drag-cancel，纯展示元素继承父级 drag-region
 */
export default function TitleBar({
  title,
  onClose,
  onMinimize,
  onCollapse,
  onTogglePin,
  pinned,
}: TitleBarProps) {
  return (
    <div data-tauri-drag-region className="titlebar">
      <span className="titlebar-title" data-tauri-drag-region>{title}</span>
      <div className="titlebar-controls">
        {onTogglePin && (
          <button
            data-tauri-drag-cancel
            className="titlebar-btn"
            title={pinned ? "取消置顶" : "窗口置顶"}
            onClick={onTogglePin}
            style={pinned ? { background: "var(--lavender-800)" } : undefined}
          >
            📌
          </button>
        )}
        {onCollapse && (
          <button
            data-tauri-drag-cancel
            className="titlebar-btn"
            title="折叠成悬浮球"
            onClick={onCollapse}
          >
            ⚬
          </button>
        )}
        {onMinimize && (
          <button
            data-tauri-drag-cancel
            className="titlebar-btn"
            title="最小化"
            onClick={onMinimize}
          >
            ─
          </button>
        )}
        <button
          data-tauri-drag-cancel
          className="titlebar-btn close"
          title="关闭"
          onClick={onClose}
        >
          ✕
        </button>
      </div>
    </div>
  );
}
