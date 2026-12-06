import { afterEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import DanmakuLayer from "../DanmakuLayer.vue";
import { mockBridge, settings, track } from "@/__tests__/bridgeFixtures";
import { resetBridgeAdapter } from "@/services/bridge";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";

afterEach(() => {
  vi.restoreAllMocks();
  resetBridgeAdapter();
});

it("emits stable bullets without mutating flying animation, freezes on pause, and resets on seek or low power", async () => {
  const pinia = createPinia();
  setActivePinia(pinia);
  mockBridge((name) =>
    name === "bili_danmaku"
      ? {
          cid: 1,
          total: 2,
          items: [
            { time: 1.0, type: 1, text: "第一条弹幕", color: "#ffffff", size: "normal" },
            { time: 12.0, type: 1, text: "跳转后的弹幕", color: "#4ad4b4", size: "large" },
          ],
        }
      : settings,
  );

  const system = useSystemStore();
  system.settings = { ...settings, danmakuEnabled: true, lowPowerMode: false };
  const player = usePlayerStore();
  player.currentTrack = track;
  player.playing = true;
  player.currentTime = 0.5;

  const wrapper = mount(DanmakuLayer, { global: { plugins: [pinia] } });
  await flushPromises();

  // 推进到 1.1s 发射第一条弹幕
  player.currentTime = 1.1;
  await flushPromises();
  const bullets = wrapper.findAll(".bullet");
  expect(bullets).toHaveLength(1);
  expect(bullets[0].text()).toBe("第一条弹幕");
  const initialStyle = bullets[0].attributes("style");

  // 后续 timeupdate 不改写已发射弹幕的动画参数
  player.currentTime = 1.6;
  await flushPromises();
  expect(wrapper.findAll(".bullet")[0].attributes("style")).toBe(initialStyle);

  // 暂停时原地冻结（.paused）
  player.playing = false;
  await flushPromises();
  expect(wrapper.get(".danmaku-layer").classes()).toContain("paused");

  // 恢复播放并 seek 跳变（> 1.5s）后重置旧弹幕并发射新时间窗口弹幕
  player.playing = true;
  player.currentTime = 12.1;
  await flushPromises();
  expect(wrapper.text()).not.toContain("第一条弹幕");
  expect(wrapper.text()).toContain("跳转后的弹幕");

  // 开启低功耗模式后清空弹幕
  system.settings.lowPowerMode = true;
  await flushPromises();
  expect(wrapper.find(".danmaku-layer").exists()).toBe(false);

  wrapper.unmount();
});
