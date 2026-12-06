import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { getAppInfo, getSettings, healthCheck, saveSettings } from "@/services/bridge";
import type { AppInfo, AppMode, HealthCheck, PublicSettingsDto, SaveSettingsInput } from "@/types";

export const useSystemStore = defineStore("system", () => {
  const mode = ref<AppMode>(localStorage.getItem("shiyin.mode") === "cloud" ? "cloud" : "local");
  const appInfo = ref<AppInfo>(), health = ref<HealthCheck>(), settings = ref<PublicSettingsDto>();
  const settingsOpen = ref(false), onboardingHandled = ref(localStorage.getItem("shiyin.onboarding") === "done");
  const danmakuEnabled = computed(() => settings.value?.danmakuEnabled ?? true);
  const lowPowerMode = computed(() => settings.value?.lowPowerMode ?? false);
  function setMode(value: AppMode) { mode.value = value; localStorage.setItem("shiyin.mode", value); }
  function toggleMode() { setMode(mode.value === "local" ? "cloud" : "local"); }
  function finishOnboarding() { onboardingHandled.value = true; localStorage.setItem("shiyin.onboarding", "done"); }
  function closeSettings() { if (settingsOpen.value) finishOnboarding(); settingsOpen.value = false; }
  async function loadSettings() { settings.value = await getSettings(); return settings.value; }
  async function refreshHealth() { health.value = await healthCheck(); }
  async function initialize() {
    const results = await Promise.allSettled([getAppInfo().then((value) => { appInfo.value = value; }), loadSettings(), refreshHealth()]);
    if (!onboardingHandled.value && settings.value && (!settings.value.aiConfigured || !settings.value.musicDir.trim())) settingsOpen.value = true;
    const failed = results.find((result) => result.status === "rejected");
    if (failed?.status === "rejected") throw failed.reason;
  }
  async function applySettings(patch: SaveSettingsInput) {
    settings.value = await saveSettings(patch);
    void refreshHealth().catch(() => {});
    return settings.value;
  }
  return { mode, appInfo, health, settings, settingsOpen, onboardingHandled, danmakuEnabled, lowPowerMode,
    setMode, toggleMode, finishOnboarding, closeSettings, loadSettings, refreshHealth, initialize, applySettings };
});
