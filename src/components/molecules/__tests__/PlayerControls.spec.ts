import { mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import PlayerControls from "../PlayerControls.vue";
import { usePlayerStore } from "@/stores/player";

beforeEach(() => {
  setActivePinia(createPinia());
  vi.spyOn(window.HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(window.HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
});

describe("PlayerControls", () => {
  it("将播放模式合并为一个带说明的菜单", async () => {
    const wrapper = mount(PlayerControls, {
      global: {
        plugins: [createPinia()],
      },
    });

    await wrapper.get('[data-testid="playback-mode-button"]').trigger("click");

    expect(wrapper.text()).toContain("随机播放");
    expect(wrapper.text()).toContain("打乱队列播放，每轮尽量不重复");
    expect(wrapper.text()).toContain("顺序播放");
    expect(wrapper.text()).toContain("播完队列末尾后停止");
    expect(wrapper.text()).toContain("单曲循环");
    expect(wrapper.text()).toContain("持续重播当前曲目");
    expect(wrapper.text()).toContain("列表循环");
    expect(wrapper.text()).toContain("播完末尾后回到第一首");
  });

  it("选择菜单项会切换播放模式并关闭菜单", async () => {
    const wrapper = mount(PlayerControls, {
      global: {
        plugins: [createPinia()],
      },
    });
    const store = usePlayerStore();

    await wrapper.get('[data-testid="playback-mode-button"]').trigger("click");
    await wrapper.get('[data-testid="mode-shuffle"]').trigger("click");

    expect(store.playbackMode).toBe("shuffle");
    expect(wrapper.find('[data-testid="mode-shuffle"]').exists()).toBe(false);
  });
});
