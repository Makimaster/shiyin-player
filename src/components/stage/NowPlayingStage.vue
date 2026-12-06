<script setup lang="ts">
/**
 * 中央正在播放舞台。
 *
 * WebGL 粒子舞台可能被浏览器/驱动静默降级，这里提供 DOM 兜底：
 * 只要播放器有当前曲目，就稳定显示封面、标题和弹幕状态。
 */
import { computed } from "vue";
import { usePlayerStore } from "@/stores/player";
import { useDanmakuStore } from "@/stores/danmaku";

const playerStore = usePlayerStore();
const danmakuStore = useDanmakuStore();

const track = computed(() => playerStore.currentTrack);

const danmakuText = computed(() => {
  if (!track.value?.bvid) return "本地曲目";
  if (danmakuStore.loading) return "弹幕加载中";
  if (danmakuStore.hasDanmaku()) return "弹幕已就绪";
  return "暂无弹幕";
});
</script>

<template>
  <section
    v-if="track"
    class="now-playing-stage absolute z-20 pointer-events-none"
    style="left: 480px; right: 620px; top: 132px; bottom: 188px"
    aria-label="正在播放"
  >
    <div class="h-full min-h-[320px] flex flex-col items-center justify-center text-center">
      <div class="relative w-[min(32vw,360px)] aspect-square max-w-[360px] min-w-[220px]">
        <div
          class="absolute inset-0 rounded-full blur-3xl opacity-40"
          :style="{ background: track.cover ? `url(${track.cover}) center / cover` : 'linear-gradient(135deg, #6366f1, #ec4899, #22d3ee)' }"
        />
        <div class="relative h-full w-full rounded-[28px] overflow-hidden border border-white/15 bg-white/5 shadow-2xl shadow-aurora-violet/20">
          <img
            v-if="track.cover"
            :src="track.cover"
            alt=""
            class="h-full w-full object-cover"
          />
          <div
            v-else
            class="h-full w-full flex items-center justify-center bg-gradient-to-br from-aurora-indigo/40 via-aurora-violet/40 to-aurora-cyan/30"
          >
            <span class="font-display text-5xl font-bold tracking-wider text-white/80">SHIYIN</span>
          </div>
        </div>
      </div>

      <div class="mt-6 max-w-[520px]">
        <div class="text-xl font-display font-semibold text-fg-primary truncate">
          {{ track.title }}
        </div>
        <div class="mt-2 text-xs text-fg-muted truncate">
          {{ track.author }}
          <span v-if="track.bvid" class="ml-2 text-holo-mint/70">{{ track.bvid }}</span>
        </div>
        <div class="mt-4 inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/5 px-3 py-1 text-[11px] text-fg-muted">
          <span class="h-1.5 w-1.5 rounded-full bg-holo-mint shadow-[0_0_10px_var(--color-holo-mint)]" />
          {{ danmakuText }}
        </div>
      </div>
    </div>
  </section>
</template>
