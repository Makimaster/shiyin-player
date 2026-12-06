import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import PlaylistPanel from "../PlaylistPanel.vue";
import { mockBridge, media, track } from "@/__tests__/bridgeFixtures";
import { resetBridgeAdapter } from "@/services/bridge";
import { resetBiliInfoCache } from "@/services/biliInfoCache";
import { resetMediaUrls } from "@/services/mediaUrl";
import { useLibraryStore } from "@/stores/library";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import { useToastStore } from "@/stores/toast";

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

it("lists real metadata, uses separate controls, and refreshes on a library event", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  let rows = [track];
  const bridge = mockBridge(() => ({ tracks: rows, total: rows.length }));
  const library = useLibraryStore(); const stop = await library.subscribe(); await library.refresh();
  const wrapper = mount(PlaylistPanel, { global: { plugins: [pinia] } });
  expect(wrapper.text()).toContain("2:05"); expect(wrapper.text()).toContain(track.album);
  expect(wrapper.find("button button").exists()).toBe(false);
  rows = [{ ...track, title: "新曲" }]; bridge.emit("library://updated", { total: 1 }); await flushPromises();
  expect(wrapper.text()).toContain("新曲"); stop(); wrapper.unmount();
});

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => ["test-song.mp3"]),
  ask: vi.fn().mockResolvedValueOnce(false).mockResolvedValueOnce(true),
}));

it("imports files, removes list entries and confirms before trashing a file", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const library = useLibraryStore();
  const bridge = mockBridge((name) => {
    if (name === "import_tracks") return { added: 1, skipped: 0, total: 1, tracks: [track] };
    if (name === "list_tracks") return { total: 1, tracks: [track] };
    return true;
  });
  await library.refresh();
  const wrapper = mount(PlaylistPanel, { global: { plugins: [pinia] } });
  await wrapper.get('[data-import-tracks]').trigger("click"); await flushPromises();
  expect(bridge.invoke).toHaveBeenCalledWith("import_tracks", { paths: ["test-song.mp3"] });
  await wrapper.get('[data-track-menu]').trigger("click");
  await wrapper.get('[data-remove-track]').trigger("click"); await flushPromises();
  expect(bridge.invoke).toHaveBeenCalledWith("remove_track_from_library", { trackId: track.id });
  for (const confirmed of [false, true]) {
    await wrapper.get('[data-track-menu]').trigger("click");
    await wrapper.get('[data-trash-track]').trigger("click"); await flushPromises();
    expect(bridge.invoke.mock.calls.some(([name]) => name === "delete_track_to_trash")).toBe(confirmed);
  }
  wrapper.unmount();
});

it("shows toast feedback when adding a track to queue or duplicating it", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const library = useLibraryStore();
  const toast = useToastStore();
  mockBridge(() => ({ total: 1, tracks: [track] }));
  await library.refresh();
  const wrapper = mount(PlaylistPanel, { global: { plugins: [pinia] } });
  const addBtn = wrapper.get('button[aria-label="加入播放队列"]');
  await addBtn.trigger("click");
  expect(toast.toasts.at(-1)?.message).toBe("已加入播放队列（队列共 1 首）");
  await addBtn.trigger("click");
  expect(toast.toasts.at(-1)?.message).toBe("该曲目已在播放队列中");
  wrapper.unmount();
});

it("follows cloud/local mode for queue vs library views and supports queue search, play, remove, clear and series discovery", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});

  mockBridge((name) => {
    if (name === "get_media_server_info") return media;
    if (name === "bili_info") {
      return {
        bvid: track.bvid,
        cid: 101,
        title: "夜色组曲",
        author: "歌手",
        duration: 240,
        cover: "https://i.hdslb.com/c.jpg",
        pages: [
          { cid: 101, page: 1, part: "序章", duration: 120 },
          { cid: 102, page: 2, part: "尾声", duration: 120 },
        ],
        collection: null,
      };
    }
    return { total: 0, tracks: [] };
  });

  const system = useSystemStore();
  const player = usePlayerStore();
  const second = { ...track, id: "second-id", title: "晴天", author: "周杰伦", bvid: "" };
  player.addTracks([track, second], false);

  const wrapper = mount(PlaylistPanel, { global: { plugins: [pinia] } });
  // 默认 local 模式展示本地曲库
  expect(wrapper.get('[data-panel-view="library"]').attributes("aria-pressed")).toBe("true");

  // 切到云端模式自动切至播放队列
  system.setMode("cloud");
  await flushPromises();
  expect(wrapper.get('[data-panel-view="queue"]').attributes("aria-pressed")).toBe("true");
  expect(wrapper.text()).toContain(track.title);
  expect(wrapper.text()).toContain("晴天");

  // 队列搜索过滤
  await wrapper.get('input[aria-label="搜索播放队列"]').setValue("晴天");
  expect(wrapper.findAll('[data-panel-queue-index]')).toHaveLength(1);
  await wrapper.get('[data-panel-queue-index="1"]').trigger("click");
  expect(player.currentTrack?.id).toBe("second-id");

  // 切回带 bvid 曲目触发当前视频多 P 发现条
  await wrapper.get('input[aria-label="搜索播放队列"]').setValue("");
  await wrapper.get('[data-panel-queue-index="0"]').trigger("click");
  await flushPromises();
  expect(wrapper.text()).toContain("分 P 列表 · 2 集");
  await wrapper.get('[data-enqueue-active-series]').trigger("click");
  expect(player.playlist.some((t) => t.cid === 102)).toBe(true);

  // 单个移出与清空队列
  const beforeLen = player.playlist.length;
  await wrapper.findAll('[data-remove-panel-queue]')[0].trigger("click");
  expect(player.playlist).toHaveLength(beforeLen - 1);
  await wrapper.get('[data-clear-panel-queue]').trigger("click");
  expect(player.playlist).toHaveLength(0);
  expect(wrapper.text()).toContain("播放队列为空");

  // 切回本地模式自动回本地曲库视图
  system.setMode("local");
  await flushPromises();
  expect(wrapper.get('[data-panel-view="library"]').attributes("aria-pressed")).toBe("true");

  wrapper.unmount();
});
