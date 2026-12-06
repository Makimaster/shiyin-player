<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { coverImageUrl } from "@/services/mediaUrl";
import { usePlayerStore } from "@/stores/player";
import { useDanmakuStore } from "@/stores/danmaku";

const player = usePlayerStore();
const danmaku = useDanmakuStore();

const videoRef = ref<HTMLVideoElement | null>(null);

const track = computed(() => player.currentTrack);
const hasBvid = computed(() => Boolean(track.value?.bvid));
const isVideoMode = computed(() => player.stageMode === "video" && hasBvid.value);
const rawCover = computed(() => coverImageUrl(track.value));
const coverFailed = ref(false);
watch(rawCover, () => {
  coverFailed.value = false;
});
const cover = computed(() => (coverFailed.value ? "" : rawCover.value));
const subtitle = computed(() => {
  if (!track.value) return "从左侧曲库挑选曲目，或让 AI 为你推荐";
  return [track.value.author, track.value.album].filter(Boolean).join(" · ") || "未知艺术家";
});
const ambientStyle = computed(() =>
  cover.value ? { backgroundImage: `url(${cover.value})` } : undefined,
);

watch(
  videoRef,
  (el) => {
    player.attachVideoElement(el ?? null);
  },
  { flush: "post" },
);

onUnmounted(() => {
  player.attachVideoElement(null);
});
</script>

<template>
  <div class="now-playing" :class="{ 'video-active': isVideoMode }">
    <!-- 唱片 / MV 分段微胶囊（仅带 bvid 曲目显示） -->
    <nav v-if="hasBvid" class="stage-switch" aria-label="舞台模式">
      <button
        type="button"
        class="switch-btn"
        data-stage-mode="disc"
        :aria-pressed="!isVideoMode"
        @click="player.setStageMode('disc')"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="8" cy="8" r="5.5" />
          <circle cx="8" cy="8" r="1.6" />
        </svg>
        <span>唱片</span>
      </button>
      <button
        type="button"
        class="switch-btn"
        data-stage-mode="video"
        :aria-pressed="isVideoMode"
        @click="player.setStageMode('video')"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="2" y="3.5" width="12" height="9" rx="2" />
          <path d="m6.8 6.3 3.2 1.7-3.2 1.7V6.3Z" fill="currentColor" stroke="none" />
        </svg>
        <span>MV</span>
      </button>
    </nav>

    <!-- MV 影院画框 -->
    <div v-if="isVideoMode" class="video-stage">
      <div class="video-frame">
        <video
          ref="videoRef"
          class="mv-video"
          playsinline
          :poster="cover || undefined"
          @click="player.togglePlay()"
        />

        <!-- 加载态提示 -->
        <div v-if="player.videoLoading" class="video-overlay loading" aria-live="polite">
          <svg class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true">
            <path d="M21 12a9 9 0 1 1-2.64-6.36" />
          </svg>
          <span>正在缓冲视频流…</span>
        </div>

        <!-- 暂停态轻提示（不拦截点击） -->
        <div v-else-if="!player.isPlaying" class="video-overlay paused-hint" aria-hidden="true">
          <span class="play-badge">
            <svg viewBox="0 0 20 20" fill="currentColor">
              <path d="M6.4 4.3a1 1 0 0 1 1.5-.86l8.6 5.7a1 1 0 0 1 0 1.72l-8.6 5.7a1 1 0 0 1-1.5-.86V4.3Z" />
            </svg>
          </span>
        </div>
      </div>
    </div>

    <!-- 唱片/封面艺术舞台 -->
    <div v-else class="art-stage" :class="{ playing: player.isPlaying, idle: !track }">
      <div
        class="ambient-halo"
        :class="{ 'has-cover': Boolean(cover), active: player.isPlaying }"
        :style="ambientStyle"
        aria-hidden="true"
      />

      <div class="art-frame">
        <img v-if="cover" :src="cover" :alt="`${track?.title} 封面`" referrerpolicy="no-referrer" @error="coverFailed = true" />
        <div v-else class="studio-disc" :class="{ spinning: player.isPlaying }" aria-hidden="true">
          <div class="disc-sheen" />
          <div class="disc-ring" />
          <div class="disc-label">
            <span class="disc-spindle" />
          </div>
        </div>
        <div class="frame-glint" aria-hidden="true" />
      </div>
    </div>

    <!-- 曲目标题与状态微标 -->
    <div class="track-caption">
      <h1 :title="track?.title">{{ track?.title ?? '尚未播放' }}</h1>
      <p :title="subtitle">{{ subtitle }}</p>

      <div v-if="track" class="meta-pills">
        <span v-if="track.bvid" class="meta-pill bvid">{{ track.bvid }}</span>
        <span
          v-if="track.bvid && (danmaku.loading || danmaku.hasDanmaku())"
          class="meta-pill danmaku"
          :class="{ ready: !danmaku.loading }"
        >
          <i class="pill-dot" aria-hidden="true" />
          {{ danmaku.loading ? '弹幕加载中' : '弹幕已就绪' }}
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.now-playing {
  position: relative;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: clamp(12px, 2.4vh, 22px);
  padding: 14px 18px clamp(32px, 6.5vh, 52px);
  text-align: center;
}

