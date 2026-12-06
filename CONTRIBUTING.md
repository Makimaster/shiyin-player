# 参与贡献

欢迎提交可复现的问题和范围明确的改进。较大变更请先通过 issue 说明目标、方案和验收标准。请遵守[行为准则](CODE_OF_CONDUCT.md)。

## 本地开发

准备 Node.js 22.13+、Rust stable 与平台对应的 Tauri 依赖。Windows 使用 MSVC C++、Windows SDK 及 WebView2。`ffmpeg` 可选。在仓库根运行 `npm ci` 和 `npm run dev`。路径含空格时请为路径加引号。

前端位于 `src/`，业务逻辑和 Tauri 命令位于 `src-tauri/src/`。调整 IPC 时请同步检查 Rust DTO 与 TypeScript 类型。媒体请求使用现有本机服务，前端测试通过 Bridge 注入 Mock。Rust 集成测试使用临时目录、内存凭据与本地 HTTP Mock。

## 提交与验证

使用 `feat:`、`fix:`、`docs:`、`ci:` 等提交前缀。一个提交解决一个具体问题。行为变更应有针对性的测试，Rust 代码须通过 `rustfmt` 和 Clippy。避免提交密钥、令牌、个人日志和忽略的构建产物。

```sh
```

涉及打包时，额外运行 `npm run tauri -- build`，记录安装包和可执行文件尺寸，在目标平台启动 Release 并验证日志及退出。PR 请列明具体验证结果和仍待验证的平台或路径。发布版本和变更记录见[更新日志](CHANGELOG.md)。
