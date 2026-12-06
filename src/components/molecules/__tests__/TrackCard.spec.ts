import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import TrackCard from "../TrackCard.vue";
import ChatMessage from "../ChatMessage.vue";
import { mockBridge, job, media, track } from "@/__tests__/bridgeFixtures";
import { resetBridgeAdapter } from "@/services/bridge";
import { resetBiliInfoCache } from "@/services/biliInfoCache";
import { initMediaUrls, resetMediaUrls } from "@/services/mediaUrl";
import { useDownloadStore } from "@/stores/download";
import { usePlayerStore } from "@/stores/player";

beforeEach(() => {
  localStorage.clear();
  resetBiliInfoCache();
});

afterEach(() => {
  resetBridgeAdapter();
  resetMediaUrls();
  resetBiliInfoCache();
  localStorage.clear();
  vi.restoreAllMocks();
});

it("makes failed retry reachable and lets a downloading card cancel", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const bridge = mockBridge((name) => name === "retry_download" ? { ...job, status: "downloading", progress: 42 } : true);
  useDownloadStore().jobs.set(job.id, { ...job, status: "failed" });
  const wrapper = mount(TrackCard, { props: { track, mode: "cloud" }, global: { plugins: [pinia] } });
  await wrapper.findAll("button").find((button) => button.text() === "重试")!.trigger("click"); await flushPromises();
  expect(bridge.invoke).toHaveBeenCalledWith("retry_download", { jobId: job.id });
  expect(wrapper.text()).toContain("42%"); await wrapper.findAll("button").find((button) => button.text() === "取消")!.trigger("click");
  expect(bridge.invoke).toHaveBeenCalledWith("cancel_download", { jobId: job.id }); wrapper.unmount();
});

it("directly plays a local recommendation", async () => {
  const pinia = createPinia(); setActivePinia(pinia); mockBridge(() => media); await initMediaUrls();
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(); vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  const wrapper = mount(TrackCard, { props: { track: { title: track.title, author: track.author, track }, mode: "local" }, global: { plugins: [pinia] } });
  await wrapper.get("button").trigger("click"); expect(usePlayerStore().currentTrack?.id).toBe(track.id); wrapper.unmount();
});

it("toggles queued state, expands Bili multi-P & collection series, and supports ChatMessage batch enqueue", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const bridge = mockBridge((name) => {
    if (name === "bili_info") {
      return {
        bvid: "BV1MultiP001",
        cid: 201,
        title: "现场合集",
        author: "林俊杰",
        duration: 300,
        cover: "https://i.hdslb.com/cover.jpg",
        pages: [
          { cid: 201, page: 1, part: "修炼爱情", duration: 150 },
          { cid: 202, page: 2, part: "不为谁而作的歌", duration: 150 },
        ],
        collection: {
          id: 99,
          title: "Live 精选",
          episodes: [
            { bvid: "BV1MultiP001", cid: 201, title: "第一首", author: "林俊杰", duration: 150, cover: "https://i.hdslb.com/1.jpg" },
            { bvid: "BV1ColEp002", cid: 302, title: "第二首", author: "林俊杰", duration: 180, cover: "https://i.hdslb.com/2.jpg" },
          ],
        },
      };
    }
    return media;
  });

  const player = usePlayerStore();
  const msgWrapper = mount(ChatMessage, {
    props: {
      message: {
        id: "m1",
        role: "agent",
        content: "为你找到以下作品",
        timestamp: Date.now(),
        mode: "cloud",
        trackCandidates: [
          { title: "现场合集", author: "林俊杰", bvid: "BV1MultiP001", duration: 300 },
          { title: "江南", author: "林俊杰", bvid: "BV1Single002", duration: 260 },
        ],
      },
    },
    global: { plugins: [pinia] },
  });

  // 批量加入队列
  const allBtn = msgWrapper.get("[data-enqueue-all]");
  expect(allBtn.text()).toContain("全部加入队列");
  await allBtn.trigger("click");
  expect(player.playlist).toHaveLength(2);
  expect(allBtn.text()).toContain("已全部加入");
  expect(msgWrapper.findAll("[data-enqueue-track]")[0].text()).toContain("已加入");

  // 展开 B 站分 P / 合集并批量加入分 P
  await msgWrapper.findAll("[data-bili-series]")[0].trigger("click");
  await flushPromises();
  expect(bridge.invoke).toHaveBeenCalledWith("bili_info", { bvid: "BV1MultiP001" });
  expect(msgWrapper.text()).toContain("分 P 列表 · 2 集");
  expect(msgWrapper.text()).toContain("合集《Live 精选》· 2 首");

  await msgWrapper.findAll("[data-series-enqueue-all]")[0].trigger("click");
  expect(player.playlist.some((item) => item.id === "bili_BV1MultiP001_202" && item.cid === 202)).toBe(true);
  msgWrapper.unmount();
});
