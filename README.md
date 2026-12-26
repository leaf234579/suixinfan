<div align="center">

<img src="assets/poster.png" alt="随心翻 Translation 海报" width="420" />

# 随心翻 Translation

**所见即所译，一窗一译** — 桌面端轻量级截图翻译工具

薰衣草美学 · 无框窗口 · 3D 悬浮球 · 多窗口并存

</div>

---

## ✨ 功能特性

- **📸 Snipaste 级截图翻译**：全局快捷键 `Ctrl+Shift+A` → 全屏遮罩选区（8 手柄缩放 / 拖拽移动 / 双击确认）→ 自动 OCR → 翻译
- **🪟 一窗一译**：每次翻译生成独立薰衣草渐变窗口，多窗口并排对比，互不干扰
- **🐱 3D 悬浮球**：主浮窗可折叠成悬浮球形态（3D 透视摆动动画），拖动停靠屏幕任意位置
- **🤖 离线 OCR**：Windows 内置 OCR 引擎，无需网络、无需密钥、隐私友好
- **🌐 多引擎翻译**：Google Translate（自动走系统代理）失败自动降级 MyMemory 免费引擎
- **🕐 翻译历史**：SQLite 存储，搜索 / 重开 / 删除 / 清空
- **✏️ OCR 修正**：识别结果可编辑后重新翻译（原文区点击编辑）
- **🔊 朗读译文**：Windows 语音合成朗读
- **📎 粘贴翻译**：一键翻译剪贴板文字
- **🎨 薰衣草美学**：Playfair Display 艺术字体译文、无框圆角窗口、弹性弹出动画
- **📌 托盘常驻**：系统托盘图标 + 右键菜单，关闭窗口自动收进托盘

## ⌨️ 快捷键

| 操作 | 快捷键 |
|------|--------|
| 截图翻译 | `Ctrl+Shift+A`（可在设置中自定义） |
| 确认选区 | `Enter` 或 双击选区 |
| 取消截图 | `Esc` |

## 🛠️ 技术栈

| 层 | 技术 |
|----|------|
| 桌面框架 | Tauri 2.x（<20MB 安装包） |
| 前端 | React 18 + TypeScript + Tailwind CSS + Zustand |
| 后端 | Rust（GDI 屏幕采集、Windows.Media.Ocr、reqwest、rusqlite） |
| 存储 | SQLite（历史）+ JSON（配置） |

## 🚀 开发

```bash
# 环境要求：Rust (MSVC)、Node.js 18+、VS 2022 C++ 构建工具、Windows 10/11

npm install
npm run tauri dev        # 开发模式
npm run tauri build      # 打包 NSIS 安装包
cargo run --example pipeline_test   # 管线自测（渲染→OCR→翻译）
```

## 📁 目录结构

```
tranilation/
├── src/                  # React 前端（Dashboard/截图选区/结果窗口/设置/历史）
├── src-tauri/            # Rust 后端（capture/ocr/translate/window_manager/db）
├── assets/               # 海报等资源
└── src-tauri/icons/      # 应用图标
```

## 📄 License

MIT
