import { biliInfo } from "./bridge";
import { cloudTrack, type BiliVideoInfo, type Track } from "@/types";

export interface BiliSeriesGroup {
  kind: "pages" | "collection";
  title: string;
  tracks: Track[];
}

const cache = new Map<string, BiliVideoInfo>();
const inflight = new Map<string, Promise<BiliVideoInfo>>();

export function getCachedBiliInfo(bvid: string): Promise<BiliVideoInfo> {
  const cached = cache.get(bvid);
  if (cached) return Promise.resolve(cached);
  const running = inflight.get(bvid);
  if (running) return running;
  const req = biliInfo(bvid)
    .then((info) => {
      cache.set(bvid, info);
      return info;
    })
    .finally(() => {
      inflight.delete(bvid);
    });
  inflight.set(bvid, req);
  return req;
}

export function resetBiliInfoCache() {
  cache.clear();
  inflight.clear();
}

export function extractBiliSeriesGroups(info: BiliVideoInfo): BiliSeriesGroup[] {
  const groups: BiliSeriesGroup[] = [];
  if (info.pages && info.pages.length > 1) {
    groups.push({
      kind: "pages",
      title: `分 P 列表 · ${info.pages.length} 集`,
      tracks: info.pages.map((p) =>
        cloudTrack({
          bvid: info.bvid,
          cid: p.cid,
          title: p.part?.trim() ? `P${p.page} ${p.part.trim()}` : `${info.title} (P${p.page})`,
          author: info.author,
          duration: p.duration,
          cover: info.cover,
          album: info.title,
        }),
      ),
    });
  }
  if (info.collection && info.collection.episodes.length > 1) {
    const col = info.collection;
    groups.push({
      kind: "collection",
      title: `合集《${col.title}》· ${col.episodes.length} 首`,
      tracks: col.episodes.map((ep) =>
        cloudTrack({
          bvid: ep.bvid,
          cid: ep.cid || undefined,
          title: ep.title,
          author: ep.author || info.author,
          duration: ep.duration,
          cover: ep.cover || info.cover,
          album: col.title,
        }),
      ),
    });
  }
  return groups;
}
