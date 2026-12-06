<script setup lang="ts">
import { usePlayerStore } from "@/stores/player";

const playerStore = usePlayerStore();

function onVolumeInput(e: Event) {
  const target = e.target as HTMLInputElement;
  playerStore.setVolume(target.valueAsNumber);
}
</script>

<template>
  <div class="flex items-center gap-1.5">
    <!-- 静音按钮 -->
    <button
      class="w-7 h-7 flex items-center justify-center text-fg-muted hover:text-fg-primary transition-colors"
      title="静音切换"
      @click="playerStore.toggleMute()"
    >
      <!-- 有声音 -->
      <svg v-if="!playerStore.muted && playerStore.volume > 0" class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
        <path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02z"/>
      </svg>
      <!-- 静音 -->
      <svg v-else class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
        <path d="M16.5 12c0-1.77-1.02-3.29-2.5-4.03v2.21l2.45 2.45c.03-.2.05-.41.05-.63zm2.5 0c0 .94-.2 1.82-.54 2.64l1.51 1.51C20.63 14.91 21 13.5 21 12c0-4.28-2.99-7.86-7-8.77v2.06c2.89.86 5 3.54 5 6.71zM4.27 3L3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4L9.91 6.09 12 8.18V4z"/>
      </svg>
    </button>

    <!-- 音量滑块 -->
    <div class="relative w-20 h-5 flex items-center">
      <!-- 背景轨道 -->
      <div class="absolute inset-y-0 left-0 right-0 flex items-center">
        <div class="w-full h-1 rounded-full bg-white/10" />
      </div>
      <!-- 音量填充 -->
      <div class="absolute inset-y-0 left-0 flex items-center" :style="{ width: `${playerStore.volume * 100}%` }">
        <div class="w-full h-1 rounded-full bg-gradient-to-r from-aurora-indigo to-holo-mint shadow-sm shadow-holo-mint/30" />
      </div>
      <!-- 原生 range 叠加层（透明，捕捉事件） -->
      <input
        type="range"
        min="0"
        max="1"
        step="0.01"
        :value="playerStore.volume"
        class="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
        @input="onVolumeInput"
      />
    </div>

    <!-- 音量百分比 -->
    <span class="text-[10px] text-fg-muted font-mono w-7 text-right tabular-nums">
      {{ Math.round(playerStore.volume * 100) }}
    </span>
  </div>
</template>
