import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { enableAutoUnmount, mount } from "@vue/test-utils";
import { createPinia, disposePinia } from "pinia";
import { usePlayerStore } from "@/stores/player";

let pinia: ReturnType<typeof createPinia>;
let store: ReturnType<typeof usePlayerStore>;

enableAutoUnmount(afterEach);

// 屏蔽 HTMLAudioElement 真实行为
beforeEach(() => {
  vi.spyOn(window.HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(window.HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  pinia = createPinia();
  mount({
    setup() {
      store = usePlayerStore();
      return () => null;
    },
  }, { global: { plugins: [pinia] } });
});

afterEach(() => {
  disposePinia(pinia);
  vi.restoreAllMocks();
});

function seed(store: ReturnType<typeof usePlayerStore>, n: number) {
  const tracks = Array.from({ length: n }, (_, i) => ({
    id: `t${i}`, title: `曲${i}`, author: "", url: `/x/${i}`, source: "local",
  })) as any[];
  store.addTracks(tracks, false);
  store.playIndex(0);
}

describe("repeatMode", () => {
  it("默认 off：末曲 next 后停在末曲（不回绕）", () => {
    const s = store;
    seed(s, 3);
    s.repeatMode = "off";
    s.playIndex(2);
    s.next();
    expect(s.currentIndex).toBe(2);
  });

  it("all：末曲 next 回绕到首曲", () => {
    const s = store;
    seed(s, 3);
    s.repeatMode = "all";
    s.playIndex(2);
    s.next();
    expect(s.currentIndex).toBe(0);
  });

  it("one：next 重播当前曲", () => {
    const s = store;
    seed(s, 3);
    s.repeatMode = "one";
    s.playIndex(1);
    s.next();
    expect(s.currentIndex).toBe(1);
  });
});

describe("shuffle", () => {
  it("开启后 next 走打乱序列且遍历所有曲目不重复", () => {
    const s = store;
    seed(s, 5);
    s.toggleShuffle();
    expect(s.shuffle).toBe(true);
    const visited = new Set<number>([s.currentIndex]);
    for (let i = 0; i < 4; i++) { s.next(); visited.add(s.currentIndex); }
    expect(visited.size).toBe(5);
  });

  it("关闭 shuffle 恢复顺序播放", () => {
    const s = store;
    seed(s, 3);
    s.toggleShuffle();
    s.toggleShuffle();
    expect(s.shuffle).toBe(false);
    s.playIndex(0);
    s.next();
    expect(s.currentIndex).toBe(1);
  });

  it("开启后即使当前在列表末尾也允许继续下一首", () => {
    const s = store;
    seed(s, 4);
    s.playIndex(3);
    s.toggleShuffle();

    expect(s.hasNext).toBe(true);
    s.next();
    expect(s.currentIndex).not.toBe(3);
  });
});

describe("cycleRepeat", () => {
  it("off → all → one → off 循环", () => {
    const s = store;
    expect(s.repeatMode).toBe("off");
    s.cycleRepeat(); expect(s.repeatMode).toBe("all");
    s.cycleRepeat(); expect(s.repeatMode).toBe("one");
    s.cycleRepeat(); expect(s.repeatMode).toBe("off");
  });
});

describe("setPlaybackMode", () => {
  it("随机播放会关闭循环模式", () => {
    const s = store;
    seed(s, 3);
    s.repeatMode = "all";
    s.setPlaybackMode("shuffle");

    expect(s.playbackMode).toBe("shuffle");
    expect(s.shuffle).toBe(true);
    expect(s.repeatMode).toBe("off");
  });

  it("单曲循环会关闭随机播放", () => {
    const s = store;
    seed(s, 3);
    s.toggleShuffle();
    s.setPlaybackMode("one");

    expect(s.playbackMode).toBe("one");
    expect(s.shuffle).toBe(false);
    expect(s.repeatMode).toBe("one");
  });
});
