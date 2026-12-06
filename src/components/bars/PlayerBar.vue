<script setup lang="ts">
import { useSystemStore } from "@/stores/system";
import TrackInfo from "@/components/molecules/TrackInfo.vue";
import PlayerControls from "@/components/molecules/PlayerControls.vue";
import SeekBar from "@/components/molecules/SeekBar.vue";
import VolumeKnob from "@/components/molecules/VolumeKnob.vue";
import QueuePopover from "@/components/molecules/QueuePopover.vue";

const systemStore = useSystemStore();
</script>

<template>
  <div class="player-bar glass-panel-strong select-none">
    <!-- 上排：曲目信息 + 播控中枢 + 音量 + 队列 + 弹幕 -->
    <div class="bar-top">
      <TrackInfo class="track-slot" />
      <PlayerControls class="controls-slot" />
      <div class="utility-slot">
        <VolumeKnob class="hidden md:flex" />
        <span class="hidden sm:block bar-divider" aria-hidden="true" />
        <QueuePopover class="hidden sm:inline-flex" />
        <button
          class="danmaku-btn hidden sm:inline-flex"
          title="弹幕开关"
          aria-label="弹幕开关"
          :disabled="!systemStore.settings"
          :aria-pressed="systemStore.danmakuEnabled"
          @click="systemStore.applySettings({ danmakuEnabled: !systemStore.danmakuEnabled }).catch(() => {})"
        >
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="2" y="3" width="12" height="9.2" rx="2.2" />
            <path d="M5 6.4h4M5 9h6" />
          </svg>
          <span>弹幕</span>
        </button>
      </div>
    </div>

    <!-- 下排：丝滑进度条 -->
    <SeekBar />
  </div>
</template>

<style scoped>
.player-bar {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 8px 14px 7px;
  border-radius: 14px;
}

.bar-top {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.track-slot {
  min-width: 0;
}

.controls-slot {
  justify-self: center;
}

.utility-slot {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  min-width: 0;
}

.bar-divider {
  width: 1px;
  height: 16px;
  background: var(--border-subtle);
  flex-shrink: 0;
}

.danmaku-btn {
  align-items: center;
  gap: 4px;
  height: 26px;
  padding: 0 8px;
  border-radius: 7px;
  border: 1px solid transparent;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-muted);
  background: transparent;
  white-space: nowrap;
  transition: color 0.16s var(--ease-out), background-color 0.16s var(--ease-out), border-color 0.16s var(--ease-out);
}

.danmaku-btn svg {
  width: 13px;
  height: 13px;
}

.danmaku-btn:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.danmaku-btn[aria-pressed="true"] {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.24);
}

.danmaku-btn:disabled {
  opacity: 0.45;
}

@media (max-width: 720px) {
  .bar-top {
    grid-template-columns: minmax(0, 1fr) auto;
  }

  .utility-slot {
    display: none;
  }
}
</style>