.now-playing.video-active {
  gap: clamp(10px, 1.8vh, 16px);
  padding-bottom: 14px;
}

/* Top segmented capsule: 唱片 / MV */
.stage-switch {
  position: relative;
  z-index: 20;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: 999px;
  background: rgba(11, 15, 23, 0.8);
  border: 1px solid var(--border-subtle);
  backdrop-filter: blur(14px);
  flex-shrink: 0;
}

.switch-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 24px;
  padding: 0 11px;
  border-radius: 999px;
  border: 1px solid transparent;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-secondary);
  background: transparent;
  transition: color 0.16s var(--ease-out), background-color 0.16s var(--ease-out), border-color 0.16s var(--ease-out);
}

.switch-btn svg {
  width: 12.5px;
  height: 12.5px;
}

.switch-btn:hover {
  color: var(--fg-primary);
}

.switch-btn[aria-pressed="true"] {
  color: var(--accent-bright);
  background: var(--accent-dim);
  border-color: var(--accent-border);
}

/* MV 16:9 cinema frame */
.video-stage {
  position: relative;
  z-index: 2;
  width: min(100%, 720px);
  max-height: min(56vh, 410px);
  flex: 0 1 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 0;
}

.video-frame {
  position: relative;
  width: 100%;
  max-height: 100%;
  aspect-ratio: 16 / 9;
  border-radius: 16px;
  overflow: hidden;
  background: #06080d;
  border: 1px solid rgba(255, 255, 255, 0.12);
  box-shadow:
    0 24px 64px rgba(0, 0, 0, 0.62),
    0 0 42px rgba(74, 212, 180, 0.08);
}

.mv-video {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
  cursor: pointer;
  background: #05070c;
}

.video-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  pointer-events: none;
}

.video-overlay.loading {
  background: rgba(8, 11, 17, 0.56);
  backdrop-filter: blur(4px);
  color: var(--fg-secondary);
  font-size: 12px;
}

.spinner {
  width: 24px;
  height: 24px;
  color: var(--accent);
  animation: spin-slow 0.9s linear infinite;
}

.play-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 48px;
  height: 48px;
  border-radius: 50%;
  background: rgba(12, 16, 24, 0.68);
  border: 1px solid rgba(255, 255, 255, 0.22);
  color: #f4f8fc;
  backdrop-filter: blur(8px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
}

.play-badge svg {
  width: 20px;
  height: 20px;
  margin-left: 2px;
}

/* Disc / Album art stage */
.art-stage {
  position: relative;
  width: min(72%, 34vh, 280px);
  aspect-ratio: 1;
  flex-shrink: 0;
  display: grid;
  place-items: center;
}

.ambient-halo {
  position: absolute;
  inset: -14%;
  border-radius: 36px;
  background:
    radial-gradient(circle at 38% 35%, rgba(74, 212, 180, 0.24), transparent 60%),
    radial-gradient(circle at 68% 68%, rgba(91, 115, 232, 0.22), transparent 64%);
  background-size: cover;
  background-position: center;
  filter: blur(36px) saturate(145%);
  opacity: 0.42;
  transform: scale(0.94);
  transition: opacity 0.6s var(--ease-out), transform 0.6s var(--ease-out);
  pointer-events: none;
}

.ambient-halo.has-cover {
  opacity: 0.46;
}

