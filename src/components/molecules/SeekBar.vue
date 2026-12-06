<script setup lang="ts">
import { computed } from "vue";
import { usePlayerStore } from "@/stores/player";

const player = usePlayerStore();
const duration = computed(() => (Number.isFinite(player.duration) ? Math.max(0, player.duration) : 0));
const elapsed = computed(() => Math.max(0, Math.min(player.progress || 0, duration.value)));
const percent = computed(() => (duration.value ? (elapsed.value / duration.value) * 100 : 0));

function formatTime(seconds: number) {
  return `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
}

function seekBy(delta: number) {
  player.seek(Math.max(0, Math.min(elapsed.value + delta, duration.value)));
}
</script>

<template>
  <div class="seek-row">
    <span class="time-label text-right">{{ formatTime(elapsed) }}</span>
    <input
      class="seek-slider"
      type="range"
      min="0"
      :max="duration"
      step="0.01"
      :value="elapsed"
      :disabled="!duration"
      aria-label="播放进度"
      :aria-valuetext="`${formatTime(elapsed)} / ${formatTime(duration)}`"
      :style="{ '--played': `${percent}%` }"
      @input="player.seek(($event.target as HTMLInputElement).valueAsNumber)"
      @keydown.left.prevent="seekBy(-5)"
      @keydown.right.prevent="seekBy(5)"
    />
    <span class="time-label">{{ formatTime(duration) }}</span>
  </div>
</template>

<style scoped>
.seek-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}

.time-label {
  min-width: 36px;
  font-family: var(--font-mono);
  font-size: 10.5px;
  font-variant-numeric: tabular-nums;
  color: var(--fg-muted);
  user-select: none;
}

.seek-slider {
  appearance: none;
  flex: 1;
  min-width: 0;
  height: 16px;
  cursor: pointer;
  background: transparent;
}

.seek-slider:disabled {
  cursor: default;
}

.seek-slider:focus-visible {
  outline: 2px solid var(--accent-soft);
  outline-offset: 2px;
  border-radius: 6px;
}

.seek-slider::-webkit-slider-runnable-track {
  height: 4px;
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--accent) 0%,
    var(--accent-soft) var(--played),
    rgba(255, 255, 255, 0.11) var(--played),
    rgba(255, 255, 255, 0.11) 100%
  );
  transition: height 0.15s var(--ease-out);
}

.seek-slider:hover:not(:disabled)::-webkit-slider-runnable-track {
  height: 5px;
}

.seek-slider::-moz-range-track {
  height: 4px;
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--accent) 0%,
    var(--accent-soft) var(--played),
    rgba(255, 255, 255, 0.11) var(--played),
    rgba(255, 255, 255, 0.11) 100%
  );
}

.seek-slider::-webkit-slider-thumb {
  appearance: none;
  width: 10px;
  height: 10px;
  margin-top: -3px;
  border-radius: 50%;
  background: #f5fbff;
  border: 1.5px solid var(--accent);
  box-shadow: 0 0 0 3px rgba(74, 212, 180, 0.16), 0 2px 6px rgba(0, 0, 0, 0.45);
  transition: transform 0.15s var(--ease-out), box-shadow 0.15s var(--ease-out);
}

.seek-slider:hover:not(:disabled)::-webkit-slider-thumb,
.seek-slider:focus-visible:not(:disabled)::-webkit-slider-thumb {
  transform: scale(1.24);
  margin-top: -2.5px;
  box-shadow: 0 0 0 4px rgba(74, 212, 180, 0.24), 0 2px 8px rgba(0, 0, 0, 0.5);
}

.seek-slider::-moz-range-thumb {
  width: 10px;
  height: 10px;
  border: 1.5px solid var(--accent);
  border-radius: 50%;
  background: #f5fbff;
  box-shadow: 0 0 0 3px rgba(74, 212, 180, 0.16);
}

.seek-slider:disabled::-webkit-slider-thumb {
  opacity: 0;
}

.seek-slider:disabled::-moz-range-thumb {
  opacity: 0;
}
</style>
