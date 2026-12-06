<script setup lang="ts">
import { useSystemStore } from "@/stores/system";
import TrackInfo from "@/components/molecules/TrackInfo.vue";
import PlayerControls from "@/components/molecules/PlayerControls.vue";
import SeekBar from "@/components/molecules/SeekBar.vue";
import VolumeKnob from "@/components/molecules/VolumeKnob.vue";

const systemStore = useSystemStore();
</script>

<template>
  <div
    class="glass-bar mx-auto max-w-[960px] flex flex-col gap-2 px-4 py-2.5
           rounded-xl select-none"
  >
    <!-- 上排：曲目信息 + 控制按钮 + 音量 + 弹幕开关 -->
    <div class="flex items-center gap-3">
      <TrackInfo class="flex-1 min-w-0" />
      <PlayerControls />
      <div class="hidden sm:block w-px h-6 bg-white/10" />
      <VolumeKnob class="hidden md:flex" />
      <!-- 弹幕开关 -->
      <button
        class="hidden sm:flex w-6 h-6 items-center justify-center rounded
               text-[10px] font-display font-bold transition-colors"
        :class="systemStore.danmakuEnabled ? 'text-holo-mint' : 'text-fg-muted'"
        title="弹幕开关"
        @click="systemStore.danmakuEnabled = !systemStore.danmakuEnabled"
      >弹</button>
    </div>

    <!-- 下排：进度条 -->
    <SeekBar />
  </div>
</template>
