// 现有业务请求契约，后续里程碑迁移至 Tauri IPC。

export function apiUrl(path: string) {
  return `/api${path}`;
}

export interface HealthStatus {
  aiConfigured: boolean;
  musicDir: string;
  ffmpegAvailable: boolean;
}

export async function checkHealth() {
  return request<HealthStatus>("/health");
}

export interface ApiConfig {
  ai_provider?: string;
  ai_model?: string;
  anthropic_model?: string;
  anthropic_base_url?: string;
  openai_model?: string;
  openai_base_url?: string;
  gemini_model?: string;
  anthropic_configured?: boolean;
  openai_configured?: boolean;
  gemini_configured?: boolean;
  music_dir?: string;
  download_dir?: string;
  ffmpeg_bin?: string;
  download_concurrency?: number;
}

export interface SaveApiConfig {
  ai_provider: string;
  ai_model: string;
  anthropic_api_key?: string;
  anthropic_base_url?: string;
  openai_api_key?: string;
  openai_base_url?: string;
  openai_model?: string;
  gemini_api_key?: string;
  gemini_model?: string;
  music_dir?: string;
  download_dir?: string;
  ffmpeg_bin?: string;
  download_concurrency?: number;
}

async function request<T>(path: string, options?: RequestInit): Promise<T> {
  const res = await fetch(apiUrl(path), {
    signal: AbortSignal.timeout(8000),   // 8 秒超时，防止后端无响应时 fetch 永久挂起
    ...options,
    headers: {
      "Content-Type": "application/json",
      ...options?.headers,
    },
  });

  if (!res.ok) {
    const body = await res.json().catch(() => ({ detail: res.statusText }));
    throw new Error(body.detail || `HTTP ${res.status}`);
  }

  return res.json();
}

// ── Search ─────────────────────────────────────────────

export async function searchLocal(q: string, limit = 50) {
  const params = new URLSearchParams({ q, limit: String(limit) });
  return request<{ total: number; tracks: any[] }>(`/search?${params}`);
}

export async function scanLibrary() {
  return request<{ total: number; tracks: any[] }>("/tracks/scan");
}

// ── Bilibili ────────────────────────────────────────────

export async function searchBili(keyword: string, page = 1) {
  const params = new URLSearchParams({ keyword, page: String(page) });
  return request<{ total: number; videos: any[] }>(`/bili/search?${params}`);
}

export async function getBiliInfo(bvid: string) {
  return request<{ bvid: string; cid: number; title: string; duration: number; cover: string }>(
    `/bili/info?bvid=${bvid}`,
  );
}

export async function getDanmaku(bvid: string, cid?: number) {
  let url = `/bili/danmaku?bvid=${bvid}`;
  if (cid) url += `&cid=${cid}`;
  return request<{ cid: number; total: number; items: any[] }>(url);
}

// ── Download ────────────────────────────────────────────

export async function createDownload(bvids: string[]) {
  return request<{ jobs: any[] }>("/download", {
    method: "POST",
    body: JSON.stringify({ bvids }),
  });
}

export function openDownloadStream(signal: AbortSignal) {
  return fetch(apiUrl("/download/stream"), { signal });
}

export async function loadApiConfig() {
  return request<ApiConfig>("/config");
}

export async function saveApiConfig(data: SaveApiConfig) {
  return request<ApiConfig>("/config", {
    method: "POST",
    body: JSON.stringify(data),
  });
}

// ── Chat SSE（兼容包装器）─────────────────────────────────
// SSE 核心实现: @/composables/useSSE.ts (sseFetch)
// 此包装器保持旧的参数签名兼容性
import { sseFetch } from "@/composables/useSSE";

export function chatSSE(
  message: string, mode: string,
  history: { role: string; content: string }[],
  onEvent: (event: string, data: any) => void,
  onError: (err: Error) => void,
  onDone: () => void,
): AbortController {
  return sseFetch(
    apiUrl("/chat"),
    { message, mode, history },
    onEvent, onError, onDone,
  );
}
