import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import NowPlayingStage from "../NowPlayingStage.vue";
import { mockBridge, media, track } from "@/__tests__/bridgeFixtures";
import { resetBridgeAdapter } from "@/services/bridge";
import { initMediaUrls, resetMediaUrls } from "@/services/mediaUrl";
import { usePlayerStore } from "@/stores/player";

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
  resetBridgeAdapter();
  resetMediaUrls();
  localStorage.clear();
});

it("shows the authenticated cover and async danmaku readiness", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  mockBridge((name) => name === "get_media_server_info" ? media : { items: [{ time: 0, text: "你好" }] });
  await initMediaUrls(); usePlayerStore().currentTrack = track;
  const wrapper = mount(NowPlayingStage, { global: { plugins: [pinia] } });
  expect(wrapper.get("img").attributes("src")).toContain(`/media/cover/${track.coverKey}?token=`);
  await flushPromises(); expect(wrapper.text()).toContain("弹幕已就绪"); wrapper.unmount();
});

it("renders the disc/MV switcher for bvid tracks and hides it for non-bvid tracks", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});
  mockBridge((name) => name === "get_media_server_info" ? media : { items: [] });
  await initMediaUrls();

  const player = usePlayerStore();
  player.playTrack(track);
  const wrapper = mount(NowPlayingStage, { global: { plugins: [pinia] } });

  expect(wrapper.find('[data-stage-mode="disc"]').exists()).toBe(true);
  expect(wrapper.find('[data-stage-mode="video"]').exists()).toBe(true);
  expect(wrapper.find("video").exists()).toBe(false);

  await wrapper.get('[data-stage-mode="video"]').trigger("click");
  expect(player.stageMode).toBe("video");
  expect(wrapper.find("video").exists()).toBe(true);
  expect(wrapper.get("video").attributes("src")).toContain(`/media/bili-video/${track.bvid}?token=`);

  player.playTrack({ ...track, id: "no-bvid", bvid: "" });
  await flushPromises();
  expect(player.stageMode).toBe("disc");
  expect(wrapper.find('[data-stage-mode="video"]').exists()).toBe(false);
  expect(wrapper.find("video").exists()).toBe(false);
  wrapper.unmount();
});
