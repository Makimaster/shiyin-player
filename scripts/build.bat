@echo off
chcp 65001 >nul
setlocal
echo ======================================
echo   拾音 Shiyin Player — 生产构建
echo ======================================
echo.

set "PROJECT_DIR=%~dp0.."
cd /d "%PROJECT_DIR%" || exit /b 1

:: 1. 安装前端依赖（失败即停）
echo [1/2] 安装前端依赖...
call npm ci --include=dev
if errorlevel 1 (
    echo 前端依赖安装失败!
    exit /b 1
)

:: 2. 构建 Tauri 安装包（beforeBuildCommand 负责前端构建）
echo [2/2] 构建 Tauri 安装包...
call npm run tauri -- build
if errorlevel 1 (
    echo Tauri 构建失败! 请确保已安装 Rust + VS Build Tools 2022
    exit /b 1
)

echo.
echo ======================================
echo   构建完成!
echo   安装包: src-tauri\target\release\bundle\
echo ======================================
exit /b 0
