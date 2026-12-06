import { expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount } from "@vue/test-utils";
import SeekBar from "../SeekBar.vue";
import { usePlayerStore } from "@/stores/player";

it("seeks at the slider's chosen position", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const player = usePlayerStore(); player.currentTime = 65; player.duration = 189;
  const seek = vi.spyOn(player, "seek");
  const wrapper = mount(SeekBar, { global: { plugins: [pinia] } });
  const slider = wrapper.get('input[type="range"]');
  await slider.setValue("94.5");
  expect(seek).toHaveBeenCalledWith(94.5);
  expect(slider.attributes("aria-valuetext")).toBe("1:05 / 3:09");
  expect(parseFloat((slider.element as HTMLElement).style.getPropertyValue("--played"))).toBeCloseTo(65 / 189 * 100);
  await slider.trigger("keydown", { key: "ArrowRight" });
  expect(seek).toHaveBeenLastCalledWith(70);
  await slider.trigger("keydown", { key: "ArrowLeft" });
  expect(seek).toHaveBeenLastCalledWith(60);
  wrapper.unmount();
});
