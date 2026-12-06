import { vi } from "vitest";
import { setBridgeAdapter } from "@/services/bridge";
import type { DownloadJob, PublicSettingsDto, Track } from "@/types";
export const media = { baseUrl: "http://127.0.0.1:9999", token: "test+token" };
export const track: Track = { id: "local-id", relPath: "song.mp3", subdir: "", title: "海岸线", author: "歌手", album: "夜色", duration: 125, ext: ".mp3", size: 10, mtimeMs: 1, bvid: "BV1Ab2Cd3Ef4", source: "local", coverKey: "0123456789abcdef.png", addedAt: "" };
export const job: DownloadJob = { id: "job-id", bvid: track.bvid, progress: 0, status: "queued", error: null, track: null, createdAt: "2026-01-01", updatedAt: "2026-01-01" };
export const settings: PublicSettingsDto = {
  aiProvider: "openai", musicDir: "", downloadDir: "", ffmpegBin: "ffmpeg", downloadConcurrency: 3, danmakuEnabled: true,
  lowPowerMode: false, biliCookieConfigured: true, biliCookiePreview: "abc***1234", aiConfigured: true, effectiveModel: "gpt-4o", secretStorage: "keyring",
  providers: ([
    ["deepseek", "DeepSeek", "deepseek-chat", "https://api.deepseek.com/v1"],
    ["qwen", "阿里百炼 · 通义千问", "qwen-plus", "https://dashscope.aliyuncs.com/compatible-mode/v1"],
    ["openai", "OpenAI", "gpt-4o", "https://api.openai.com/v1"],
  ] as const).map(([id, name, model, defaultBaseUrl]) => ({ id, name, model, defaultBaseUrl, defaultModel: model, protocol: "openai",
    baseUrl: null, keyUrl: null, configured: id === "openai", keyPreview: id === "openai" ? "sk-***1234" : "" })),
};
export function mockBridge(handler: (name: string, args?: Record<string, unknown>) => unknown = () => undefined) {
  const subscriptions = new Map<string, (payload: unknown) => void>();
  const unlisten = vi.fn();
  const invoke = vi.fn(async (name: string, args?: Record<string, unknown>) => handler(name, args));
  setBridgeAdapter({ invoke: <T>(command: string, args?: Record<string, unknown>) => invoke(command, args) as Promise<T>,
    async listen<T>(event: string, cb: (payload: T) => void) {
      subscriptions.set(event, (payload) => cb(payload as T));
      return () => { subscriptions.delete(event); unlisten(event); };
    }, channel: (cb) => cb });
  return { invoke, unlisten, emit: (name: string, payload: unknown) => subscriptions.get(name)?.(payload) };
}
