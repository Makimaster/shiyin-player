<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="拾音 Shiyin Player" width="112" />

# 拾音 Shiyin Player

基于 Tauri v2、Rust 与 Vue 3 构建的开源跨平台本地与云端 AI 桌面音乐播放器。

[发布版本](https://github.com/Makimaster/shiyin-player/releases) | [更新日志](CHANGELOG.md) | [贡献指南](CONTRIBUTING.md) | [问题反馈](https://github.com/Makimaster/shiyin-player/issues)

<p>
  <a href="https://github.com/Makimaster/shiyin-player/releases">
    <img src="https://img.shields.io/github/v/release/Makimaster/shiyin-player?include_prereleases&label=release&color=3b82f6" alt="Release" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-22c55e" alt="Platform" />
  <img src="https://img.shields.io/badge/Tauri-v2-24C8DB" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/Stack-Rust%20%2B%20Vue%203-10b981" alt="Rust + Vue 3" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-eab308" alt="MIT License" />
  </a>
</p>

</div>

## 项目简介

**拾音 Shiyin Player** 是一款面向桌面端（Windows / macOS / Linux）的轻量级原生单二进制音乐播放器，采用 **Tauri v2 + Rust + Vue 3 + Canvas 2D** 构建。软件在纯 Rust 进程内承载本地曲库索引、本机安全媒体流、多供应商 AI 流式 Agent 与 B 站云端音乐发现，零外部 Python 运行时与后台黑框，Windows 主程序仅约 **15 MB**（NSIS 安装包约 **4.9 MB**）。

当前源码版本以 [package.json](package.json)、[src-tauri/Cargo.toml](src-tauri/Cargo.toml) 与 [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json) 为准。三平台安装包（Windows `.msi` / `.exe`、macOS `.dmg`、Linux `.deb` / `.AppImage`）请前往 [Releases](https://github.com/Makimaster/shiyin-player/releases) 下载，详细变更请参阅 [更新日志](CHANGELOG.md)。

---

## 界面预览

### 主舞台 · Obsidian Studio 三栏布局与 AI 控制台

![拾音播放器主界面演示](docs/images/preview-stage.png)

### 多供应商 AI 配置 · 系统钥匙串独立隔离存储

![拾音播放器多供应商设置界面](docs/images/preview-settings.png)

---

## 核心特性

### 1. 本地曲库与云端发现双模式
- **本地曲库模式**
  - 内置 SQLite（WAL 模式）增量扫描与目录实时监听（`notify`），自动解析 ID3 / FLAC / M4A 等真实音频元数据与按内容哈希去重的封面缓存。
  - 支持多选导入外部音频文件或文件夹、关键词搜索筛选（全部 / 收藏 / 最近）、移出曲库（不删源文件，支持设置页一键恢复）以及经系统回收站（`trash`）二次确认删除。
- **B 站云端发现、合集与 MV 影院**
  - 原生 Rust 实现 WBI 签名搜索、视频详情、**多 P 分集（`pages`）与视频合集（`ugc_season`）** 自动识别展开与一键批量入队。
  - 支持 **唱片 / 16:9 MV 视频** 单源无缝切换（严防双音轨重音，进度/音量/快捷键毫秒衔接，视频异常自动优雅回退音频）。
  - 真实 B 站弹幕（原生支持 raw deflate / zlib / gzip / 明文 XML 解压与 8 MiB 防压缩炸弹上限），9 轨道防重叠 GPU 匀速飘过，暂停冻结、跳转重置。
  - 内置并发 DASH 音频下载队列（SQLite 持久化与重启恢复、实时字节进度、取消自动清理 `.part`、失败重试、可选 `ffmpeg` 转码 MP3，完成后带 BV 号自动入库）。

### 2. 11 家 AI 供应商原生支持
内置官方默认端点，支持一键自动获取模型列表（`/models`，含安全同主机重定向）与筛选，也支持在「高级设置」中自定义 Base URL：

| 供应商 | 协议 | 默认端点 |
| --- | --- | --- |
| DeepSeek | OpenAI 兼容 | `https://api.deepseek.com/v1` |
| 阿里百炼 · 通义千问 | OpenAI 兼容 | `https://dashscope.aliyuncs.com/compatible-mode/v1` |
| Kimi · 月之暗面 | OpenAI 兼容 | `https://api.moonshot.cn/v1` |
| 智谱 GLM | OpenAI 兼容 | `https://open.bigmodel.cn/api/paas/v4` |
| MiniMax | OpenAI 兼容 | `https://api.minimaxi.com/v1` |
| 火山引擎 · 豆包 Ark | OpenAI 兼容 | `https://ark.cn-beijing.volces.com/api/v3` |
| 硅基流动 SiliconFlow | OpenAI 兼容 | `https://api.siliconflow.cn/v1` |
| OpenAI | OpenAI | `https://api.openai.com/v1` |
| Anthropic Claude | Anthropic | `https://api.anthropic.com` |
| Google Gemini | Gemini | `https://generativelanguage.googleapis.com` |
| 自定义 OpenAI 兼容 | OpenAI 兼容 | `http://127.0.0.1:11434/v1`（如 Ollama / 本地网关） |

- **双模式工具隔离**：本地模式仅检索本机曲库；云端模式支持自然语言搜歌、查详情、推荐卡片批量入队与一键下载；流式输出支持随时中止。

### 3. Obsidian Studio 桌面体验
- 无边框三栏自适应布局（常规窗口默认展开，兼容高 DPI 自动适配），支持顶栏手动收起看大屏 MV。
- 紧凑型复古像素大时钟（`Press Start 2P`）、左栏随模式智能切换「播放队列 / 本地曲库」、通栏悬浮播控坞与队列抽屉。
- **2D 极光声学舞台**：4 团李萨如流体极光 + 3 层 Hanning 窗三次贝塞尔丝绸声波曲线；暂停、切后台或开启低功耗模式自动停帧（0 rAF 休眠）。
- AI 对话历史与播放队列自动持久化，重启即续。

---

## 安全与隐私设计

- **系统钥匙串独立存储**：各供应商 API Key 与可选 B 站 `SESSDATA` 按供应商独立保存在操作系统钥匙串（Windows Credential Manager / macOS Keychain / Linux Secret Service；无 Secret Service 的 Linux 环境回退至 `0600` 权限本地文件）。设置页仅返回配置状态与脱敏预览，支持保留 / 替换 / 清除三态语义。
- **全链路凭据脱敏**：AI 流式输出跨帧脱敏、上游错误正文不透传、自定义重定向严格限制同主机以防跨站密钥泄露、B 站 CDN 请求严禁携带 `Cookie` / `SESSDATA`。
- **零外部暴露本机媒体服务**：进程内 Axum 媒体服务仅绑定 `127.0.0.1` 随机端口，采用 256-bit 恒定时间 Token 鉴权、严格 Origin CORS 白名单、`X-Content-Type-Options: nosniff` 与 RFC 9110 Range 206 流式传输。
- **最小权限与安全删除**：前端字体全部同源打包，零外链 CDN；删除本地曲目文件一律移至系统回收站（`trash`），永不静默物理删除。
- **合规提示**：使用云端搜索与下载功能时，请仅保存拥有合法权限的内容，并遵守相关平台服务条款及适用法律法规。

---

## 技术栈

| 层级 | 技术选型 |
| --- | --- |
| 桌面壳与 IPC | Tauri v2 (`tauri-plugin-dialog`, `tauri-plugin-updater`) |
| 进程内后端 | Rust 2021, Tokio, Axum 0.8, Reqwest (rustls), Rusqlite (bundled WAL), Lofty, Notify, Flate2, Keyring, Trash |
| 前端界面 | Vue 3 (`<script setup>`), TypeScript, Pinia, Tailwind CSS v4, Canvas 2D |
| 质量与测试 | `cargo fmt` + `cargo clippy -D warnings` + `cargo test` / `vue-tsc` + Vitest |

---

## 本地开发与打包

### 环境要求
- **Node.js** `22.13+` 与 `npm`
- **Rust stable**（含 `rustfmt` 与 `clippy`）
- 平台构建依赖：
  - **Windows**：MSVC C++ Build Tools、Windows SDK、WebView2 Runtime
  - **macOS**：Xcode Command Line Tools
  - **Linux**：`libwebkit2gtk-4.1-dev`、`libappindicator3-dev`、`librsvg2-dev`、`patchelf`
- 可选：`ffmpeg`（仅用于下载后将音频转码为 MP3，未安装时自动保留原生音频流）

### 常用命令

```bash
# 安装前端依赖
npm ci

# 启动桌面开发环境
npm run dev

# 仅在浏览器中预览前端界面
npm run dev:frontend

# 构建当前平台 Release 安装包
npm run tauri -- build
```

### 运行测试与预检

```bash
# 前端类型检查、构建与单元测试
npm run build
npm test -- --run

# Rust 格式、静态检查与单元/集成测试
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked

# 发布版本号一致性预检
npm run release:preflight -- v2.0.0-alpha.1
```

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源，你可以自由使用、修改与分发，只需保留原版权与许可声明。详见 [LICENSE](LICENSE) 与 [贡献指南](CONTRIBUTING.md)。
