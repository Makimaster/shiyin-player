import type { Track } from "./track";
export type AiProvider = "deepseek" | "qwen" | "kimi" | "zhipu" | "minimax" | "volcengine" | "siliconflow" | "openai" | "anthropic" | "gemini" | "custom";
export type SecretUpdate = { action: "keep" } | { action: "set"; value: string } | { action: "clear" };
export interface Settings {
  aiProvider: AiProvider; musicDir: string; downloadDir: string; ffmpegBin: string;
  downloadConcurrency: number; danmakuEnabled: boolean; lowPowerMode: boolean;
}
export interface ProviderSettings {
  id: AiProvider; name: string; protocol: "openai" | "anthropic" | "gemini";
  defaultBaseUrl: string; defaultModel: string; keyUrl: string | null; model: string; baseUrl: string | null;
  configured: boolean; keyPreview: string;
}
export interface ModelOption { id: string; label: string }
export interface PublicSettingsDto extends Settings {
  providers: ProviderSettings[]; biliCookieConfigured: boolean; biliCookiePreview: string; aiConfigured: boolean;
  effectiveModel: string; secretStorage: "keyring" | "file" | "memory";
}
export type SaveSettingsInput = Partial<Settings & {
  provider: { id: AiProvider; model?: string; baseUrl?: string; apiKey?: SecretUpdate }; biliSessdata: SecretUpdate;
}>;
export interface AppInfo { version: string; platform: string; logDir: string }
export interface HealthCheck {
  status: string; musicDir: string; trackCount: number; mediaServerReady: boolean;
  aiConfigured: boolean; aiProvider: AiProvider; aiModel: string; ffmpegAvailable: boolean;
}
export interface MediaServerInfo { baseUrl: string; token: string }
export interface TrackSearchResult { total: number; tracks: Track[] }
export interface TrackPage extends TrackSearchResult { offset: number; limit: number }
export interface LibraryUpdate { total: number; added: number; updated: number; removed: number }
export interface ScanResult extends LibraryUpdate { tracks: Track[] }
export interface ImportTracksResult extends TrackSearchResult { added: number; skipped: number }
