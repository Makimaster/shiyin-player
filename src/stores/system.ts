import { defineStore } from "pinia";
import { ref } from "vue";
import type { AppMode } from "@/types";

/** 全局系统状态 */
export const useSystemStore = defineStore("system", () => {
  const mode = ref<AppMode>("local");
  const settingsOpen = ref(false);
  const danmakuEnabled = ref(true);
  const libraryRefreshToken = ref(0);
  const onboardingHandled = ref(localStorage.getItem("shiyin.onboarding") === "done");
  function finishOnboarding() { onboardingHandled.value = true; localStorage.setItem("shiyin.onboarding", "done"); }

  function setMode(m: AppMode) {
    mode.value = m;
    localStorage.setItem("shiyin.mode", m);
  }

  function toggleMode() {
    setMode(mode.value === "local" ? "cloud" : "local");
  }

  function requestLibraryRefresh() {
    libraryRefreshToken.value += 1;
  }

  // 从 localStorage 恢复上次模式
  const saved = localStorage.getItem("shiyin.mode");
  if (saved === "local" || saved === "cloud") {
    mode.value = saved;
  }

  return { mode, settingsOpen, danmakuEnabled, libraryRefreshToken, onboardingHandled, finishOnboarding, setMode, toggleMode, requestLibraryRefresh };
});
