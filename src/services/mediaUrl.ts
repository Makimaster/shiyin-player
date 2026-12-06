import { shallowRef } from "vue";
import type { MediaServerInfo, Track } from "@/types";
import { getMediaServerInfo } from "./bridge";

const media = shallowRef<MediaServerInfo>();
let pending: Promise<MediaServerInfo> | undefined;
export function initMediaUrls() {
  if (media.value) return Promise.resolve(media.value);
  return pending ??= getMediaServerInfo().then((info) => { media.value = info; return info; }).finally(() => { pending = undefined; });
}
export function resetMediaUrls() { media.value = undefined; }
function mediaUrl(route: string, key: string) {
  const info = media.value;
  return info && key ? `${info.baseUrl.replace(/\/$/, "")}/media/${route}/${encodeURIComponent(key)}?token=${encodeURIComponent(info.token)}` : "";
}
function withCid(url: string, cid?: number | null) {
  return url && typeof cid === "number" && Number.isInteger(cid) && cid > 0 ? `${url}&cid=${cid}` : url;
}
export function trackStreamUrl(track: Track) {
  return track.source === "bili" ? withCid(mediaUrl("bili", track.bvid), track.cid) : mediaUrl("track", track.id);
}
export function biliVideoUrl(bvid?: string | null, cid?: number | null) {
  return bvid ? withCid(mediaUrl("bili-video", bvid), cid) : "";
}
export function coverImageUrl(trackOrKey: Track | string | null | undefined) {
  if (typeof trackOrKey === "string") return mediaUrl("cover", trackOrKey);
  if (trackOrKey?.source === "bili") return httpsCover(trackOrKey.remoteCover);
  return mediaUrl("cover", trackOrKey?.coverKey ?? "");
}
export function httpsCover(value?: string | null) {
  if (!value) return "";
  try { return new URL(value).protocol === "https:" ? value : ""; } catch { return ""; }
}
