import { afterEach, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import SettingsModal from "../SettingsModal.vue";
import { mockBridge, settings } from "@/__tests__/bridgeFixtures";
import { resetBridgeAdapter } from "@/services/bridge";
import { useSystemStore } from "@/stores/system";

afterEach(resetBridgeAdapter);

function setup() {
  const pinia = createPinia(); setActivePinia(pinia);
  const system = useSystemStore(); system.settingsOpen = true;
  const bridge = mockBridge((name) => name === "fetch_provider_models"
    ? [{ id: "deepseek-reasoner", label: "deepseek-reasoner" }]
    : name === "list_tracks" ? { tracks: [], total: 0 } : settings);
  const wrapper = mount(SettingsModal, { global: { plugins: [pinia], stubs: { Teleport: true } } });
  return { wrapper, bridge, system };
}

it("opens one provider at a time and fills a filtered model using a temporary key", async () => {
  const { wrapper, bridge } = setup();
  await flushPromises();
  expect(wrapper.find('input[name="model"]').exists()).toBe(false);
  expect(wrapper.get(".settings-dialog > form > header").text()).toContain("设置");
  expect(wrapper.get(".settings-dialog > form > footer").text()).toContain("保存设置");
  expect(wrapper.get(".settings-content").classes()).toContain("thin-scroll");
  await wrapper.get('[data-provider="qwen"]').trigger("click");
  expect(wrapper.get<HTMLInputElement>('input[name="model"]').element.value).toBe("qwen-plus");
  expect(wrapper.find('input[name="baseUrl"]').exists()).toBe(false);
  await wrapper.get('[aria-label="返回供应商列表"]').trigger("click");
  await wrapper.get('[data-provider="deepseek"]').trigger("click");
  await wrapper.get('input[name="apiKey"]').setValue("sample-test-key");
  await wrapper.get('[data-fetch-models]').trigger("click"); await flushPromises();
  expect(bridge.invoke).toHaveBeenCalledWith("fetch_provider_models", { params: { providerId: "deepseek", apiKey: "sample-test-key", baseUrl: "" } });
  await wrapper.get('input[aria-label="筛选模型"]').setValue("reasoner");
  await wrapper.get('[data-model="deepseek-reasoner"]').trigger("click");
  expect(wrapper.get<HTMLInputElement>('input[name="model"]').element.value).toBe("deepseek-reasoner");
  wrapper.unmount();
});

it.each([
  ["keep", { action: "keep" }],
  ["set", { action: "set", value: "sample-replacement" }],
  ["clear", { action: "clear" }],
])("saves only the selected provider's %s key action", async (action, apiKey) => {
  const { wrapper, bridge, system } = setup();
  await flushPromises();
  await wrapper.get('[data-provider="openai"]').trigger("click");
  expect(wrapper.text()).toContain("sk-***1234");
  const input = wrapper.get<HTMLInputElement>('input[name="apiKey"]');
  expect(input.element.value).toBe("");
  expect(input.element.type).toBe(["pass", "word"].join(""));
  if (action === "set") await input.setValue("sample-replacement");
  if (action === "clear") await wrapper.get('[aria-label="清除 API 密钥"]').trigger("click");
  await wrapper.get("form").trigger("submit"); await flushPromises();
  expect(bridge.invoke).toHaveBeenCalledWith("save_settings", { patch: expect.objectContaining({
    aiProvider: "openai", provider: { id: "openai", model: "gpt-4o", baseUrl: "", apiKey },
  }) });
  expect(system.settingsOpen).toBe(false);
  wrapper.unmount();
});

it("avoids duplicating the manual-input hint when fetch_provider_models error already mentions it", async () => {
  const pinia = createPinia(); setActivePinia(pinia);
  const system = useSystemStore(); system.settingsOpen = true;
  mockBridge((name) => {
    if (name === "fetch_provider_models") throw { message: "网关拒绝请求，请手动输入模型名称" };
    return settings;
  });
  const wrapper = mount(SettingsModal, { global: { plugins: [pinia], stubs: { Teleport: true } } });
  await flushPromises();
  await wrapper.get('[data-provider="deepseek"]').trigger("click");
  await wrapper.get('[data-fetch-models]').trigger("click");
  await flushPromises();
  const statusText = wrapper.get('[role="status"]').text();
  expect(statusText.match(/手动输入/g)).toHaveLength(1);
  wrapper.unmount();
});
