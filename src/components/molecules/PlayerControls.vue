<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { usePlayerStore } from "@/stores/player";
import type { PlaybackMode } from "@/stores/player";

const playerStore = usePlayerStore();
const modeMenuOpen = ref(false);
const menuHost = ref<HTMLElement | null>(null);

const playbackModes: Array<{
  id: PlaybackMode;
  label: string;
  description: string;
}> = [
  { id: "shuffle", label: "随机播放", description: "打乱队列播放，每轮尽量不重复" },
  { id: "sequence", label: "顺序播放", description: "播完队列末尾后停止" },
  { id: "one", label: "单曲循环", description: "持续重播当前曲目" },
  { id: "all", label: "列表循环", description: "播完末尾后回到第一首" },
];

function selectMode(mode: PlaybackMode) {
  playerStore.setPlaybackMode(mode);
  modeMenuOpen.value = false;
}

function modeTitle(mode: PlaybackMode) {
  return playbackModes.find((item) => item.id === mode)?.label ?? "顺序播放";
}

function onOutsideClick(event: MouseEvent) {
  if (!modeMenuOpen.value) return;
  if (menuHost.value && !menuHost.value.contains(event.target as Node)) {
    modeMenuOpen.value = false;
  }
}

function onEscape(event: KeyboardEvent) {
  if (event.key === "Escape" && modeMenuOpen.value) modeMenuOpen.value = false;
}

onMounted(() => {
  document.addEventListener("pointerdown", onOutsideClick);
  window.addEventListener("keydown", onEscape);
});

onUnmounted(() => {
  document.removeEventListener("pointerdown", onOutsideClick);
  window.removeEventListener("keydown", onEscape);
});
</script>

<template>
  <div class="controls">
    <!-- 播放模式 -->
    <div ref="menuHost" class="mode-wrap">
      <button
        data-testid="playback-mode-button"
        class="ctrl-btn"
        :class="{ active: playerStore.playbackMode !== 'sequence' }"
        :title="modeTitle(playerStore.playbackMode)"
        :aria-label="modeTitle(playerStore.playbackMode)"
        :aria-expanded="modeMenuOpen"
        @click="modeMenuOpen = !modeMenuOpen"
      >
        <svg v-if="playerStore.playbackMode === 'shuffle'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 6h2.7a3 3 0 0 1 2.4 1.2l3.8 5.6a3 3 0 0 0 2.4 1.2H17" />
          <path d="M14.5 11.5 17 14l-2.5 2.5" />
          <path d="M3 14h2.7a3 3 0 0 0 2.1-.9" />
          <path d="M12.2 6.9a3 3 0 0 1 2.1-.9H17" />
          <path d="M14.5 3.5 17 6l-2.5 2.5" />
        </svg>
        <svg v-else-if="playerStore.playbackMode === 'sequence'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M4 6h12M4 10h12M4 14h7.5" />
          <path d="m14 12 2.5 2-2.5 2" />
        </svg>
        <svg v-else viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M14 3.5 16.5 6 14 8.5" />
          <path d="M4 10V8a2 2 0 0 1 2-2h10.5" />
          <path d="M6 16.5 3.5 14 6 11.5" />
          <path d="M16 10v2a2 2 0 0 1-2 2H3.5" />
        </svg>
        <span v-if="playerStore.playbackMode === 'one'" class="one-badge">1</span>
      </button>

      <div v-if="modeMenuOpen" class="mode-menu glass-panel-strong" role="menu">
        <button
          v-for="mode in playbackModes"
          :key="mode.id"
          :data-testid="`mode-${mode.id}`"
          class="mode-item"
          :class="{ selected: playerStore.playbackMode === mode.id }"
          role="menuitemradio"
          :aria-checked="playerStore.playbackMode === mode.id"
          @click="selectMode(mode.id)"
        >
          <span class="mode-icon">
            <svg v-if="mode.id === 'shuffle'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M3 6h2.7a3 3 0 0 1 2.4 1.2l3.8 5.6a3 3 0 0 0 2.4 1.2H17" />
              <path d="M14.5 11.5 17 14l-2.5 2.5" />
              <path d="M3 14h2.7a3 3 0 0 0 2.1-.9" />
              <path d="M12.2 6.9a3 3 0 0 1 2.1-.9H17" />
              <path d="M14.5 3.5 17 6l-2.5 2.5" />
            </svg>
            <svg v-else-if="mode.id === 'sequence'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M4 6h12M4 10h12M4 14h7.5" />
              <path d="m14 12 2.5 2-2.5 2" />
            </svg>
            <svg v-else viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M14 3.5 16.5 6 14 8.5" />
              <path d="M4 10V8a2 2 0 0 1 2-2h10.5" />
              <path d="M6 16.5 3.5 14 6 11.5" />
              <path d="M16 10v2a2 2 0 0 1-2 2H3.5" />
            </svg>
          </span>
          <span class="mode-copy">
            <span class="mode-title">{{ mode.label }}</span>
            <span class="mode-desc">{{ mode.description }}</span>
          </span>
          <svg
            v-if="playerStore.playbackMode === mode.id"
            class="check-icon"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.9"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
          </svg>
        </button>
      </div>
    </div>

    <!-- 上一首 -->
    <button
      class="ctrl-btn"
      :disabled="!playerStore.hasPrev"
      title="上一首"
      aria-label="上一首"
      @click="playerStore.prev()"
    >
      <svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <rect x="4" y="4.5" width="2" height="11" rx="1" />
        <path d="M15.4 5.2a.9.9 0 0 0-1.4-.74L7.7 9.26a.9.9 0 0 0 0 1.48l6.3 4.8a.9.9 0 0 0 1.4-.74V5.2Z" />
      </svg>
    </button>

    <!-- 播放/暂停 -->
    <button
      class="play-btn"
      :class="{ playing: playerStore.isPlaying }"
      title="播放/暂停"
      aria-label="播放/暂停"
      @click="playerStore.togglePlay()"
    >
      <svg v-if="!playerStore.isPlaying" class="play-icon" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <path d="M6.4 4.3a1 1 0 0 1 1.5-.86l8.6 5.7a1 1 0 0 1 0 1.72l-8.6 5.7a1 1 0 0 1-1.5-.86V4.3Z" />
      </svg>
      <svg v-else viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <rect x="5.4" y="4.2" width="3.4" height="11.6" rx="1.2" />
        <rect x="11.2" y="4.2" width="3.4" height="11.6" rx="1.2" />
      </svg>
    </button>

    <!-- 下一首 -->
    <button
      class="ctrl-btn"
      :disabled="!playerStore.hasNext"
      title="下一首"
      aria-label="下一首"
      @click="playerStore.next()"
    >
      <svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <path d="M4.6 5.2a.9.9 0 0 1 1.4-.74l6.3 4.8a.9.9 0 0 1 0 1.48L6 15.54a.9.9 0 0 1-1.4-.74V5.2Z" />
        <rect x="14" y="4.5" width="2" height="11" rx="1" />
      </svg>
    </button>

    <!-- 停止 -->
    <button
      class="ctrl-btn stop-btn"
      title="停止"
      aria-label="停止"
      @click="playerStore.clearQueue()"
    >
      <svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <rect x="5.5" y="5.5" width="9" height="9" rx="2" />
      </svg>
    </button>
  </div>
