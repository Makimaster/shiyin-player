<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useSystemStore } from "@/stores/system";
import logo from "@/assets/logo.svg?raw";

const props = defineProps<{ libraryOpen?: boolean; agentOpen?: boolean }>();
const emit = defineEmits<{ library: []; agent: [] }>();
const system = useSystemStore();
const appWindow = isTauri() ? getCurrentWindow() : undefined;
const maximized = ref(false);
let stop: (() => void) | undefined;
let disposed = false;

async function syncWindow() {
  if (appWindow) maximized.value = await appWindow.isMaximized();
}

onMounted(async () => {
  if (!appWindow) return;
  try {
    const unlisten = await appWindow.onResized(() => { void syncWindow().catch(() => {}); });
    if (disposed) unlisten();
    else stop = unlisten;
    await syncWindow();
  } catch { /* Window may already have closed. */ }
});

onUnmounted(() => {
  disposed = true;
  stop?.();
});

async function toggleMaximize() {
  await appWindow?.toggleMaximize();
  await syncWindow();
}
</script>

<template>
  <header class="titlebar glass-bar">
    <div class="bar-left" data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region>
        <span class="brand-mark shiyin-logo-animated" aria-hidden="true" v-html="logo" />
        <span class="brand-wordmark" data-tauri-drag-region>
          <strong data-tauri-drag-region>SHIYIN</strong>
          <small data-tauri-drag-region>拾音</small>
        </span>
      </div>
      <div class="drag-space" data-tauri-drag-region />
    </div>

    <nav aria-label="播放模式" class="mode-switch">
      <span class="mode-thumb" :class="{ cloud: system.mode === 'cloud' }" aria-hidden="true" />
      <button
        v-for="item in (['local', 'cloud'] as const)"
        :key="item"
        class="mode-btn"
        :aria-pressed="system.mode === item"
        @click="system.setMode(item)"
      >
        <svg v-if="item === 'local'" class="icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="8" cy="8" r="5.5" />
          <circle cx="8" cy="8" r="1.6" />
        </svg>
        <svg v-else class="icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M4.5 11.8h7.3a2.4 2.4 0 0 0 .4-4.76A3.6 3.6 0 0 0 5.3 6.2 2.7 2.7 0 0 0 4.5 11.8Z" />
        </svg>
        <span>{{ item === 'local' ? '本地' : '云端' }}</span>
      </button>
    </nav>

    <div class="bar-right" data-tauri-drag-region>
      <div class="drag-space" data-tauri-drag-region />
      <div class="toolbar-actions">
        <button class="tool-btn" :aria-pressed="props.libraryOpen" title="切换曲库面板" @click="emit('library')">
          <svg class="icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="2" y="2.5" width="12" height="11" rx="2" />
            <path d="M6 2.5v11" />
          </svg>
          <span>曲库</span>
        </button>

        <button class="tool-btn" :aria-pressed="props.agentOpen" title="切换 AI 控制台" @click="emit('agent')">
          <svg class="icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M8 2.2c.5 2.8 2.1 4.4 4.8 4.8-2.7.5-4.3 2.1-4.8 4.8-.5-2.7-2.1-4.3-4.8-4.8 2.7-.4 4.3-2 4.8-4.8Z" />
            <path d="M12.5 11.5v2M11.5 12.5h2" />
          </svg>
          <span>AI 控制台</span>
        </button>

        <button class="tool-btn icon-label" title="设置" @click="system.settingsOpen = true">
          <svg class="icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="8" cy="8" r="2.2" />
            <path d="M12.9 9.7a1.2 1.2 0 0 0 .24 1.32l.04.04a1.45 1.45 0 1 1-2.05 2.05l-.04-.04a1.2 1.2 0 0 0-1.32-.24 1.2 1.2 0 0 0-.73 1.1v.12a1.45 1.45 0 1 1-2.9 0v-.06a1.2 1.2 0 0 0-.78-1.1 1.2 1.2 0 0 0-1.32.24l-.04.04a1.45 1.45 0 1 1-2.05-2.05l.04-.04a1.2 1.2 0 0 0 .24-1.32 1.2 1.2 0 0 0-1.1-.73h-.12a1.45 1.45 0 1 1 0-2.9h.06a1.2 1.2 0 0 0 1.1-.78 1.2 1.2 0 0 0-.24-1.32l-.04-.04a1.45 1.45 0 1 1 2.05-2.05l.04.04a1.2 1.2 0 0 0 1.32.24h.06a1.2 1.2 0 0 0 .72-1.1v-.12a1.45 1.45 0 1 1 2.9 0v.06a1.2 1.2 0 0 0 .73 1.1 1.2 1.2 0 0 0 1.32-.24l.04-.04a1.45 1.45 0 1 1 2.05 2.05l-.04.04a1.2 1.2 0 0 0-.24 1.32v.06a1.2 1.2 0 0 0 1.1.72h.12a1.45 1.45 0 1 1 0 2.9h-.06a1.2 1.2 0 0 0-1.1.73Z" />
          </svg>
          <span>设置</span>
        </button>
      </div>

      <div v-if="appWindow" class="window-actions">
        <span class="divider" aria-hidden="true" />
        <button class="win-btn" title="最小化" aria-label="最小化" @click="appWindow.minimize().catch(() => {})">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true">
            <path d="M4 8.5h8" />
          </svg>
        </button>
        <button
          class="win-btn"
          :title="maximized ? '还原' : '最大化'"
          :aria-label="maximized ? '还原' : '最大化'"
          @click="toggleMaximize().catch(() => {})"
        >
          <svg v-if="maximized" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="4" y="5.5" width="6.5" height="6.5" rx="1" />
            <path d="M6 5.5V4.5a1 1 0 0 1 1-1h4.5a1 1 0 0 1 1 1V9a1 1 0 0 1-1 1h-1" />
          </svg>
          <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="4" y="4" width="8" height="8" rx="1.2" />
          </svg>
        </button>
        <button class="win-btn close" title="关闭" aria-label="关闭窗口" @click="appWindow.close().catch(() => {})">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true">
            <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
          </svg>
        </button>
      </div>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 8px;
  height: 44px;
  padding: 0 8px 0 14px;
  border: 0;
  border-bottom: 1px solid var(--border-subtle);
  user-select: none;
}

