export interface Track {
  id: string; relPath: string; subdir: string; title: string; author: string; album: string;
  duration: number; ext: string; size: number; mtimeMs: number; bvid: string; cid?: number;
  source: "local" | "bili"; coverKey: string; addedAt: string; remoteCover?: string;
}
export type AppMode = "local" | "cloud";
export interface BiliVideoPage { cid: number; page: number; part: string; duration: number }
export interface BiliCollectionEpisode {
  bvid: string; cid: number; title: string; author: string; duration: number; cover: string;
}
export interface BiliCollection { id: number; title: string; episodes: BiliCollectionEpisode[] }
export interface BiliVideoInfo {
  bvid: string; cid: number; title: string; author: string; duration: number; cover: string;
  pages?: BiliVideoPage[]; collection?: BiliCollection | null;
}
export interface BiliSearchItem extends Omit<BiliVideoInfo, "cid" | "pages" | "collection"> { play: number }
export interface BiliSearchResult { total: number; videos: BiliSearchItem[] }
export interface DanmakuItem { time: number; type: number; text: string; color: string; size: "small" | "normal" | "large" }
export interface DownloadJob {
  id: string; bvid: string; status: "queued" | "downloading" | "transcoding" | "completed" | "failed" | "cancelled";
  progress: number; track: Track | null; error: string | null; createdAt: string; updatedAt: string;
}
export function cloudTrack(
  info: Pick<BiliVideoInfo, "bvid" | "title" | "author"> & {
    cid?: number | null; duration?: number | null; cover?: string | null; album?: string | null;
  },
): Track {
  const validCid = typeof info.cid === "number" && Number.isInteger(info.cid) && info.cid > 0 ? info.cid : undefined;
  return {
    id: validCid ? `bili_${info.bvid}_${validCid}` : `bili_${info.bvid}`,
    bvid: info.bvid,
    ...(validCid ? { cid: validCid } : {}),
    title: info.title,
    author: info.author,
    duration: info.duration ?? 0,
    remoteCover: info.cover ?? undefined,
    source: "bili",
    ext: ".m4a",
    relPath: "",
    subdir: "",
    album: info.album ?? "",
    size: 0,
    mtimeMs: 0,
    coverKey: "",
    addedAt: "",
  };
}
