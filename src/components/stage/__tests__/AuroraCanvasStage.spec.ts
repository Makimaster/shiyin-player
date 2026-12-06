import { afterEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import AuroraCanvasStage from "../AuroraCanvasStage.vue";
import { useAudioVisualizer } from "../useAudioVisualizer";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import { settings } from "@/__tests__/bridgeFixtures";
afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); });
it("degrades to zero energy without Web Audio", async () => {
  vi.stubGlobal("AudioContext", undefined);
  const visualizer = useAudioVisualizer(new Audio()); await visualizer.resume();
  expect(visualizer.sampleLevels().low).toBe(0);
  expect(Array.from(visualizer.sampleLevels().spectrum)).toEqual(Array(40).fill(0));
});
it("connects each audio element once and reports normalized frequency levels", async () => {
  const source = vi.fn(() => ({ connect: vi.fn() }));
  const close = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("AudioContext", class {
    state = "running";
    destination = {};
    createMediaElementSource = source;
    close = close;
    createAnalyser() {
      return { frequencyBinCount: 1024, connect: vi.fn(), getByteFrequencyData: (data: Uint8Array) => data.fill(255) };
    }
  });
  const element = new Audio();
  const visualizer = useAudioVisualizer(element);
  await visualizer.resume();
  await useAudioVisualizer(element).resume();
  expect(source).toHaveBeenCalledExactlyOnceWith(element);
  expect(visualizer.sampleLevels()).toMatchObject({ low: 1, mid: 1, high: 1 });
  visualizer.dispose();
  expect(close).toHaveBeenCalledOnce();
});
it("starts only while playing and stops for pause, visibility and low power", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const player = usePlayerStore(), system = useSystemStore(); system.settings = { ...settings };
  const frame = vi.fn(() => 13), cancel = vi.fn();
  vi.stubGlobal("requestAnimationFrame", frame); vi.stubGlobal("cancelAnimationFrame", cancel);
  vi.stubGlobal("CanvasRenderingContext2D", class {});
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ clearRect: vi.fn(), setTransform: vi.fn() } as unknown as CanvasRenderingContext2D);
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  const wrapper = mount(AuroraCanvasStage, { global: { plugins: [pinia] } });
  expect(frame).not.toHaveBeenCalled();
  player.playing = true; await flushPromises(); expect(frame).toHaveBeenCalledTimes(1);
  player.playing = false; expect(cancel).toHaveBeenCalledTimes(1);
  player.playing = true; hidden.mockReturnValue(true); document.dispatchEvent(new Event("visibilitychange"));
  expect(cancel).toHaveBeenCalledTimes(2);
  hidden.mockReturnValue(false); document.dispatchEvent(new Event("visibilitychange"));
  system.settings.lowPowerMode = true; expect(cancel).toHaveBeenCalledTimes(3);
  document.dispatchEvent(new Event("visibilitychange")); expect(frame).toHaveBeenCalledTimes(3);
  wrapper.unmount();
});
