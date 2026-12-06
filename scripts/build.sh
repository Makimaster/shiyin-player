#!/bin/bash
# 拾音 Shiyin Player — macOS / Linux 构建脚本
# 用法: bash scripts/build.sh

set -e

PROJECT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_DIR"

echo "======================================"
echo "  拾音 Shiyin Player — 生产构建"
echo "======================================"
echo ""

# 1. 安装前端依赖
echo "[1/2] 安装前端依赖..."
npm ci --include=dev

# 2. 构建 Tauri 安装包（beforeBuildCommand 负责前端构建）
echo "[2/2] 构建 Tauri 桌面安装包..."
npm run tauri -- build

echo ""
echo "======================================"
echo "  构建完成!"
echo "  安装包: src-tauri/target/release/bundle/"
echo "======================================"
