# 参与贡献

欢迎提交可复现的 Bug、使用反馈和范围明确的改进。较大功能先通过 issue 说明问题、方案和验收标准，再开始实现。

## 本地开发

准备 Node.js 22.13+、Rust stable、`rustfmt`、`clippy` 和对应平台的 Tauri 系统依赖。在仓库根运行 `npm ci` 和 `npm run dev`。浏览器预览运行 `npm run dev:frontend`。

## 提交与验证

使用 `feat:`、`fix:`、`docs:`、`ci:` 等前缀和中文说明。一个提交解决一个具体问题，避免无关格式化和依赖更新。行为变更需有能复现问题的测试。

```sh
npm run build
npm test -- --run
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

打包改动需验证 `npm run tauri -- build` 及生成的安装包。PR 说明问题、实际行为变化、验证命令和仍未验证的平台。仅使用模拟数据，清理截图和日志里的密钥、Cookie、个人路径和对话。

遵循[行为准则](CODE_OF_CONDUCT.md)。发布版本与未发布变更记录在[更新日志](CHANGELOG.md)。
