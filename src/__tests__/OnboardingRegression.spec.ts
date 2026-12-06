import { describe, expect, it, beforeEach, vi } from "vitest";
import { mount, type VueWrapper } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";

vi.mock("@/composables/useKeyboard", () => ({
  useKeyboard: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

vi.mock("@/services/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/services/api")>();
  return {
    ...actual,
    checkHealth: vi.fn(),
    loadApiConfig: vi.fn(),
    saveApiConfig: vi.fn(),
  };
});

const appStubs = {
  TopBar: true,
  PlayerBar: true,
  StatusBar: true,
  DanmakuLayer: true,
  ClockPanel: true,
  PlaylistPanel: true,
  AgentChatPanel: true,
  ToastContainer: true,
  NowPlayingStage: true,
};

const config = {
  ai_provider: "anthropic",
  ai_model: "",
  music_dir: "D:/music",
  download_dir: "D:/downloads",
  ffmpeg_bin: "ffmpeg",
  download_concurrency: 3,
};

function health(aiConfigured: boolean, musicDir: string, ffmpegAvailable: boolean) {
  return { aiConfigured, musicDir, ffmpegAvailable };
}

async function flushPromises() {
  await Promise.resolve();
  await nextTick();
  await Promise.resolve();
  await nextTick();
}

async function mountSettings() {
  vi.resetModules();
  const pinia = createPinia();
  setActivePinia(pinia);
  const SettingsModal = (await import("../components/overlays/SettingsModal.vue")).default;
  const api = await import("@/services/api");
  const system = await import("@/stores/system");
  const store = system.useSystemStore();
  store.settingsOpen = true;
  const wrapper = mount(SettingsModal, {
    global: { plugins: [pinia], stubs: { Teleport: true } },
  });
  return { wrapper, api, store, pinia };
}

beforeEach(async () => {
  localStorage.clear();
  const api = await import("@/services/api");
  vi.mocked(api.checkHealth).mockReset();
  vi.mocked(api.loadApiConfig).mockReset().mockResolvedValue(config);
  vi.mocked(api.saveApiConfig).mockReset().mockResolvedValue(config);
});

describe("M0 应用启动", () => {
  it("直接渲染主界面，不等待业务健康检查", async () => {
    const App = (await import("../App.vue")).default;
    const api = await import("@/services/api");
    const wrapper = mount(App, {
      global: { plugins: [createPinia()], stubs: { ...appStubs, SettingsModal: true } },
    });

    expect(wrapper.find(".app-root").exists()).toBe(true);
    expect(wrapper.find(".z-0[aria-hidden='true']").exists()).toBe(true);
    expect(api.checkHealth).not.toHaveBeenCalled();
    wrapper.unmount();
  });
});

describe("设置首启契约", () => {
  it("about 文案在 onboarding handled 后仍常驻设置面板", async () => {
    localStorage.setItem("shiyin.onboarding", "done");
    const { wrapper } = await mountSettings();
    await flushPromises();

    expect(wrapper.text()).toContain("关于：配置将保存在本地");
    expect(wrapper.text()).not.toContain("跳过并开始播放");
  });

  it("重试健康检查后更新音乐目录、AI 与 ffmpeg 状态", async () => {
    const { wrapper, api } = await mountSettings();
    vi.mocked(api.checkHealth).mockResolvedValue(health(true, "D:/music", true));

    const retry = wrapper.findAll("button").find((button) => button.text() === "重试健康检查");
    expect(retry).toBeDefined();
    await retry!.trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("状态：音乐目录 ✓ · AI ✓ · ffmpeg ✓");
  });

  it("跳过首启会持久化 handled", async () => {
    const { wrapper, store } = await mountSettings();
    await flushPromises();
    const skip = wrapper.findAll("button").find((button) => button.text() === "跳过并开始播放");
    expect(skip).toBeDefined();
    await skip!.trigger("click");

    expect(store.onboardingHandled).toBe(true);
    expect(localStorage.getItem("shiyin.onboarding")).toBe("done");
    expect(store.settingsOpen).toBe(false);
  });

  it.each([
    ["关闭按钮", async (wrapper: VueWrapper) => wrapper.findAll("button").find((button) => button.text() === "✕")!.trigger("click")],
    ["取消按钮", async (wrapper: VueWrapper) => wrapper.findAll("button").find((button) => button.text() === "取消")!.trigger("click")],
    ["Escape", async (wrapper: VueWrapper) => wrapper.find("div.fixed").trigger("keydown", { key: "Escape" })],
  ])("关闭首启设置（%s）会持久化 handled", async (_name, close) => {
    const { wrapper, store } = await mountSettings();
    await flushPromises();
    await close(wrapper);

    expect(store.onboardingHandled).toBe(true);
    expect(localStorage.getItem("shiyin.onboarding")).toBe("done");
    expect(store.settingsOpen).toBe(false);
  });

  it("保存失败时不 finish onboarding 且不关闭设置", async () => {
    const { wrapper, api, store } = await mountSettings();
    vi.mocked(api.saveApiConfig).mockRejectedValue(new Error("save failed"));
    await flushPromises();
    const save = wrapper.findAll("button").find((button) => button.text() === "保存全部");
    await save!.trigger("click");
    await flushPromises();

    expect(store.onboardingHandled).toBe(false);
    expect(store.settingsOpen).toBe(true);
    expect(localStorage.getItem("shiyin.onboarding")).toBeNull();
  });

  it("保存成功会 finish onboarding 并关闭设置", async () => {
    const { wrapper, api, store } = await mountSettings();
    vi.mocked(api.saveApiConfig).mockResolvedValue(config);
    await flushPromises();
    const save = wrapper.findAll("button").find((button) => button.text() === "保存全部");
    await save!.trigger("click");
    await flushPromises();

    expect(store.onboardingHandled).toBe(true);
    expect(store.settingsOpen).toBe(false);
    expect(localStorage.getItem("shiyin.onboarding")).toBe("done");
  });
});