.ambient-halo.active {
  opacity: 0.68;
  transform: scale(1.03);
}

.art-frame {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 22px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.12);
  background:
    radial-gradient(circle at 25% 20%, rgba(74, 212, 180, 0.14), transparent 52%),
    radial-gradient(circle at 80% 82%, rgba(91, 115, 232, 0.16), transparent 58%),
    #0e131d;
  box-shadow:
    0 24px 60px rgba(0, 0, 0, 0.58),
    0 4px 16px rgba(0, 0, 0, 0.36);
  transition: transform 0.45s var(--ease-out), box-shadow 0.45s var(--ease-out), border-color 0.45s var(--ease-out);
}

.art-stage.playing .art-frame {
  transform: translateY(-2px) scale(1.015);
  border-color: rgba(125, 231, 206, 0.24);
  box-shadow:
    0 28px 68px rgba(0, 0, 0, 0.66),
    0 0 36px rgba(74, 212, 180, 0.12);
}

.art-frame img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.frame-glint {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18);
  background: linear-gradient(150deg, rgba(255, 255, 255, 0.08) 0%, transparent 36%);
  pointer-events: none;
}

/* Precision minimalist studio vinyl art */
.studio-disc {
  position: absolute;
  inset: 10%;
  border-radius: 50%;
  background:
    repeating-radial-gradient(
      circle at center,
      rgba(255, 255, 255, 0.03) 0 1px,
      transparent 1px 4px
    ),
    radial-gradient(circle at 50% 50%, #171e2c 0%, #0d111a 62%, #080b10 100%);
  border: 1px solid rgba(255, 255, 255, 0.09);
  box-shadow:
    0 12px 32px rgba(0, 0, 0, 0.65),
    inset 0 0 22px rgba(0, 0, 0, 0.7);
  display: grid;
  place-items: center;
  animation: disc-spin 18s linear infinite;
  animation-play-state: paused;
}

.studio-disc.spinning {
  animation-play-state: running;
}

.disc-sheen {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  background: conic-gradient(
    from 25deg,
    transparent 0deg,
    rgba(255, 255, 255, 0.07) 42deg,
    transparent 95deg,
    transparent 185deg,
    rgba(74, 212, 180, 0.09) 225deg,
    transparent 275deg
  );
  pointer-events: none;
}

.disc-ring {
  position: absolute;
  inset: 28%;
  border-radius: 50%;
  border: 1px solid rgba(125, 231, 206, 0.22);
}

.disc-label {
  position: relative;
  width: 34%;
  aspect-ratio: 1;
  border-radius: 50%;
  background:
    radial-gradient(circle at 32% 30%, rgba(125, 231, 206, 0.34), rgba(20, 32, 46, 0.92) 72%);
  border: 1px solid rgba(125, 231, 206, 0.36);
  display: grid;
  place-items: center;
  box-shadow: 0 2px 12px rgba(0, 0, 0, 0.45);
}

.disc-spindle {
  width: 24%;
  aspect-ratio: 1;
  border-radius: 50%;
  background: #090c12;
  border: 1.5px solid rgba(255, 255, 255, 0.28);
}

/* Track typography */
.track-caption {
  max-width: min(100%, 480px);
  min-width: 0;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
}

h1 {
  max-width: 100%;
  font-family: var(--font-display);
  font-size: clamp(18px, 2.4vw, 26px);
  font-weight: 600;
  letter-spacing: -0.015em;
  line-height: 1.25;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.video-active h1 {
  font-size: clamp(16px, 2vw, 21px);
}

p {
  max-width: 100%;
  margin-top: 5px;
  font-size: 12.5px;
  color: var(--fg-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meta-pills {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}

.meta-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  padding: 0 9px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 500;
  border: 1px solid var(--border-subtle);
  background: rgba(16, 20, 29, 0.72);
  color: var(--fg-secondary);
}

.meta-pill.bvid {
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
}

.meta-pill.danmaku {
  border-color: rgba(74, 212, 180, 0.24);
  background: rgba(74, 212, 180, 0.1);
  color: var(--accent-soft);
}

.pill-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--color-warning);
  animation: pulse-dot 1.8s ease-in-out infinite;
}

.meta-pill.danmaku.ready .pill-dot {
  background: var(--accent);
  animation: none;
}
</style>
