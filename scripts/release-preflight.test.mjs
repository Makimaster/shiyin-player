import { mkdtempSync, mkdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { validateRelease } from "./release-preflight.mjs";

const roots = [];

function repoFixture(version = "1.0.0", wixVersion) {
  const root = mkdtempSync(join(tmpdir(), "shiyin-release-preflight-"));
  roots.push(root);
  mkdirSync(join(root, "src-tauri"), { recursive: true });
  writeFileSync(join(root, "package.json"), JSON.stringify({ version }));
  writeFileSync(join(root, "src-tauri", "tauri.conf.json"), JSON.stringify({ version }));
  writeFileSync(join(root, "src-tauri", "tauri.windows.conf.json"), JSON.stringify({
    bundle: { windows: { wix: { version: wixVersion } } },
  }));
  writeFileSync(join(root, "src-tauri", "Cargo.toml"), `[package]\nname = "shiyin-player"\nversion = "${version}"\n\n[dependencies.example]\nversion = "0.1.0"\n`);
  return root;
}

function artifactFixture(root) {
  const artifacts = join(root, "release-assets");
  mkdirSync(artifacts);
  const files = {
    "Shiyin Player.exe": "windows-signature",
    "Shiyin Player.AppImage": "linux-signature",
    "Shiyin Player.app.tar.gz": "mac-signature",
  };
  for (const [name, signature] of Object.entries(files)) {
    writeFileSync(join(artifacts, name), "artifact");
    writeFileSync(join(artifacts, `${name}.sig`), `${signature}\n`);
  }
  writeFileSync(join(artifacts, "latest.json"), JSON.stringify({
    version: "1.0.0",
    notes: "Shiyin Player 1.0.0",
    platforms: {
      "windows-x86_64": { signature: "windows-signature", url: "https://github.com/example/player/releases/download/v1.0.0/Shiyin%20Player.exe" },
      "linux-x86_64": { signature: "linux-signature", url: "https://github.com/example/player/releases/download/v1.0.0/Shiyin%20Player.AppImage" },
      "darwin-aarch64": { signature: "mac-signature", url: "https://github.com/example/player/releases/download/v1.0.0/Shiyin%20Player.app.tar.gz" },
    },
  }));
  return artifacts;
}

describe("release preflight", () => {
  afterEach(() => roots.splice(0).forEach((root) => rmSync(root, { recursive: true, force: true })));

  it("accepts a matching stable tag", () => {
    expect(validateRelease({ rootDir: repoFixture(), tag: "v1.0.0" })).toMatchObject({ version: "1.0.0" });
  });

  it("accepts a prerelease tag when all three versions match exactly", () => {
    expect(validateRelease({ rootDir: repoFixture("2.0.0-alpha.1", "2.0.0.1"), tag: "v2.0.0-alpha.1" })).toMatchObject({ version: "2.0.0-alpha.1" });
  });

  it.each(["2.0.0.9", "2.0.0.65535"])("accepts prerelease WiX revision %s", (wixVersion) => {
    const tag = "v2.0.0-rc.2";
    expect(() => validateRelease({ rootDir: repoFixture(tag.slice(1), wixVersion), tag })).not.toThrow();
  });

  it.each([undefined, null, 2, "2.0.0", "2.0.0.0", "2.0.0.-1", "2.0.0.65536", "2.0.1.1", "2.0.0.1.2", "2.0.0.1\n"])("rejects invalid prerelease WiX version %s", (wixVersion) => {
    const tag = "v2.0.0-alpha.1";
    expect(() => validateRelease({ rootDir: repoFixture(tag.slice(1), wixVersion), tag })).toThrow(/wix\.version/);
  });

  it.each([undefined, "2.0.0", "2.0.0.0"])("accepts stable WiX version %s", (wixVersion) => {
    expect(() => validateRelease({ rootDir: repoFixture("2.0.0", wixVersion), tag: "v2.0.0" })).not.toThrow();
  });

  it.each([null, "2.0.0.1", "2.1.0", "2.0.0-alpha.1"])("rejects invalid stable WiX version %s", (wixVersion) => {
    expect(() => validateRelease({ rootDir: repoFixture("2.0.0", wixVersion), tag: "v2.0.0" })).toThrow(/wix\.version/);
  });

  it("rejects a tag outside the MSI major/minor/build limits", () => {
    expect(() => validateRelease({ rootDir: repoFixture("256.0.0"), tag: "v256.0.0" })).toThrow(/wix\.version/);
  });

  it.each(["2.0.0", "v2", "v02.0.0", "v2.0.0-alpha.01", "v2.0.0-"])("rejects malformed tag %s", (tag) => {
    expect(() => validateRelease({ rootDir: repoFixture(), tag })).toThrow(/v\* tag/);
  });

  it.each([
    ["2.0.0", "v2.0.0-alpha.1"],
    ["2.0.0-alpha.1", "v2.0.0"],
    ["2.0.0-alpha.2", "v2.0.0-alpha.1"],
  ])("rejects package.json %s for tag %s", (version, tag) => {
    expect(() => validateRelease({ rootDir: repoFixture(version), tag })).toThrow(/package\.json/);
  });

  it("rejects a mismatched Tauri version", () => {
    const root = repoFixture("2.0.0-alpha.1");
    writeFileSync(join(root, "src-tauri", "tauri.conf.json"), JSON.stringify({ version: "2.0.0" }));
    expect(() => validateRelease({ rootDir: root, tag: "v2.0.0-alpha.1" })).toThrow(/tauri\.conf\.json/);
  });

  it("rejects a mismatched Cargo package version even if a dependency version matches", () => {
    const root = repoFixture("2.0.0");
    writeFileSync(join(root, "src-tauri", "Cargo.toml"), '[package]\nversion = "2.0.0-alpha.1"\n[dependencies.example]\nversion = "2.0.0"\n');
    expect(() => validateRelease({ rootDir: root, tag: "v2.0.0" })).toThrow(/Cargo\.toml/);
  });

  it("requires both signing values when signed mode is requested", () => {
    expect(() => validateRelease({ rootDir: repoFixture(), tag: "v1.0.0", signed: true, env: {} })).toThrow(/TAURI_UPDATER_PUBLIC_KEY/);
    expect(() => validateRelease({ rootDir: repoFixture(), tag: "v1.0.0", signed: true, env: { TAURI_UPDATER_PUBLIC_KEY: "public" } })).toThrow(/TAURI_SIGNING_PRIVATE_KEY/);
  });

  it("accepts the merged updater artifacts and manifest", () => {
    const root = repoFixture();
    expect(validateRelease({ rootDir: root, tag: "v1.0.0", artifactsDir: artifactFixture(root) })).toMatchObject({ artifactsChecked: true });
  });

  it("matches the URL basename to a signed artifact in a bundle subdirectory", () => {
    const root = repoFixture();
    const artifacts = artifactFixture(root);
    const nsis = join(artifacts, "nsis");
    mkdirSync(nsis);
    for (const name of ["Shiyin Player.exe", "Shiyin Player.exe.sig"]) {
      renameSync(join(artifacts, name), join(nsis, name));
    }
    expect(validateRelease({ rootDir: root, tag: "v1.0.0", artifactsDir: artifacts })).toMatchObject({ artifactsChecked: true });
  });

  it("rejects an orphan signature", () => {
    const root = repoFixture();
    const artifacts = artifactFixture(root);
    writeFileSync(join(artifacts, "orphan.exe.sig"), "signature");
    expect(() => validateRelease({ rootDir: root, tag: "v1.0.0", artifactsDir: artifacts })).toThrow(/对应 artifact/);
  });

  it("rejects missing or inconsistent latest.json platform entries", () => {
    const root = repoFixture();
    const artifacts = artifactFixture(root);
    writeFileSync(join(artifacts, "latest.json"), JSON.stringify({ version: "1.0.0", platforms: {} }));
    expect(() => validateRelease({ rootDir: root, tag: "v1.0.0", artifactsDir: artifacts })).toThrow(/windows-x86_64/);
  });
});
