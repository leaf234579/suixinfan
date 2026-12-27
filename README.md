<div align="center">

<img src="assets/poster.png" alt="随心翻 Translation 海报" width="420" />

# 随心翻 Translation

**所见即所译，一窗一译** — 桌面端轻量级截图翻译工具

薰衣草美学 · 无框窗口 · 3D 悬浮球 · 多窗口并存

[下载主页](https://leaf234579.github.io/suixinfan/) · [Windows x64 安装包](https://github.com/leaf234579/suixinfan/releases/latest/download/SuixinTranslate-Setup-x64.exe) · [macOS 通用版](https://github.com/leaf234579/suixinfan/releases/latest/download/SuixinTranslate-macOS-universal.dmg) · [SHA-256 校验值](https://github.com/leaf234579/suixinfan/releases/latest/download/SHA256SUMS.txt)

</div>

---

## 安装与更新

从 0.4.1 起，应用启动后及运行期间每 6 小时会检查 GitHub 最新正式版。检查时只请求公开的版本信息。点击主窗口的新版提示，或进入「设置 → 软件更新」查看版本说明并下载当前系统的安装包。下载完成后退出应用，再运行安装程序或替换 Mac 应用。0.4.0 需要先手动升级一次。

- **Windows 10 / 11 x64** 下载并运行 EXE。若识别效果不佳，请检查 Windows 是否已安装原文语言的 OCR 组件，并在设置中指定源语言。
- **macOS 13 及以上** 打开 DMG，将应用拖入“应用程序”。安装包兼容 Apple 芯片和 Intel。应用使用临时签名，未经 Apple 公证，系统可能阻止打开。
- **Mac 截图权限** 当前仅支持主屏幕。在系统设置的“隐私与安全性”中允许屏幕录制后重启应用。使用滚动长截图还需授予辅助功能权限。

截图在本机识别。翻译会向在线服务发送文字，Google 请求失败时应用会尝试 MyMemory。历史记录和设置保存在本机，自定义 AI 密钥以明文写入本地配置。请勿分享配置文件或翻译敏感内容。

## ✨ 功能特性

- **截图翻译** 按 `Ctrl+Shift+A` 框选文字，可拖动或缩放选区，双击确认后自动识别并翻译。
- **滚动长截图** 支持指定选区或自动滚动目标窗口。动画、固定栏和无法滚动的窗口可能影响拼接。
- **🪟 一窗一译**：每次翻译生成独立薰衣草渐变窗口，多窗口并排对比，互不干扰
- **🐱 3D 悬浮球**：主浮窗可折叠成悬浮球形态（3D 透视摆动动画），拖动停靠屏幕任意位置
- **本机文字识别** 支持 Windows OCR 和 macOS Apple Vision。
- **多引擎翻译** 支持 Google 翻译、MyMemory 和自定义 AI 接口。
- **🕐 翻译历史**：SQLite 存储，搜索 / 重开 / 删除 / 清空
- **✏️ OCR 修正**：识别结果可编辑后重新翻译（原文区点击编辑）
- **朗读译文** 使用系统已安装的语音。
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
| 桌面框架 | Tauri 2.x |
| 前端 | React 18 + TypeScript + Tailwind CSS + Zustand |
| 后端 | Rust、Windows GDI / Windows.Media.Ocr、macOS Quartz / Vision、reqwest、rusqlite |
| 存储 | SQLite（历史）+ JSON（配置） |

## 🚀 开发

```bash
# 需要 Rust 和 Node.js 22。Windows 使用 MSVC 与 VS 2022 C++ 构建工具，macOS 使用 Xcode 命令行工具。

npm ci
npm run tauri dev        # 开发模式
npm run build            # 前端检查和打包
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked

# Windows
npm run tauri build -- --bundles nsis

# macOS
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin --bundles app
```

## 发布新版本

1. 同步修改 `package.json`、`src-tauri/Cargo.toml` 和 `src-tauri/tauri.conf.json` 的版本号，并更新两个锁文件。
2. 在 `releases/版本号.md` 编写本次更新说明，第一段用简短的纯文本总结变更，应用会直接展示。
3. 合并至 `main` 后，Build desktop installers 会打包 Windows 与 macOS，并创建标签为 `v主版本.次版本.修订号` 的 GitHub 正式版。请确认发布任务成功，必要时手动发布两个构建产物及校验文件。保留现有的安装包文件名，供应用和网站识别。
4. 发布后在 GitHub Actions 中运行 Verify published desktop apps 检验安装及启动。可通过 `cargo test --manifest-path src-tauri/Cargo.toml --lib live_release -- --ignored` 对真实的更新接口进行检查。

## 📁 目录结构

```
tranilation/
├── docs/                 # GitHub Pages 下载页
├── src/                  # React 前端（Dashboard/截图选区/结果窗口/设置/历史）
├── src-tauri/            # Rust 后端（capture/ocr/translate/window_manager/db）
├── assets/               # 海报等资源
└── src-tauri/icons/      # 应用图标
```

## 📄 License

MIT