.bar-left,
.bar-right {
  display: flex;
  align-items: center;
  min-width: 0;
  height: 100%;
}

.bar-right {
  justify-content: flex-end;
}

.brand,
.toolbar-actions,
.window-actions {
  display: flex;
  align-items: center;
  flex-shrink: 0;
}

.brand {
  gap: 8px;
}

.brand-mark {
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  pointer-events: none;
}

.brand-mark :deep(svg) {
  width: 100%;
  height: 100%;
}

.brand-wordmark {
  display: inline-flex;
  align-items: baseline;
  gap: 6px;
  font-family: var(--font-display);
}

.brand-wordmark strong {
  font-size: 12.5px;
  font-weight: 650;
  letter-spacing: 0.16em;
  color: var(--fg-primary);
}

.brand-wordmark small {
  font-size: 11px;
  font-weight: 450;
  letter-spacing: 0.08em;
  color: var(--fg-muted);
}

.drag-space {
  align-self: stretch;
  flex: 1;
  min-width: 6px;
}

/* Sliding capsule mode switch — strictly centered */
.mode-switch {
  justify-self: center;
  position: relative;
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  padding: 2px;
  border-radius: 999px;
  background: rgba(6, 9, 14, 0.72);
  border: 1px solid var(--border-subtle);
  box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.45);
}

.mode-thumb {
  position: absolute;
  top: 2px;
  bottom: 2px;
  left: 2px;
  width: calc(50% - 2px);
  border-radius: 999px;
  background: linear-gradient(180deg, rgba(74, 212, 180, 0.22) 0%, rgba(74, 212, 180, 0.12) 100%);
  border: 1px solid var(--accent-border);
  box-shadow: 0 2px 10px rgba(74, 212, 180, 0.14);
  transition: transform 0.22s var(--ease-out);
  pointer-events: none;
}

.mode-thumb.cloud {
  transform: translateX(100%);
}

.mode-btn {
  position: relative;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-width: 66px;
  height: 26px;
  padding: 0 11px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--fg-secondary);
  transition: color 0.18s var(--ease-out);
  white-space: nowrap;
}

.mode-btn:hover {
  color: var(--fg-primary);
}

.mode-btn[aria-pressed="true"] {
  color: var(--accent-bright);
}

/* Toolbar actions */
.toolbar-actions {
  gap: 4px;
}

.tool-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid transparent;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--fg-secondary);
  background: transparent;
  white-space: nowrap;
  transition: background-color 0.16s var(--ease-out), color 0.16s var(--ease-out), border-color 0.16s var(--ease-out);
}

.tool-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.tool-btn[aria-pressed="true"] {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.22);
}

.icon {
  width: 13.5px;
  height: 13.5px;
  flex-shrink: 0;
}

/* Window controls */
.window-actions {
  gap: 2px;
  margin-left: 2px;
}

.divider {
  width: 1px;
  height: 16px;
  margin-right: 4px;
  background: var(--border-subtle);
}

.win-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 28px;
  border-radius: 6px;
  color: var(--fg-secondary);
  background: transparent;
  transition: background-color 0.15s var(--ease-out), color 0.15s var(--ease-out);
}

.win-btn svg {
  width: 14px;
  height: 14px;
}

.win-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.win-btn.close:hover {
  color: #fff;
  background: #d64556;
}
</style>
