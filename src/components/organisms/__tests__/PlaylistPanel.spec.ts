import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import PlaylistPanel from "../PlaylistPanel.vue";
import { useSystemStore } from "@/stores/system";
import { scanLibrary } from "@/services/api";
import type { Track } from "@/types";

vi.mock("@/services/api", () => ({
  scanLibrary: vi.fn(),
  searchLocal: vi.fn(),
}));

const oldTrack: Track = {
  id: "old-track",
  title: "旧目录歌曲",
  author: "旧歌手",
  duration: 180,
  cover: "",
  url: "file:///old.mp3",
  bvid: "",
  size: 1024,
  ext: ".mp3",
  subdir: "",
  source: "local",
  addedAt: "2026-06-29T00:00:00Z",
};

const newTrack: Track = {
  id: "new-track",
  title: "新目录歌曲",
  author: "新歌手",
  duration: 200,
  cover: "",
  url: "file:///new.mp3",
  bvid: "",
  size: 2048,
  ext: ".mp3",
  subdir: "",
  source: "local",
  addedAt: "2026-06-29T00:00:00Z",
};

async function flushPromises() {
  await Promise.resolve();
  await nextTick();
}

describe("PlaylistPanel", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(scanLibrary).mockReset();
  });

  it("reloads the library when settings request a library refresh", async () => {
    vi.mocked(scanLibrary)
      .mockResolvedValueOnce({ total: 1, tracks: [oldTrack] })
      .mockResolvedValueOnce({ total: 1, tracks: [newTrack] });

    const wrapper = mount(PlaylistPanel, {
      global: {
        plugins: [createPinia()],
      },
    });

    await flushPromises();
    expect(wrapper.text()).toContain("旧目录歌曲");

    const systemStore = useSystemStore();
    systemStore.requestLibraryRefresh();
    await flushPromises();

    expect(scanLibrary).toHaveBeenCalledTimes(2);
    expect(wrapper.text()).toContain("新目录歌曲");
    expect(wrapper.text()).not.toContain("旧目录歌曲");
  });
});
