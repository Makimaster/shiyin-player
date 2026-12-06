/**
 * 全局键盘快捷键 Composable
 *
 * 支持的快捷键:
 *   Space          → 播放/暂停
 *   ← / →          → 上一首/下一首
 *   Ctrl+← / Ctrl+→ → 快退/快进 5 秒
 *   ↑ / ↓          → 音量加减
 *   M              → 静音切换
 *   Esc            → 关闭设置面板
 *
 * 输入框中不触发（textarea/input/contenteditable）。
 */
import { onMounted, onUnmounted } from "vue";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";

export function useKeyboard() {
  const playerStore = usePlayerStore();
  const systemStore = useSystemStore();

  function onKeyDown(e: KeyboardEvent) {
    if (e.code === "Escape" && systemStore.settingsOpen) { systemStore.closeSettings(); return; }
    // 输入框内不处理快捷键
    const tag = (e.target as HTMLElement)?.tagName?.toLowerCase();
    const isEditable = (e.target as HTMLElement)?.getAttribute?.("contenteditable") === "true";
    if (tag === "input" || tag === "textarea" || tag === "select" || isEditable || (tag === "button" && e.code === "Space")) return;

    switch (e.code) {
      case "Space":
        e.preventDefault();
        playerStore.togglePlay();
        break;
      case "ArrowLeft":
        e.preventDefault();
        if (e.ctrlKey) {
          playerStore.seek(playerStore.progress - 5);
        } else {
          playerStore.prev();
        }
        break;
      case "ArrowRight":
        e.preventDefault();
        if (e.ctrlKey) {
          playerStore.seek(playerStore.progress + 5);
        } else {
          playerStore.next();
        }
        break;
      case "ArrowUp":
        e.preventDefault();
        playerStore.setVolume(Math.min(1, playerStore.volume + 0.05));
        break;
      case "ArrowDown":
        e.preventDefault();
        playerStore.setVolume(Math.max(0, playerStore.volume - 0.05));
        break;
      case "KeyM":
        if (!e.ctrlKey && !e.metaKey) {
          playerStore.toggleMute();
        }
        break;
    }
  }

  onMounted(() => {
    window.addEventListener("keydown", onKeyDown);
  });

  onUnmounted(() => {
    window.removeEventListener("keydown", onKeyDown);
  });
}
