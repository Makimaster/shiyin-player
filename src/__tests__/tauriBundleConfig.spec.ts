import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import packageManifest from "../../package.json";
import tauriConfig from "../../src-tauri/tauri.conf.json";
import windowsConfig from "../../src-tauri/tauri.windows.conf.json";
import macosConfig from "../../src-tauri/tauri.macos.conf.json";
import linuxConfig from "../../src-tauri/tauri.linux.conf.json";
import capabilities from "../../src-tauri/capabilities/default.json";

const workflow = (name: string) => readFileSync(resolve(process.cwd(), ".github", "workflows", name), "utf8");

describe("Tauri bundle config", () => {
  it("uses all targets in the shared config and platform-specific overrides", () => {
    expect(tauriConfig.bundle.targets).toEqual(["all"]);
    expect(windowsConfig.bundle.targets).toEqual(["msi", "nsis"]);
    expect(macosConfig.bundle.targets).toEqual(["app", "dmg"]);
    expect(linuxConfig.bundle.targets).toEqual(["deb", "appimage"]);
  });

  it("uses an opaque main window because the app paints its own background", () => {
    const mainWindow = tauriConfig.app.windows.find((window) => window.label === "main");

    expect(mainWindow?.transparent).toBe(false);
  });

  it("uses a frameless main window with minimum dimensions and explicit control permissions", () => {
    const mainWindow = tauriConfig.app.windows.find((window) => window.label === "main");

    expect(mainWindow).toMatchObject({ decorations: false, width: 1120, height: 700, minWidth: 880, minHeight: 580 });
    expect(capabilities.windows).toEqual(["main"]);
    expect(capabilities.permissions).toEqual(expect.arrayContaining([
      "core:event:default",
      "core:window:allow-minimize",
      "core:window:allow-toggle-maximize",
      "core:window:allow-close",
      "core:window:allow-start-dragging",
      "core:window:allow-is-maximized",
    ]));
    expect(capabilities.permissions).not.toContain("shell:allow-open");
  });

  it("uses the default bundled index.html entry for the main window", () => {
    const mainWindow = tauriConfig.app.windows.find((window) => window.label === "main");

    expect(Object.prototype.hasOwnProperty.call(mainWindow, "url")).toBe(false);
  });

  it("uses the same full version in all three manifests", () => {
    const cargo = readFileSync(resolve(process.cwd(), "src-tauri", "Cargo.toml"), "utf8");
    expect(cargo.split(/\r?\n\[/, 2)[0]).toContain(`version = "${packageManifest.version}"`);
    expect(tauriConfig.version).toBe(packageManifest.version);
  });

  it("has no backend sidecar in shared or platform-specific bundle configs", () => {
    for (const config of [tauriConfig, windowsConfig, macosConfig, linuxConfig]) {
      expect(JSON.stringify(config.bundle)).not.toContain("shiyin_backend");
    }
  });

  it("enforces CSP with scoped loopback, image and IPC sources", () => {
    const csp = tauriConfig.app.security.csp;
    expect(csp).toBeTruthy();
    expect(JSON.stringify(csp)).not.toContain("null");
    expect(csp).toMatchObject({
      "default-src": "'self'",
      "script-src": "'self'",
      "connect-src": "'self' ipc: http://ipc.localhost http://127.0.0.1:*",
      "img-src": "'self' http://127.0.0.1:* https://*.hdslb.com https://*.bilibili.com data: blob:",
      "media-src": "'self' http://127.0.0.1:* blob:",
      "style-src": "'self' 'unsafe-inline'",
    });
  });
});

describe("tauri updater 配置", () => {
  it("普通配置不包含无效 active 字段，也不包含占位发布配置", () => {
    expect(tauriConfig.plugins.updater).not.toHaveProperty("active");
    expect(tauriConfig.plugins.updater.pubkey).toBe("");
    expect(tauriConfig.plugins.updater.endpoints).toEqual([]);
  });

  it("前端更新入口必须在真实发布配置缺失时短路", () => {
    const settingsModal = readFileSync(resolve(process.cwd(), "src", "components", "overlays", "SettingsModal.vue"), "utf8");
    expect(settingsModal).toContain("VITE_TAURI_UPDATER_PUBLIC_KEY");
    expect(settingsModal).toContain("VITE_TAURI_UPDATER_ENDPOINT");
    expect(settingsModal).toContain("更新未配置");
    const guard = settingsModal.indexOf("if (!hasUpdaterConfig())");
    const updaterImport = settingsModal.indexOf('import("@tauri-apps/plugin-updater")');
    expect(guard).toBeGreaterThanOrEqual(0);
    expect(updaterImport).toBeGreaterThan(guard);
    expect(settingsModal.slice(guard, updaterImport)).toContain("return;");
    const rustSource = readFileSync(resolve(process.cwd(), "src-tauri", "src", "lib.rs"), "utf8");
    expect(rustSource).toContain("fn updater_is_configured()");
    expect(rustSource).toContain("option_env!(\"TAURI_UPDATER_PUBLIC_KEY\")");
  });
});

describe("M0 CI 工作流", () => {
  it("测试工作流构建前端并检查 Rust 格式、警告和锁定依赖", () => {
    const testWorkflow = workflow("test.yml");
    expect(testWorkflow).toContain("npm ci");
    expect(testWorkflow).toContain("npm run build");
    expect(testWorkflow).toContain("npm test -- --run");
    expect(testWorkflow).toContain("cargo fmt --check");
    expect(testWorkflow).toContain("cargo clippy --all-targets -- -D warnings");
    expect(testWorkflow).toContain("cargo test --locked");
    expect(testWorkflow).toContain("libwebkit2gtk-4.1-dev");
  });

  it("构建工作流覆盖三平台并拒绝缺失安装包", () => {
    const buildWorkflow = workflow("build.yml");
    expect(buildWorkflow).toContain("windows-latest");
    expect(buildWorkflow).toContain("ubuntu-22.04");
    expect(buildWorkflow).toContain("macos-15");
    expect(buildWorkflow).toContain("if-no-files-found: error");
    expect(buildWorkflow).toContain("npm run tauri -- build");
  });

  it("发布工作流使用仓库端点、签名密钥和 updater artifacts", () => {
    const releaseWorkflow = workflow("release.yml");
    expect(releaseWorkflow).toContain("github.repository");
    expect(releaseWorkflow).toContain("TAURI_SIGNING_PRIVATE_KEY");
    expect(releaseWorkflow).toContain("TAURI_SIGNING_PRIVATE_KEY_PASSWORD");
    expect(releaseWorkflow).toContain("createUpdaterArtifacts");
    expect(releaseWorkflow).toContain("latest.json");
    expect(releaseWorkflow).toContain('npm run release:preflight -- "$GITHUB_REF_NAME" --signed');
    expect(releaseWorkflow).toContain("needs: [preflight, test]");
    expect(releaseWorkflow).toContain("prerelease: ${{ contains(github.ref_name, '-') }}");
    expect(releaseWorkflow).not.toContain("workflow_dispatch:");
    expect(releaseWorkflow).toContain("缺少平台 updater 签名 artifact");
  });

  it.each(["test.yml", "build.yml", "release.yml"])("%s does not require Python packaging", (name) => {
    expect(workflow(name)).not.toMatch(/setup-python|setup-uv|python_backend|pyinstaller|shiyin_backend/);
  });
});
