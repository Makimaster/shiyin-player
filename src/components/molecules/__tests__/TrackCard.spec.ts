import { mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";
import TrackCard from "../TrackCard.vue";

const playTrack = vi.fn();
const addTracks = vi.fn();

vi.mock("@/stores/player", () => ({
  usePlayerStore: () => ({
    playTrack,
    addTracks,
  }),
}));

vi.mock("@/stores/download", () => ({
  useDownloadStore: () => ({
    jobs: new Map(),
    enqueue: vi.fn(),
  }),
}));

vi.mock("@/services/api", () => ({
  apiUrl: (path: string) => `http://127.0.0.1:57400/api${path}`,
}));

describe("TrackCard", () => {
  beforeEach(() => {
    playTrack.mockClear();
    addTracks.mockClear();
  });

  it("plays Bilibili candidates immediately in cloud mode", async () => {
    const wrapper = mount(TrackCard, {
      props: {
        mode: "cloud",
        track: {
          bvid: "BV_TEST",
          title: "在线歌曲",
          author: "歌手",
          duration: 180,
          cover: "https://example.com/cover.jpg",
        },
      },
    });

    await wrapper.get("button").trigger("click");

    expect(playTrack).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "bili_BV_TEST",
        bvid: "BV_TEST",
        source: "bili",
        title: "在线歌曲",
      }),
    );
  });

  it("queues Bilibili candidates without starting playback", async () => {
    const wrapper = mount(TrackCard, {
      props: {
        mode: "cloud",
        track: {
          bvid: "BV_QUEUE",
          title: "稍后播放",
          author: "歌手",
          duration: 240,
          cover: "https://example.com/queue.jpg",
        },
      },
    });

    await wrapper.get('[data-testid="queue-online"]').trigger("click");

    expect(addTracks).toHaveBeenCalledWith(
      [
        expect.objectContaining({
          id: "bili_BV_QUEUE",
          bvid: "BV_QUEUE",
          source: "bili",
          title: "稍后播放",
        }),
      ],
      false,
    );
    expect(playTrack).not.toHaveBeenCalled();
  });
});
