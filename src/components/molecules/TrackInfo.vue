<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from "vue";
import { usePlayerStore } from "@/stores/player";

const playerStore = usePlayerStore();

/** 唱片封面旋转 */
const discRef = ref<HTMLElement | null>(null);

/** 标题是否需要跑马灯（溢出时自动滚动） */
const titleRef = ref<HTMLElement | null>(null);
const titleOverflow = ref(false);

function checkOverflow() {
  if (titleRef.value) {
    titleOverflow.value = titleRef.value.scrollWidth > titleRef.value.clientWidth;
  }
}

onMounted(() => {
  checkOverflow();
  window.addEventListener("resize", checkOverflow);
});

onUnmounted(() => {
  window.removeEventListener("resize", checkOverflow);
});

const marqueeStyle = computed(() => {
  if (!titleOverflow.value) return {};
  const textLen = playerStore.currentTrack?.title?.length ?? 0;
  return {
    animation: `marquee ${Math.max(4, textLen * 0.15)}s linear infinite`,
  };
});

/** 格式化时长 */
function fmtDuration(sec: number): string {
  if (!isFinite(sec) || sec <= 0) return "--:--";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}
</script>

<template>
  <div class="flex items-center gap-3">
    <!-- 唱片封面 -->
    <div
      ref="discRef"
      class="relative flex-shrink-0 w-12 h-12 rounded-full overflow-hidden
             bg-gradient-to-br from-aurora-indigo via-aurora-violet to-aurora-pink
             shadow-lg shadow-aurora-violet/20"
      :class="{ 'animate-[disc-spin_6s_linear_infinite]': playerStore.isPlaying }"
    >
      <img
        v-if="playerStore.currentTrack?.cover"
        :src="playerStore.currentTrack.cover"
        class="absolute inset-0 w-full h-full object-cover"
        alt="封面"
      />
      <div class="absolute inset-0 flex items-center justify-center">
        <div class="w-2.5 h-2.5 rounded-full bg-bg-deep/80" />
      </div>
    </div>

    <!-- 歌名 + 歌手 -->
    <div class="min-w-0 flex-1">
      <div
        ref="titleRef"
        class="text-sm font-medium truncate text-fg-primary overflow-hidden"
        :style="marqueeStyle"
      >
        <span v-if="titleOverflow" class="inline-block whitespace-nowrap">
          {{ playerStore.currentTrack?.title || "未在播放" }}&nbsp;&nbsp;&nbsp;
          {{ playerStore.currentTrack?.title || "未在播放" }}
        </span>
        <span v-else>{{ playerStore.currentTrack?.title || "未在播放" }}</span>
      </div>
      <div class="text-xs text-fg-muted truncate mt-0.5">
        {{ playerStore.currentTrack?.author || "点击封面打开曲库" }}
        <span v-if="playerStore.currentTrack?.bvid" class="ml-1 text-[10px] text-holo-mint/60">
          {{ playerStore.currentTrack.bvid }}
        </span>
      </div>
    </div>

    <!-- 时长 -->
    <span class="text-[10px] text-fg-muted font-mono flex-shrink-0">
      {{ fmtDuration(playerStore.duration) }}
    </span>
  </div>
</template>
