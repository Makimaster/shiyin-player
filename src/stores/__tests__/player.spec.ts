import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { createPinia, disposePinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { usePlayerStore } from "../player";
import { useDanmakuStore } from "../danmaku";
import { useToastStore } from "../toast";
import { biliVideoUrl, initMediaUrls, resetMediaUrls, trackStreamUrl } from "@/services/mediaUrl";
import { resetBridgeAdapter } from "@/services/bridge";
import { cloudTrack } from "@/types";
import { mockBridge, media, track } from "@/__tests__/bridgeFixtures";

let pinia: ReturnType<typeof createPinia>;
beforeEach(async () => {
  localStorage.clear();
  pinia = createPinia(); setActivePinia(pinia);
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});
  mockBridge((name) => name === "bili_danmaku" ? { cid: 777, total: 1, items: [{ time: 1, type: 1, text: "分P弹幕", color: "#fff", size: "normal" }] } : media);
  await initMediaUrls();
});
afterEach(() => { disposePinia(pinia); vi.restoreAllMocks(); resetBridgeAdapter(); resetMediaUrls(); localStorage.clear(); });

it("uses authenticated local and cloud sources, including downloaded tracks with a BVID", () => {
  const player = usePlayerStore(); player.playTrack(track);
  expect(player.audio.crossOrigin).toBe("anonymous");
  expect(player.audio.src).toBe(`${media.baseUrl}/media/track/local-id?token=${encodeURIComponent(media.token)}`);
  player.playTrack(cloudTrack({ ...track, cover: "https://i.hdslb.com/cover.png" }));
  expect(player.audio.src).toBe(`${media.baseUrl}/media/bili/${track.bvid}?token=${encodeURIComponent(media.token)}`);
});

it.each(["sequence", "all", "one", "shuffle"] as const)("handles native ended in %s mode", (mode) => {
  const player = usePlayerStore();
  player.addTracks([track, { ...track, id: "second" }], false);
  player.playIndex(mode === "all" ? 1 : 0);
  player.setPlaybackMode(mode);
  const ended = () => player.audio.dispatchEvent(new Event("ended"));
  ended();
  expect(player.currentIndex).toBe(mode === "one" || mode === "all" ? 0 : 1);
  if (mode === "sequence" || mode === "shuffle") { ended(); expect(player.currentIndex).toBe(1); }
});

it("switches cleanly between disc and MV video without dual audio and falls back gracefully on error or non-bvid track", () => {
  const player = usePlayerStore();
  const toast = useToastStore();
  const video = document.createElement("video");
  const audioPause = vi.spyOn(player.audio, "pause");

  player.playTrack(track);
  player.attachVideoElement(video);
  player.setStageMode("video");

  expect(player.stageMode).toBe("video");
  expect(audioPause).toHaveBeenCalled();
  expect(player.audio.muted).toBe(true);
  expect(video.src).toBe(`${media.baseUrl}/media/bili-video/${track.bvid}?token=${encodeURIComponent(media.token)}`);

  // 视频加载报错时优雅回退唱片模式并弹出 Toast
  video.dispatchEvent(new Event("error"));
  expect(player.stageMode).toBe("disc");
  expect(toast.toasts.some((item) => item.message.includes("切回音频模式"))).toBe(true);

  // 切回 MV 后再切到无 bvid 曲目时强制回退唱片模式
  player.setStageMode("video");
  expect(player.stageMode).toBe("video");
  player.playTrack({ ...track, id: "pure-local", bvid: "" });
  expect(player.stageMode).toBe("disc");
  player.setStageMode("video");
  expect(player.stageMode).toBe("disc");

  player.attachVideoElement(null);
});

it("forwards optional cid for multi-P audio, MV video and danmaku", async () => {
  const partTrack = cloudTrack({ bvid: "BV1Part001", cid: 777, title: "P2 尾声", author: "UP", duration: 180 });
  expect(partTrack.id).toBe("bili_BV1Part001_777");
  expect(trackStreamUrl(partTrack)).toBe(`${media.baseUrl}/media/bili/BV1Part001?token=${encodeURIComponent(media.token)}&cid=777`);
  expect(biliVideoUrl("BV1Part001", 777)).toBe(`${media.baseUrl}/media/bili-video/BV1Part001?token=${encodeURIComponent(media.token)}&cid=777`);

  const player = usePlayerStore();
  const danmaku = useDanmakuStore();
  const video = document.createElement("video");
  player.playTrack(partTrack);
  player.attachVideoElement(video);
  player.setStageMode("video");
  expect(video.src).toContain("&cid=777");
  await danmaku.fetchDanmaku("BV1Part001", 777);
  expect(danmaku.items[0]?.text).toBe("分P弹幕");
  player.attachVideoElement(null);
});

it("persists queue and currentIndex across restarts without auto-playing and preserves queue on disposeAudio", async () => {
  const player = usePlayerStore();
  const second = { ...track, id: "second-persist", title: "第二首" };
  player.addTracks([track, second], false);
  player.playIndex(1);
  await nextTick();

  // 关闭窗口仅调用 disposeAudio，不清空持久化队列
  player.disposeAudio();
  await nextTick();
  expect(localStorage.getItem("shiyin.queue")).toContain("second-persist");

  // 模拟重启恢复
  disposePinia(pinia);
  pinia = createPinia();
  setActivePinia(pinia);
  const restored = usePlayerStore();
  expect(restored.playlist).toHaveLength(2);
  expect(restored.currentIndex).toBe(1);
  expect(restored.currentTrack?.id).toBe("second-persist");
  expect(restored.isPlaying).toBe(false);
});
