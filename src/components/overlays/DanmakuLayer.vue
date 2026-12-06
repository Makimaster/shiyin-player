<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import { useDanmakuStore } from "@/stores/danmaku";
import type { DanmakuItem } from "@/types";

interface ActiveBullet {
  id: string;
  text: string;
  color: string;
  fontSize: string;
  top: string;
  durationSec: number;
  emittedAt: number;
}

const LANE_COUNT = 9;
const MAX_ACTIVE = 45;
const SEEK_THRESHOLD_SEC = 1.5;

const player = usePlayerStore();
const system = useSystemStore();
const danmaku = useDanmakuStore();

const activeBullets = ref<ActiveBullet[]>([]);
const hidden = ref(typeof document !== "undefined" ? document.hidden : false);

let cursor = 0;
let lastProgress = 0;
let generation = 0;
const laneFreeAt = new Array<number>(LANE_COUNT).fill(-Infinity);

const isPaused = computed(() => !player.isPlaying || hidden.value || system.lowPowerMode);
const canEmit = computed(
  () =>
    system.danmakuEnabled &&
    player.isPlaying &&
    !hidden.value &&
    !system.lowPowerMode &&
    danmaku.hasDanmaku(),
);

function findStartIndex(items: DanmakuItem[], targetTime: number) {
  let left = 0;
  let right = items.length;
  while (left < right) {
    const mid = (left + right) >>> 1;
    if (items[mid].time < targetTime) left = mid + 1;
    else right = mid;
  }
  return left;
}

function pickLane(now: number, textLen: number) {
  let bestLane = 0;
  let earliest = laneFreeAt[0];
  for (let i = 0; i < LANE_COUNT; i++) {
    if (laneFreeAt[i] <= now) {
      bestLane = i;
      break;
    }
    if (laneFreeAt[i] < earliest) {
      earliest = laneFreeAt[i];
      bestLane = i;
    }
  }
  const reserveSec = Math.max(1.5, Math.min(4.2, textLen * 0.14 + 1.1));
  laneFreeAt[bestLane] = Math.max(now, laneFreeAt[bestLane]) + reserveSec;
  return bestLane;
}

function resetStream(now: number, windowBack = 0.5) {
  generation++;
  activeBullets.value = [];
  laneFreeAt.fill(-Infinity);
  lastProgress = now;
  const items = danmaku.items;
  cursor = items.length ? findStartIndex(items, Math.max(0, now - windowBack)) : 0;
}

function emitAt(now: number) {
  if (!system.danmakuEnabled) {
    if (activeBullets.value.length) activeBullets.value = [];
    return;
  }

  // Seek 或重播跳变：清空屏幕上已有弹幕并定位到新时间点
  if (Math.abs(now - lastProgress) > SEEK_THRESHOLD_SEC) {
    resetStream(now, 0.4);
  }
  lastProgress = now;

  // 兜底清理已超出飞行周期的弹幕（避免后台或无动画环境滞留）
  if (activeBullets.value.length) {
    const alive = activeBullets.value.filter((b) => now - b.emittedAt <= b.durationSec + 1.5);
    if (alive.length !== activeBullets.value.length) activeBullets.value = alive;
  }

  if (!canEmit.value) return;

  const items = danmaku.items;
  const batch: ActiveBullet[] = [];

  while (cursor < items.length && items[cursor].time <= now) {
    const idx = cursor++;
    const item = items[idx];
    // 跳过太久之前的积压弹幕，避免突然刷屏
    if (now - item.time > SEEK_THRESHOLD_SEC) continue;
    if (activeBullets.value.length + batch.length >= MAX_ACTIVE) continue;

    const lane = pickLane(now, item.text.length);
    const durationSec = Number((8.4 + Math.min(2.6, item.text.length * 0.045)).toFixed(2));
    batch.push({
      id: `${generation}-${idx}`,
      text: item.text,
      color: item.color || "#ffffff",
      fontSize: item.size === "large" ? "17px" : item.size === "small" ? "11.5px" : "13.5px",
      top: `${7 + lane * 9.2}%`,
      durationSec,
      emittedAt: now,
    });
  }

  if (batch.length) {
    activeBullets.value = [...activeBullets.value, ...batch];
  }
}

function removeBullet(id: string) {
  activeBullets.value = activeBullets.value.filter((item) => item.id !== id);
}

function onVisibilityChange() {
  hidden.value = document.hidden;
  if (!hidden.value && canEmit.value) {
    emitAt(player.progress);
  }
}

watch(
  [() => player.currentTrack?.id, () => system.danmakuEnabled, () => danmaku.items],
  () => {
    resetStream(player.progress);
    if (canEmit.value) emitAt(player.progress);
  },
  { immediate: true },
);

watch(
  () => player.progress,
  (now) => emitAt(now),
);

watch(
  () => player.isPlaying,
  (playing) => {
    if (playing && canEmit.value) emitAt(player.progress);
  },
);

watch(
  () => system.lowPowerMode,
  (lowPower) => {
    if (lowPower) {
      activeBullets.value = [];
    } else if (canEmit.value) {
      resetStream(player.progress, 0.4);
      emitAt(player.progress);
    }
  },
);

onMounted(() => {
  document.addEventListener("visibilitychange", onVisibilityChange);
});

onUnmounted(() => {
  document.removeEventListener("visibilitychange", onVisibilityChange);
});
</script>

<template>
  <div
    v-if="system.danmakuEnabled && !system.lowPowerMode && activeBullets.length"
    class="danmaku-layer"
    :class="{ paused: isPaused }"
    aria-hidden="true"
  >
    <span
      v-for="bullet in activeBullets"
      :key="bullet.id"
      class="bullet"
      :style="{
        top: bullet.top,
        color: bullet.color,
        fontSize: bullet.fontSize,
        '--dm-dur': `${bullet.durationSec}s`,
      }"
      @animationend="removeBullet(bullet.id)"
    >
      {{ bullet.text }}
    </span>
  </div>
</template>

<style scoped>
.danmaku-layer {
  position: absolute;
  inset: 0;
  z-index: 15;
  pointer-events: none;
  overflow: hidden;
  container-type: inline-size;
}

.bullet {
  position: absolute;
  left: 100%;
  white-space: nowrap;
  font-weight: 550;
  line-height: 1.25;
  letter-spacing: 0.01em;
  text-shadow:
    0 1px 3px rgba(0, 0, 0, 0.92),
    0 0 8px rgba(0, 0, 0, 0.65);
  will-change: transform;
  animation: dm-fly var(--dm-dur, 8.5s) linear forwards;
}

.danmaku-layer.paused .bullet {
  animation-play-state: paused;
}

@keyframes dm-fly {
  from {
    transform: translate3d(0, 0, 0);
  }
  to {
    transform: translate3d(calc(-100% - 100cqw), 0, 0);
  }
}
</style>
