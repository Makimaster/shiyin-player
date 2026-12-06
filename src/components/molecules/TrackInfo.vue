<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from "vue";
import { coverImageUrl } from "@/services/mediaUrl";
import { usePlayerStore } from "@/stores/player";

const playerStore = usePlayerStore();
const rawCover = computed(() => coverImageUrl(playerStore.currentTrack));
const coverFailed = ref(false);
watch(rawCover, () => {
  coverFailed.value = false;
});
const cover = computed(() => (coverFailed.value ? "" : rawCover.value));

const titleRef = ref<HTMLElement | null>(null);
const textRef = ref<HTMLElement | null>(null);
const titleOverflow = ref(false);

function checkOverflow() {
  if (titleRef.value && textRef.value) {
    titleOverflow.value = textRef.value.offsetWidth > titleRef.value.clientWidth;
  }
}

watch(() => playerStore.currentTrack?.title, () => { void nextTick(checkOverflow); });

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
    animation: `marquee ${Math.max(5, textLen * 0.22)}s linear infinite`,
  };
});
</script>

<template>
  <div class="track-info">
    <div class="thumb" :class="{ playing: playerStore.isPlaying }">
      <img v-if="cover" :src="cover" alt="封面" referrerpolicy="no-referrer" @error="coverFailed = true" />
      <div v-else class="thumb-placeholder" aria-hidden="true">
        <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M8 14.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm0 0V5.5l8-1.5v8.5" />
          <circle cx="14" cy="12.5" r="2" />
        </svg>
      </div>
    </div>

    <div class="meta">
      <div ref="titleRef" class="title-wrap">
        <span class="title-track" :style="marqueeStyle">
          <span ref="textRef">{{ playerStore.currentTrack?.title || "未在播放" }}</span>
          <span v-if="titleOverflow" aria-hidden="true">&nbsp;&nbsp;&nbsp;{{ playerStore.currentTrack?.title }}</span>
        </span>
      </div>
      <div class="sub-line">
        <span class="author">{{ playerStore.currentTrack?.author || "从曲库选择曲目" }}</span>
        <span v-if="playerStore.currentTrack?.bvid" class="bvid-tag">
          {{ playerStore.currentTrack.bvid }}
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.track-info {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.thumb {
  position: relative;
  width: 38px;
  height: 38px;
  flex-shrink: 0;
  border-radius: 9px;
  overflow: hidden;
  background: linear-gradient(145deg, #1b2232 0%, #10141f 100%);
  border: 1px solid var(--border-default);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.35);
  transition: border-color 0.25s var(--ease-out), box-shadow 0.25s var(--ease-out);
}

.thumb.playing {
  border-color: var(--accent-border);
  box-shadow: 0 4px 14px rgba(74, 212, 180, 0.18);
}

.thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.thumb-placeholder {
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
  color: var(--fg-muted);
}

.thumb-placeholder svg {
  width: 17px;
  height: 17px;
}

.meta {
  min-width: 0;
  flex: 1;
}

.title-wrap {
  font-size: 13px;
  font-weight: 550;
  line-height: 1.3;
  color: var(--fg-primary);
  overflow: hidden;
  white-space: nowrap;
}

.title-track {
  display: inline-flex;
  white-space: nowrap;
}

.sub-line {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 2px;
  min-width: 0;
}

.author {
  font-size: 11.5px;
  color: var(--fg-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bvid-tag {
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--accent-soft);
  padding: 0 5px;
  border-radius: 4px;
  background: var(--accent-dim);
}
</style>
