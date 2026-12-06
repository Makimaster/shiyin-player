<script setup lang="ts">
import { ref, computed } from "vue";
import { usePlayerStore } from "@/stores/player";

const playerStore = usePlayerStore();

const seekBarRef = ref<HTMLElement | null>(null);
const isDragging = ref(false);

/** 进度百分比 */
const percent = computed(() => {
  const dur = playerStore.duration || 1;
  return Math.min(100, (playerStore.progress / dur) * 100);
});

/** 格式化时间为 m:ss */
function fmtTime(sec: number): string {
  if (!isFinite(sec) || sec < 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

/** 处理进度条点击 */
function onSeekBarClick(e: MouseEvent) {
  const el = seekBarRef.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  playerStore.seek(ratio * (playerStore.duration || 0));
}

/** 拖拽开始 */
function onSeekMouseDown(e: MouseEvent) {
  isDragging.value = true;
  onSeekBarClick(e);
  window.addEventListener("mousemove", onSeekMouseMove);
  window.addEventListener("mouseup", onSeekMouseUp);
}

function onSeekMouseMove(e: MouseEvent) {
  if (!isDragging.value) return;
  onSeekBarClick(e);
}

function onSeekMouseUp() {
  isDragging.value = false;
  window.removeEventListener("mousemove", onSeekMouseMove);
  window.removeEventListener("mouseup", onSeekMouseUp);
}
</script>

<template>
  <div class="flex items-center gap-2 w-full">
    <!-- 已播放时间 -->
    <span class="text-[10px] text-fg-muted font-mono w-10 text-right tabular-nums">
      {{ fmtTime(playerStore.progress) }}
    </span>

    <!-- 进度条 -->
    <div
      ref="seekBarRef"
      class="flex-1 h-1.5 rounded-full bg-white/10 cursor-pointer relative group"
      role="slider"
      :aria-valuenow="Math.round(playerStore.progress)"
      :aria-valuemin="0"
      :aria-valuemax="Math.round(playerStore.duration || 0)"
      @mousedown="onSeekMouseDown"
    >
      <!-- 已播放进度 -->
      <div
        class="absolute inset-y-0 left-0 rounded-full
               bg-gradient-to-r from-aurora-indigo via-aurora-violet to-holo-mint
               shadow-sm shadow-holo-mint/30 transition-[width] duration-75"
        :style="{ width: `${percent}%` }"
      />

      <!-- 拖拽手柄（hover 可见） -->
      <div
        class="absolute top-1/2 -translate-y-1/2 w-3 h-3 rounded-full bg-white
               shadow-lg shadow-white/30 opacity-0 group-hover:opacity-100
               transition-opacity"
        :style="{ left: `calc(${percent}% - 6px)` }"
      />

      <!-- 螃蟹图标（播放时全息发光） -->
      <div
        class="absolute top-1/2 -translate-y-1/2 -translate-x-1/2
               transition-all duration-300 pointer-events-none"
        :class="playerStore.isPlaying ? 'hologram-crab playing' : 'hologram-crab'"
        :style="{ left: `calc(${percent}% )` }"
      >
        <svg class="w-4 h-4" viewBox="0 0 16 16" fill="currentColor">
          <rect x="2" y="3" width="3" height="2" rx="0.5"/>
          <rect x="11" y="3" width="3" height="2" rx="0.5"/>
          <rect x="1" y="6" width="14" height="3" rx="1"/>
          <rect x="4" y="9" width="2" height="3" rx="0.5"/>
          <rect x="10" y="9" width="2" height="3" rx="0.5"/>
          <rect x="7" y="5" width="2" height="1" rx="0.5"/>
        </svg>
      </div>
    </div>

    <!-- 总时长 -->
    <span class="text-[10px] text-fg-muted font-mono w-10 tabular-nums">
      {{ fmtTime(playerStore.duration) }}
    </span>
  </div>
</template>
