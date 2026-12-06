import { existsSync, lstatSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import process from "node:process";

// SemVer release and prerelease tags, with no build metadata in release names.
const releaseTag = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;

function jsonFile(path) {
  try { return JSON.parse(readFileSync(path, "utf8")); }
  catch (error) { throw new Error(`Invalid JSON in ${path}: ${error.message}`); }
}

function validateWixVersion(root, base, prerelease) {
  const file = "src-tauri/tauri.windows.conf.json";
  const version = jsonFile(join(root, file)).bundle?.windows?.wix?.version;
  const field = `${file} bundle.windows.wix.version`;
  const [major, minor, patch] = base.split(".").map(Number);
  if (major > 255 || minor > 255 || patch > 65535) {
    throw new Error(`${field}: ${base} exceeds MSI limits (255.255.65535)`);
  }
  if (!prerelease) {
    if (version === undefined || version === base || version === `${base}.0`) return;
    throw new Error(`${field} must be omitted, ${base}, or ${base}.0 for a stable tag`);
  }
  const parts = typeof version === "string" ? version.split(".") : [];
  const revision = parts[3];
  if (parts.length !== 4 || parts.slice(0, 3).join(".") !== base || !revision ||
      /\D/.test(revision) || Number(revision) < 1 || Number(revision) > 65535) {
    throw new Error(`${field} must be ${base}.N with N in 1..65535 for a prerelease tag`);
  }
}

function cargoPackageVersion(path) {
  const manifest = readFileSync(path, "utf8");
  const [, packageTable] = manifest.split(/^\s*\[package\]\s*(?:#.*)?$/m, 2);
  const fields = packageTable?.split(/^\s*\[/m, 1)[0];
  return fields?.match(/^[\t ]*version\s*=\s*(?:"([^"]+)"|'([^']+)')[\t ]*(?:#.*)?$/m)?.slice(1).find(Boolean);
}

function filesUnder(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...filesUnder(path));
    else if (entry.isFile()) out.push(path);
  }
  return out;
}

export function validateRelease({ rootDir = process.cwd(), tag = process.env.GITHUB_REF_NAME, signed = false, artifactsDir, env = process.env } = {}) {
  const match = releaseTag.exec(tag ?? "");
  if (!match || match[0] !== tag || match[4]?.split(".").some((part) => /^0\d+$/.test(part))) {
    throw new Error("Release preflight requires a v* tag in vMAJOR.MINOR.PATCH[-PRERELEASE] format");
  }
  const version = tag.slice(1);
  for (const file of ["package.json", "src-tauri/tauri.conf.json", "src-tauri/Cargo.toml"]) {
    const path = join(rootDir, file);
    const actual = file.endsWith(".toml") ? cargoPackageVersion(path) : jsonFile(path).version;
    if (actual !== version) throw new Error(`${file} version ${actual ?? "missing"} does not match ${version}`);
  }
  validateWixVersion(rootDir, match.slice(1, 4).join("."), Boolean(match[4]));
  if (signed) {
    if (!env.TAURI_UPDATER_PUBLIC_KEY) throw new Error("TAURI_UPDATER_PUBLIC_KEY is required");
    if (!env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY is required");
  }
  if (artifactsDir) {
    const dir = resolve(rootDir, artifactsDir);
    if (!existsSync(dir) || !lstatSync(dir).isDirectory()) throw new Error(`Artifacts directory missing: ${dir}`);
    const files = filesUnder(dir);
    if (!files.length) throw new Error("Artifacts directory contains no files");
    const names = new Set(files.map((file) => relative(dir, file).replaceAll("\\", "/")));
    const recognized = /(?:\.sig|\.msi|\.deb|\.appimage|\.dmg|\.exe|\.app\.tar\.gz)$/i;
    let recognizedCount = 0;
    for (const file of files) {
      const rel = relative(dir, file).replaceAll("\\", "/");
      if (rel.toLowerCase().endsWith(".sig") && !names.has(rel.slice(0, -4))) throw new Error(`${rel} has no 对应 artifact`);
      if (recognized.test(rel)) recognizedCount += 1;
    }
    if (!recognizedCount) throw new Error("Artifacts directory contains no recognized installer or signature artifacts");
    const latestPath = join(dir, "latest.json");
    const latest = jsonFile(latestPath);
    if (latest.version !== version) throw new Error(`latest.json version ${latest.version} does not match ${version}`);
    const platforms = latest.platforms || {};
    const mappings = { "windows-x86_64": ".exe", "linux-x86_64": ".appimage", "darwin-aarch64": ".app.tar.gz" };
    for (const [platform, suffix] of Object.entries(mappings)) {
      const entry = platforms[platform];
      if (!entry) throw new Error(`latest.json missing ${platform}`);
      if (!entry.signature || !entry.url) throw new Error(`latest.json ${platform} requires signature and url`);
      let filename;
      try { filename = decodeURIComponent(new URL(entry.url).pathname.split("/").pop()); } catch { throw new Error(`latest.json ${platform} has invalid url`); }
      const matches = [...names].filter((name) => basename(name) === filename && name.toLowerCase().endsWith(suffix));
      if (matches.length > 1) throw new Error(`latest.json ${platform} references an ambiguous artifact: ${filename}`);
      const [artifact] = matches;
      if (!artifact || !names.has(`${artifact}.sig`)) throw new Error(`latest.json ${platform} references missing artifact`);
      const sig = readFileSync(join(dir, `${artifact}.sig`), "utf8").trim();
      if (sig !== entry.signature) throw new Error(`latest.json ${platform} signature does not match`);
    }
    return { tag, version, artifactsChecked: true };
  }
  return { tag, version, artifactsChecked: false };
}

function cli() {
  const args = process.argv.slice(2);
  let tag; let signed = false; let artifactsDir;
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--signed") signed = true;
    else if (args[i] === "--artifacts" && args[i + 1]) artifactsDir = args[++i];
    else if (args[i].startsWith("--")) throw new Error("Usage: node scripts/release-preflight.mjs <v* tag> [--signed] [--artifacts <dir>]");
    else if (!tag) tag = args[i];
    else throw new Error("Usage: node scripts/release-preflight.mjs <v* tag> [--signed] [--artifacts <dir>]");
  }
  const result = validateRelease({ tag, signed, artifactsDir });
  console.log(`Release preflight passed for ${result.tag}`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try { cli(); } catch (error) { console.error(`Release preflight failed: ${error.message}`); process.exitCode = 1; }
}
