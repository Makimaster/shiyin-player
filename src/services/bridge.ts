import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AgentEvent, AppInfo, BiliSearchResult, BiliVideoInfo, DanmakuItem, DownloadJob, HealthCheck,
  AiProvider, ImportTracksResult, LibraryUpdate, MediaServerInfo, ModelOption, PublicSettingsDto, SaveSettingsInput, ScanResult, SendChatParams, TrackPage, TrackSearchResult } from "@/types";

type Args = Record<string, unknown>;
export interface BridgeAdapter {
  invoke<T>(command: string, args?: Args): Promise<T>;
  listen<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn>;
  channel<T>(handler: (payload: T) => void): unknown;
}
const tauri: BridgeAdapter = {
  invoke,
  listen: <T>(event: string, handler: (payload: T) => void) => listen<T>(event, ({ payload }) => handler(payload)),
  channel: (handler) => new Channel(handler),
};
let adapter = tauri;
export function setBridgeAdapter(next: BridgeAdapter) { adapter = next; }
export function resetBridgeAdapter() { adapter = tauri; }
export function bridgeAvailable() { return adapter !== tauri || isTauri(); }
export function errorMessage(error: unknown, fallback: string) {
  return error && typeof error === "object" && "message" in error && typeof error.message === "string" ? error.message : fallback;
}
export const getAppInfo = () => adapter.invoke<AppInfo>("get_app_info");
export const healthCheck = () => adapter.invoke<HealthCheck>("health_check");
export const getMediaServerInfo = () => adapter.invoke<MediaServerInfo>("get_media_server_info");
export const getSettings = () => adapter.invoke<PublicSettingsDto>("get_settings");
export const saveSettings = (patch: SaveSettingsInput) => adapter.invoke<PublicSettingsDto>("save_settings", { patch });
export const fetchProviderModels = (params: { providerId: AiProvider; apiKey?: string; baseUrl?: string }) => adapter.invoke<ModelOption[]>("fetch_provider_models", { params });
export const scanLibrary = () => adapter.invoke<ScanResult>("scan_library");
export const importTracks = (paths: string[]) => adapter.invoke<ImportTracksResult>("import_tracks", { paths });
export const removeTrackFromLibrary = (trackId: string) => adapter.invoke<boolean>("remove_track_from_library", { trackId });
export const deleteTrackToTrash = (trackId: string) => adapter.invoke<boolean>("delete_track_to_trash", { trackId });
export const restoreHiddenTracks = () => adapter.invoke<number>("restore_hidden_tracks");
export const listTracks = (offset = 0, limit = 100) => adapter.invoke<TrackPage>("list_tracks", { offset, limit });
export const searchLocal = (params: { query?: string; title?: string; author?: string; subdir?: string; limit?: number }) => adapter.invoke<TrackSearchResult>("search_local", { params });
export const biliSearch = (keyword: string, page = 1) => adapter.invoke<BiliSearchResult>("bili_search", { keyword, page });
export const biliInfo = (bvid: string) => adapter.invoke<BiliVideoInfo>("bili_info", { bvid });
export const biliDanmaku = (bvid?: string, cid?: number) => adapter.invoke<{ cid: number; total: number; items: DanmakuItem[] }>("bili_danmaku", { bvid, cid });
export const enqueueDownloads = (bvids: string[]) => adapter.invoke<DownloadJob[]>("enqueue_downloads", { bvids });
export const listDownloads = () => adapter.invoke<DownloadJob[]>("list_downloads");
export const retryDownload = (jobId: string) => adapter.invoke<DownloadJob>("retry_download", { jobId });
export const cancelDownload = (jobId: string) => adapter.invoke<boolean>("cancel_download", { jobId });
export const sendChat = (params: SendChatParams, handler: (event: AgentEvent) => void) => adapter.invoke<string>("send_chat", { params, onEvent: adapter.channel(handler) });
export const cancelChat = (requestId: string) => adapter.invoke<boolean>("cancel_chat", { requestId });
export const onLibraryUpdated = (handler: (data: LibraryUpdate) => void) => adapter.listen("library://updated", handler);
export const onDownloadUpdated = (handler: (data: DownloadJob) => void) => adapter.listen("download://updated", handler);