</template>

<style scoped>
.controls {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.mode-wrap {
  position: relative;
}

.ctrl-btn {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border-radius: 9px;
  color: var(--fg-secondary);
  background: transparent;
  transition: color 0.15s var(--ease-out), background-color 0.15s var(--ease-out), transform 0.12s var(--ease-out);
}

.ctrl-btn svg {
  width: 17px;
  height: 17px;
}

.ctrl-btn:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.ctrl-btn:active:not(:disabled) {
  transform: scale(0.94);
}

.ctrl-btn:disabled {
  opacity: 0.34;
}

.ctrl-btn.active {
  color: var(--accent-soft);
}

.stop-btn:hover:not(:disabled) {
  color: var(--color-danger);
  background: var(--color-danger-dim);
}

.one-badge {
  position: absolute;
  top: 3px;
  right: 3px;
  font-family: var(--font-mono);
  font-size: 8.5px;
  font-weight: 700;
  line-height: 1;
  color: var(--accent-bright);
}

/* Primary Play/Pause button */
.play-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  border-radius: 999px;
  color: #091311;
  background: linear-gradient(180deg, #f4f8fc 0%, #dbe4ee 100%);
  box-shadow:
    0 4px 16px rgba(0, 0, 0, 0.38),
    inset 0 1px 0 rgba(255, 255, 255, 0.85);
  transition: transform 0.16s var(--ease-out), box-shadow 0.2s var(--ease-out), background 0.2s var(--ease-out);
}

.play-btn svg {
  width: 17px;
  height: 17px;
}

.play-btn .play-icon {
  margin-left: 1.5px;
}

.play-btn:hover {
  transform: scale(1.05);
  background: linear-gradient(180deg, #ffffff 0%, #e5eef7 100%);
  box-shadow:
    0 6px 20px rgba(74, 212, 180, 0.22),
    inset 0 1px 0 rgba(255, 255, 255, 0.95);
}

.play-btn:active {
  transform: scale(0.96);
}

.play-btn.playing {
  background: linear-gradient(180deg, #74e5ca 0%, #42c9aa 100%);
  color: var(--accent-fg);
  box-shadow:
    0 4px 18px rgba(74, 212, 180, 0.34),
    inset 0 1px 0 rgba(255, 255, 255, 0.45);
}

/* Playback mode popover */
.mode-menu {
  position: absolute;
  bottom: calc(100% + 10px);
  left: 50%;
  transform: translateX(-50%);
  z-index: 30;
  width: 236px;
  padding: 5px;
  border-radius: 12px;
  background: rgba(16, 20, 30, 0.96);
  border: 1px solid var(--border-default);
}

.mode-item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 8px 9px;
  border-radius: 8px;
  text-align: left;
  color: var(--fg-secondary);
  background: transparent;
  transition: background-color 0.14s var(--ease-out), color 0.14s var(--ease-out);
}

.mode-item:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.mode-item.selected {
  color: var(--accent-soft);
  background: var(--accent-dim);
}

.mode-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.05);
  flex-shrink: 0;
}

.mode-icon svg {
  width: 15px;
  height: 15px;
}

.mode-copy {
  min-width: 0;
  flex: 1;
}

.mode-title {
  display: block;
  font-size: 12.5px;
  font-weight: 550;
  line-height: 1.25;
}

.mode-desc {
  display: block;
  margin-top: 2px;
  font-size: 10.5px;
  color: var(--fg-muted);
  line-height: 1.3;
}

.check-icon {
  width: 14px;
  height: 14px;
  flex-shrink: 0;
  color: var(--accent);
}
</style>
