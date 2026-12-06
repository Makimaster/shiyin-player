import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount } from "@vue/test-utils";
import PlayerBar from "../PlayerBar.vue";
import { usePlayerStore } from "@/stores/player";
import { track } from "@/__tests__/bridgeFixtures";

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

it("renders elapsed time and total duration once in the dock", () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const player = usePlayerStore(); player.currentTime = 65; player.duration = 189;
  const wrapper = mount(PlayerBar, { global: { plugins: [pinia] } });
  expect(wrapper.text().match(/1:05/g)).toHaveLength(1);
  expect(wrapper.text().match(/3:09/g)).toHaveLength(1);
  wrapper.unmount();
});

it("opens the queue popover and supports play, remove and clear actions", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});

  const player = usePlayerStore();
  const second = { ...track, id: "second-id", title: "第二首" };
  expect(player.addTracks([track, second], false)).toBe(2);
  expect(player.addTracks([track], false)).toBe(0);

  const wrapper = mount(PlayerBar, { global: { plugins: [pinia] } });
  const queueBtn = wrapper.get('[data-testid="queue-button"]');
  expect(queueBtn.text()).toContain("2");

  await queueBtn.trigger("click");
  expect(wrapper.find("#playback-queue").exists()).toBe(true);
  expect(wrapper.text()).toContain(track.title);
  expect(wrapper.text()).toContain("第二首");

  await wrapper.get('[data-queue-index="1"]').trigger("click");
  expect(player.currentIndex).toBe(1);
  expect(player.currentTrack?.id).toBe("second-id");

  await wrapper.findAll("[data-remove-queue]")[0].trigger("click");
  expect(player.playlist).toHaveLength(1);

  await wrapper.get('[data-testid="clear-queue"]').trigger("click");
  expect(player.playlist).toHaveLength(0);
  expect(wrapper.text()).toContain("播放队列为空");
  wrapper.unmount();
});
