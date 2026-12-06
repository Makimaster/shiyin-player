<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import GlowDot from "@/components/atoms/GlowDot.vue";

const time = ref("--:--");
const seconds = ref("00");
const tick = ref(false);
const dateLabel = ref("---");

let timer: ReturnType<typeof setInterval> | null = null;

function update() {
  const now = new Date();
  const h = now.getHours().toString().padStart(2, "0");
  const m = now.getMinutes().toString().padStart(2, "0");
  const s = now.getSeconds();
  time.value = `${h}:${m}`;
  seconds.value = s.toString().padStart(2, "0");
  tick.value = s % 2 === 0;

  const year = now.getFullYear();
  const month = now.getMonth() + 1;
  const day = now.getDate();
  const weekday = now.toLocaleDateString("zh-CN", { weekday: "short" });
  dateLabel.value = `${year}年${month}月${day}日 · ${weekday}`;
}

update();

onMounted(() => {
  timer = setInterval(update, 1000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});
</script>

<template>
  <div class="pixel-clock glass-panel select-none" aria-label="实时时钟">
    <div class="clock-head">
      <div class="head-left">
        <GlowDot color="primary" :size="5" />
        <span class="head-tag">LIVE FEED</span>
      </div>
      <span class="head-sync">SYNC</span>
    </div>

    <div class="clock-main">
      <span class="clock-hm" data-clock-time>{{ time }}</span>
      <span class="clock-colon" :class="{ dim: tick }" aria-hidden="true">:</span>
      <span class="clock-sec tabular-nums">{{ seconds }}</span>
    </div>

    <div class="clock-date">{{ dateLabel }}</div>
  </div>
</template>

<style scoped>
.pixel-clock {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  min-height: 96px;
  padding: 9px 12px 10px;
  border-radius: 12px;
  flex-shrink: 0;
  background:
    radial-gradient(ellipse 85% 70% at 50% 42%, rgba(74, 212, 180, 0.085), transparent 72%),
    linear-gradient(180deg, rgba(20, 26, 38, 0.84) 0%, rgba(13, 17, 25, 0.84) 100%);
  border: 1px solid rgba(111, 238, 225, 0.16);
}

.clock-head {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.head-left {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.head-tag,
.head-sync {
  font-family: var(--font-mono);
  font-size: 9px;
  letter-spacing: 0.16em;
  text-transform: uppercase;
}

.head-tag {
  color: rgba(125, 231, 206, 0.72);
}

.head-sync {
  color: rgba(157, 168, 188, 0.52);
}

.clock-main {
  display: inline-flex;
  align-items: baseline;
  justify-content: center;
  gap: 2px;
  line-height: 1;
  padding: 2px 0;
}

.clock-hm {
  font-family: var(--font-pixel);
  font-size: 22px;
  letter-spacing: 0.04em;
  color: #6feee1;
  text-shadow:
    0 0 10px rgba(111, 238, 225, 0.42),
    0 0 22px rgba(74, 212, 180, 0.18);
}

.clock-colon {
  font-family: var(--font-pixel);
  font-size: 13px;
  color: rgba(111, 238, 225, 0.65);
  transition: opacity 0.2s ease;
}

.clock-colon.dim {
  opacity: 0.24;
}

.clock-sec {
  font-family: var(--font-mono);
  font-size: 12.5px;
  font-weight: 600;
  color: rgba(125, 231, 206, 0.74);
  margin-left: 1px;
}

.clock-date {
  font-size: 10.5px;
  color: var(--fg-secondary);
  letter-spacing: 0.04em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 100%;
}
</style>
