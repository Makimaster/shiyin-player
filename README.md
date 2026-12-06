# 拾音 Shiyin Player

> 拾取声音，共鸣于心 —— 超轻量级、原生单二进制架构的 AI 桌面音乐播放器（Tauri v2 + Rust + Vue 3 + Canvas 2D）。

拾音播放器 v2.0 彻底告别重型 Python 后端与外部下载器，以纯 Rust 进程内引擎承载曲库索引、安全媒体流、AI 流式 Agent 与 B 站云端能力。Windows 绿色主程序约 **15 MB**（NSIS 安装包约 **4.9 MB**），冷启动仅百毫秒级，零后台黑框，开箱即用。

---

## 核心特性

### 1. 本地与云端双模式播放
- **本地曲库模式**
  - 内置 SQLite（WAL 模式）增量扫描与文件目录实时监听（`notify`），自动解析 ID3 / FLAC / M4A 等真实音频元数据与按内容哈希去重的封面缓存。
  - 支持多选导入外部音频文件/目录、搜索筛选（全部 / 收藏 / 最近）、移出列表（不删源文件、支持设置页一键恢复）以及经系统回收站二次确认删除。
- **B 站云端发现与 MV 模式**
  - 原生 Rust 实现 WBI 签名搜索、视频详情、**多 P 分集（`pages`）与 B 站视频合集（`ugc_season`）** 自动识别展开与一键批量入队。
  - 支持 **唱片 / 16:9 MV 视频** 无缝单源切换（严防双音轨重音，进度/音量/快捷键毫秒衔接，视频异常自动优雅回退音频）。
  - 真实 B 站弹幕（原生支持 raw deflate / zlib / gzip / 明文 XML 解压与 8 MiB 防压缩炸弹上限），9 轨道防重叠 GPU 匀速飘过，暂停冻结、跳转重置。
  - 内置并发 DASH 音频下载队列（SQLite 持久化与重启恢复、实时字节进度、取消自动清理 `.part`、失败重试、可选 `ffmpeg` 转码 MP3，完成后带 BV 号自动入库）。

### 2. 多供应商 AI 音乐伴侣
- 原生支持 **11 家 AI 供应商**，全部内置官方默认端点并支持一键自动获取模型列表（`/models`）与筛选，也可在「高级设置」中自定义 Base URL（支持安全同主机重定向）：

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
- 无边框三栏自适应界面（常规窗口默认三栏展开，支持手动收起看大屏 MV，兼容高 DPI 自动工作区适配）。
- 紧凑型复古像素大时钟（`Press Start 2P`）、左栏随模式智能切换「播放队列 / 本地曲库」、通栏悬浮播控坞与队列抽屉。
- **电影级 2D 声学舞台**：4 团李萨如流体极光 + 3 层 Hanning 窗三次贝塞尔丝绸声波曲线，暂停、切后台或开启低功耗模式自动停帧（0 rAF 休眠）。
- AI 对话查询记录与播放队列自动持久化，重启即续。

---

## 安全与隐私设计

- **系统钥匙串存储**：各供应商 API Key 与可选 B 站 `SESSDATA` 均按供应商独立保存在操作系统钥匙串（Windows Credential Manager / macOS Keychain / Linux Secret Service；无 Secret Service 的 Linux 环境回退至 `0600` 权限本地文件）。设置页仅返回配置状态与脱敏预览，支持保留 / 替换 / 清除三态语义。
- **全链路凭据脱敏**：AI 流式输出跨帧脱敏、上游错误正文不透传、自定义重定向严格限制同主机防跨站密钥泄露、B 站 CDN 请求严禁携带 `Cookie` / `SESSDATA`。
- **零外部暴露本机媒体服务**：进程内 Axum 媒体服务仅绑定 `127.0.0.1` 随机端口，采用 256-bit 恒定时间 Token 鉴权、严格 Origin CORS 白名单、`X-Content-Type-Options: nosniff` 与 RFC 9110 Range 206 流式传输。
- **收紧 CSP 与最小权限**：前端字体全部打包同源加载，零外链 CDN；删除曲目文件一律移至系统回收站（`trash`），永不直接静默物理删除。
- **合规提示**：使用云端搜索与下载功能时，请仅保存拥有合法权限的内容，并遵守相关平台服务条款及适用法律法规。

---

## 技术栈

| 层级 | 技术选型 |
| --- | --- |
| 桌面壳与原生后端 | Tauri v2、Rust（Tokio、Axum、Rusqlite bundled、Reqwest + Rustls、Lofty、Notify、Flate2、Trash、Keyring） |
| 前端界面与状态 | Vue 3（`<script setup>`）、TypeScript 5、Pinia、Tailwind CSS v4、Vite 6 |
| 音频可视化 | Web Audio `AnalyserNode` + 原生 Canvas 2D |
| 工程与测试 | Vitest、Vue Test Utils、Cargo Test、Clippy (`-D warnings`)、GitHub Actions 三平台构建发布 |

---

## 快速开始

### 环境要求
- **Node.js** `22.13+` 与 `npm`
- **Rust** `stable`（含 `rustfmt`、`clippy`）
- **平台构建依赖**：
  - Windows：MSVC C++ Build Tools、Windows SDK、WebView2
  - macOS：Xcode Command Line Tools
  - Linux：`libwebkit2gtk-4.1-dev`、`libappindicator3-dev`、`librsvg2-dev`、`patchelf`
- **可选**：`ffmpeg`（用于将下载的 B 站音频转码为 MP3；未安装时自动保留原生 `.m4a` 音频）

### 本地开发与测试

```bash
# 1. 安装前端依赖
npm ci

# 2. 启动桌面应用开发模式
npm run dev

# 仅在浏览器预览前端布局（无桌面 IPC）
npm run dev:frontend
```

全量验证命令：

```bash
npm run build
npm test -- --run
npm run release:preflight -- v2.0.0-alpha.1
npm audit --omit=dev
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

### 生产打包

```bash
npm run tauri -- build
```

Windows 下产物位于 `src-tauri/target/release/`：
- 绿色主程序：`src-tauri/target/release/shiyin-player.exe`
- NSIS 安装包：`src-tauri/target/release/bundle/nsis/`
- MSI 安装包：`src-tauri/target/release/bundle/msi/`

---

## 发布流程

推送形如 `v2.0.0-alpha.1` 的版本标签会触发 [.github/workflows/release.yml](.github/workflows/release.yml) 执行预检、测试、三平台构建（Windows x64 / Linux x64 / macOS arm64）并生成草稿 Release：

1. 确保 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 三处版本与目标 tag 一致；预发布版本需同步核对 `src-tauri/tauri.windows.conf.json` 的 `bundle.windows.wix.version`。
2. 在仓库 Settings 配置 `vars.TAURI_UPDATER_PUBLIC_KEY`、`secrets.TAURI_SIGNING_PRIVATE_KEY`（及可选 `secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD`）。
3. 本地运行 `npm run release:preflight -- v<version>` 通过后再打 tag 并推送。

---

## 许可与致谢

- [贡献指南](CONTRIBUTING.md) · [更新日志](CHANGELOG.md) · [行为准则](CODE_OF_CONDUCT.md) · [MIT 许可证](LICENSE)
- 设计灵感部分参考了开源双模式音频播放器 [AuraPlayer](https://github.com/lostvita/AuraPlayer)。
