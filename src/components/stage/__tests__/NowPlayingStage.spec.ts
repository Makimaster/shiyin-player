import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";
import NowPlayingStage from "../NowPlayingStage.vue";
import { usePlayerStore } from "@/stores/player";
import { useDanmakuStore } from "@/stores/danmaku";

describe("NowPlayingStage", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it("shows the current track cover and danmaku loading state", async () => {
    const wrapper = mount(NowPlayingStage);
    const playerStore = usePlayerStore();
    const danmakuStore = useDanmakuStore();
    playerStore.currentTrack = {
      id: "bili_BV_TEST",
      title: "在线歌曲",
      author: "歌手",
      duration: 180,
      cover: "https://example.com/cover.jpg",
      ext: ".mp4",
      url: "/api/bili/audio?bvid=BV_TEST",
      bvid: "BV_TEST",
      subdir: "",
      size: 0,
      source: "bili",
      addedAt: "2026-06-22T00:00:00.000Z",
    };
    danmakuStore.loading = true;
    await nextTick();

    expect(wrapper.get(".now-playing-stage").text()).toContain("在线歌曲");
    expect(wrapper.get(".now-playing-stage").text()).toContain("弹幕加载中");
    expect(wrapper.get("img").attributes("src")).toBe("https://example.com/cover.jpg");
  });

  it("stays hidden before a track is selected", () => {
    const wrapper = mount(NowPlayingStage);

    expect(wrapper.find(".now-playing-stage").exists()).toBe(false);
  });
});
