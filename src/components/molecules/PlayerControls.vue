<script setup lang="ts">
import { ref } from "vue";
import { usePlayerStore } from "@/stores/player";
import type { PlaybackMode } from "@/stores/player";

const playerStore = usePlayerStore();

const modeMenuOpen = ref(false);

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
</script>

<template>
  <div class="flex items-center gap-2">
    <!-- 播放模式 -->
    <div class="relative">
      <button
        data-testid="playback-mode-button"
        class="w-9 h-9 flex items-center justify-center rounded-xl transition-colors hover:bg-white/10"
        :class="playerStore.playbackMode !== 'sequence' ? 'text-holo-mint' : 'text-fg-muted hover:text-white'"
        :title="modeTitle(playerStore.playbackMode)"
        @click="modeMenuOpen = !modeMenuOpen"
      >
        <svg v-if="playerStore.playbackMode === 'shuffle'" class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
          <path d="M10.59 9.17L5.41 4 4 5.41l5.17 5.17 1.42-1.41zM14.5 4l2.04 2.04L4 18.59 5.41 20 17.96 7.46 20 9.5V4h-5.5zm.33 9.41l-1.41 1.41 3.13 3.13L14.5 20H20v-5.5l-2.04 2.04-3.13-3.13z"/>
        </svg>
        <svg v-else-if="playerStore.playbackMode === 'sequence'" class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
          <path d="M4 7h16v2H4V7zm0 4h16v2H4v-2zm0 4h10v2H4v-2z"/>
        </svg>
        <svg v-else class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
          <path d="M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z"/>
        </svg>
        <span
          v-if="playerStore.playbackMode === 'one'"
          class="absolute top-1 right-1 text-[9px] font-mono leading-none text-holo-mint"
        >1</span>
      </button>

      <div
        v-if="modeMenuOpen"
        class="absolute bottom-12 left-1/2 z-30 w-56 -translate-x-1/2 overflow-hidden rounded-2xl
               border border-white/12 bg-slate-950/95 shadow-2xl shadow-black/45 backdrop-blur-xl"
      >
        <button
          v-for="mode in playbackModes"
          :key="mode.id"
          :data-testid="`mode-${mode.id}`"
          class="group flex w-full items-center gap-3 border-b border-white/8 px-4 py-3 text-left last:border-b-0
                 transition-colors hover:bg-white/8"
          :class="playerStore.playbackMode === mode.id ? 'text-holo-mint' : 'text-fg-secondary hover:text-white'"
          @click="selectMode(mode.id)"
        >
          <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-white/7 group-hover:bg-white/12">
            <svg v-if="mode.id === 'shuffle'" class="h-4.5 w-4.5" fill="currentColor" viewBox="0 0 24 24">
              <path d="M10.59 9.17L5.41 4 4 5.41l5.17 5.17 1.42-1.41zM14.5 4l2.04 2.04L4 18.59 5.41 20 17.96 7.46 20 9.5V4h-5.5zm.33 9.41l-1.41 1.41 3.13 3.13L14.5 20H20v-5.5l-2.04 2.04-3.13-3.13z"/>
            </svg>
            <svg v-else-if="mode.id === 'sequence'" class="h-4.5 w-4.5" fill="currentColor" viewBox="0 0 24 24">
              <path d="M4 7h16v2H4V7zm0 4h16v2H4v-2zm0 4h10v2H4v-2z"/>
            </svg>
            <svg v-else class="h-4.5 w-4.5" fill="currentColor" viewBox="0 0 24 24">
              <path d="M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z"/>
            </svg>
          </span>
          <span class="min-w-0">
            <span class="block text-sm font-medium">{{ mode.label }}</span>
            <span class="mt-0.5 block text-xs text-fg-muted">{{ mode.description }}</span>
          </span>
        </button>
        <span
          class="absolute -bottom-1 left-1/2 h-3 w-3 -translate-x-1/2 rotate-45
                 border-b border-r border-white/12 bg-slate-950/95"
        />
      </div>
    </div>

    <!-- 上一首 -->
    <button
      class="w-9 h-9 flex items-center justify-center rounded-xl
             text-fg-secondary hover:text-white hover:bg-white/10 transition-colors"
      :class="{ 'opacity-40 cursor-not-allowed': !playerStore.hasPrev }"
      :disabled="!playerStore.hasPrev"
      title="上一首"
      @click="playerStore.prev()"
    >
      <svg class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
        <path d="M6 6h2v12H6zm3.5 6l8.5 6V6z"/>
      </svg>
    </button>

    <!-- 播放/暂停 -->
    <button
      class="w-11 h-11 flex items-center justify-center rounded-full
             bg-gradient-to-r from-aurora-indigo to-aurora-violet text-white
             shadow-lg shadow-aurora-violet/30
             hover:from-aurora-violet hover:to-aurora-pink transition-all duration-200"
      title="播放/暂停"
      @click="playerStore.togglePlay()"
    >
      <svg v-if="!playerStore.isPlaying" class="w-5 h-5 ml-0.5" fill="currentColor" viewBox="0 0 24 24">
        <path d="M8 5v14l11-7z"/>
      </svg>
      <svg v-else class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
        <path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z"/>
      </svg>
    </button>

    <!-- 下一首 -->
    <button
      class="w-9 h-9 flex items-center justify-center rounded-xl
             text-fg-secondary hover:text-white hover:bg-white/10 transition-colors"
      :class="{ 'opacity-40 cursor-not-allowed': !playerStore.hasNext }"
      :disabled="!playerStore.hasNext"
      title="下一首"
      @click="playerStore.next()"
    >
      <svg class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
        <path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z"/>
      </svg>
    </button>

    <!-- 停止 -->
    <button
      class="w-9 h-9 flex items-center justify-center rounded-xl
             text-fg-muted hover:text-holo-error hover:bg-white/10 transition-colors"
      title="停止"
      @click="playerStore.clearQueue()"
    >
      <svg class="w-4.5 h-4.5" fill="currentColor" viewBox="0 0 24 24">
        <path d="M6 6h12v12H6z"/>
      </svg>
    </button>
  </div>
</template>
