import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import SettingsModal from "../SettingsModal.vue";
import { useSystemStore } from "@/stores/system";
import { loadApiConfig, saveApiConfig } from "@/services/api";

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

vi.mock("@/services/api", () => ({
  loadApiConfig: vi.fn(),
  saveApiConfig: vi.fn(),
}));

async function flushPromises() {
  await Promise.resolve();
  await nextTick();
}

describe("SettingsModal", () => {
  beforeEach(() => {
    localStorage.clear();
    setActivePinia(createPinia());
    vi.mocked(loadApiConfig).mockReset();
    vi.mocked(saveApiConfig).mockReset();
    vi.mocked(loadApiConfig).mockResolvedValue({
      ai_provider: "anthropic",
      ai_model: "",
      music_dir: "D:/old",
      download_dir: "D:/downloads",
      ffmpeg_bin: "ffmpeg",
      download_concurrency: 3,
    });
    vi.mocked(saveApiConfig).mockResolvedValue({});
  });

  it("requests a library refresh after settings are saved successfully", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const systemStore = useSystemStore();
    systemStore.settingsOpen = true;

    const wrapper = mount(SettingsModal, {
      global: {
        plugins: [pinia],
        stubs: {
          Teleport: true,
        },
      },
    });

    await flushPromises();
    await wrapper.get('input[placeholder="留空使用默认: ~/Music/shiyin"]').setValue("E:/new");
    const saveButton = wrapper.findAll("button").find((button) => button.text() === "保存全部");
    expect(saveButton).toBeDefined();
    await saveButton!.trigger("click");
    await flushPromises();

    expect(saveApiConfig).toHaveBeenCalledWith(
      expect.objectContaining({
        music_dir: "E:/new",
      }),
    );
    expect(systemStore.libraryRefreshToken).toBe(1);
  });
});
