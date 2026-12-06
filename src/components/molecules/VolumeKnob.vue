<script setup lang="ts">
import { computed } from "vue";
import { usePlayerStore } from "@/stores/player";

const playerStore = usePlayerStore();
const effectiveVolume = computed(() => (playerStore.muted ? 0 : playerStore.volume));
const percent = computed(() => Math.round(effectiveVolume.value * 100));

function onVolumeInput(e: Event) {
  const target = e.target as HTMLInputElement;
  playerStore.setVolume(target.valueAsNumber);
}
</script>

<template>
  <div class="volume-wrap">
    <button
      class="mute-btn"
      title="静音切换"
      :aria-label="effectiveVolume === 0 ? '取消静音' : '静音'"
      @click="playerStore.toggleMute()"
    >
      <!-- 静音 -->
      <svg v-if="effectiveVolume === 0" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M9.5 5.2 6 8.2H3.5v3.6H6l3.5 3V5.2Z" />
        <path d="m13 8 4 4M17 8l-4 4" />
      </svg>
      <!-- 低音量 -->
      <svg v-else-if="effectiveVolume < 0.5" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M9.5 5.2 6 8.2H3.5v3.6H6l3.5 3V5.2Z" />
        <path d="M12.8 7.8a3.2 3.2 0 0 1 0 4.4" />
      </svg>
      <!-- 高音量 -->
      <svg v-else viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M9.5 5.2 6 8.2H3.5v3.6H6l3.5 3V5.2Z" />
        <path d="M12.8 7.8a3.2 3.2 0 0 1 0 4.4" />
        <path d="M15.2 5.6a6.2 6.2 0 0 1 0 8.8" />
      </svg>
    </button>

    <input
      class="vol-slider"
      type="range"
      min="0"
      max="1"
      step="0.01"
      aria-label="音量"
      :value="playerStore.volume"
      :style="{ '--vol': `${percent}%` }"
      @input="onVolumeInput"
    />

    <span class="vol-num tabular-nums">{{ Math.round(playerStore.volume * 100) }}</span>
  </div>
</template>

<style scoped>
.volume-wrap {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.mute-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border-radius: 7px;
  color: var(--fg-secondary);
  background: transparent;
  transition: color 0.15s, background-color 0.15s;
}

.mute-btn svg {
  width: 15.5px;
  height: 15.5px;
}

.mute-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.vol-slider {
  appearance: none;
  width: 74px;
  height: 16px;
  background: transparent;
  cursor: pointer;
}

.vol-slider:focus-visible {
  outline: 2px solid var(--accent-soft);
  outline-offset: 2px;
  border-radius: 6px;
}

.vol-slider::-webkit-slider-runnable-track {
  height: 3.5px;
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--accent) 0%,
    var(--accent-soft) var(--vol),
    rgba(255, 255, 255, 0.12) var(--vol),
    rgba(255, 255, 255, 0.12) 100%
  );
}

.vol-slider::-moz-range-track {
  height: 3.5px;
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--accent) 0%,
    var(--accent-soft) var(--vol),
    rgba(255, 255, 255, 0.12) var(--vol),
    rgba(255, 255, 255, 0.12) 100%
  );
}

.vol-slider::-webkit-slider-thumb {
  appearance: none;
  width: 9px;
  height: 9px;
  margin-top: -2.75px;
  border-radius: 50%;
  background: #edf1f7;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  transition: transform 0.14s var(--ease-out);
}

.vol-slider:hover::-webkit-slider-thumb {
  transform: scale(1.22);
}

.vol-slider::-moz-range-thumb {
  width: 9px;
  height: 9px;
  border: 0;
  border-radius: 50%;
  background: #edf1f7;
}

.vol-num {
  width: 24px;
  text-align: right;
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
}
</style>
