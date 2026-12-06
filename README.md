# 拾音 Shiyin Player

拾音 v2 以 Tauri v2 和 Vue 3 为桌面应用底座。`2.0.0-alpha.1` 对应 M0，提供静态深色主界面、系统托盘、日志和基础 IPC。曲库、媒体服务、AI、B站和 Canvas 2D 舞台按后续里程碑接入。v1 源码保存在 `archive/v1-python` 标签。

## 本地开发

需要 Node.js 22.13+、Rust stable 和平台对应的 Tauri 系统依赖。Windows 需要 MSVC C++ 工具链和 WebView2。Linux 需要 WebKitGTK 4.1 及工作流中列出的系统库。

在仓库根运行：

```sh
npm ci
npm run dev
```

浏览器预览使用 `npm run dev:frontend`。`npm run build` 构建前端，`npm run tauri -- build` 构建本平台桌面安装包。也可使用 `scripts/dev.bat`、`scripts/build.bat` 或对应的 `.sh` 脚本。

## 工程结构

- `src/` 包含 Vue 组件、Pinia 状态和待迁移的业务请求接口。
- `src-tauri/src/` 包含应用初始化、系统托盘、日志、状态与 `get_app_info`、`health_check` 两条 IPC。
- `src-tauri/capabilities/` 声明主窗口的插件和窗口控制权限。
- `.github/workflows/` 负责测试、三平台打包和签名发布。

日志优先写入 Tauri 平台日志目录，失败时回退到 `~/.shiyin/logs`。每日文件名形如 `shiyin.log.YYYY-MM-DD`。可以用 `RUST_LOG` 调整级别，默认 `info`。

## 发布预检

```sh
npm run release:preflight -- v2.0.0-alpha.1
```

发布标签接受 `vMAJOR.MINOR.PATCH` 或 `vMAJOR.MINOR.PATCH-PRERELEASE`。去掉 `v` 后，完整版本必须与 `package.json`、`src-tauri/Cargo.toml` 的 `[package]` 及 `src-tauri/tauri.conf.json` 一致。`--signed` 验证签名环境变量，`--artifacts <dir>` 验证安装包、签名与 `latest.json` 的对应关系。Windows 的 WiX 安装包使用单独的数字版本字段，发布前随应用版本核对 `src-tauri/tauri.windows.conf.json`。

[贡献指南](CONTRIBUTING.md) · [更新日志](CHANGELOG.md) · [许可证](LICENSE)
