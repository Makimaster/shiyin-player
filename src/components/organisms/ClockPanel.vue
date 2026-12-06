<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import GlowDot from "@/components/atoms/GlowDot.vue";

/** 当前时间 */
const time = ref("--:--");
const seconds = ref(0);
const dayName = ref("---");
const dateStr = ref("---");

let timer: ReturnType<typeof setInterval> | null = null;

function update() {
  const now = new Date();
  const h = now.getHours().toString().padStart(2, "0");
  const m = now.getMinutes().toString().padStart(2, "0");
  time.value = `${h}:${m}`;
  seconds.value = now.getSeconds();

  dayName.value = now.toLocaleDateString("zh-CN", { weekday: "long" });
  dateStr.value = now.toLocaleDateString("zh-CN", {
    year: "numeric",
    month: "long",
    day: "numeric",
  });
}

onMounted(() => {
  update();
  timer = setInterval(update, 1000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});
</script>

<template>
  <div class="hologram-clock flex flex-col items-center gap-1 select-none">
    <!-- 头部标签 -->
    <div class="flex items-center gap-2 self-stretch justify-between">
      <div class="flex items-center gap-1.5">
        <GlowDot color="primary" :size="5" />
        <span class="text-[8px] font-display uppercase tracking-[0.2em] text-holo-mint/60">
          实时时钟
        </span>
      </div>
      <span class="text-[7px] font-mono text-holo-mint/40">同步</span>
    </div>

    <!-- 时间显示 -->
    <div class="flex items-baseline gap-0.5">
      <span class="text-[28px] font-pixel text-holo-glow tracking-wider">{{ time }}</span>
      <span
        class="text-[14px] font-pixel text-holo-mint/40"
        :class="{ 'opacity-0': seconds % 2 === 0 }"
      >:</span>
      <span class="text-[14px] font-pixel text-holo-mint/60">
        {{ seconds.toString().padStart(2, "0") }}
      </span>
    </div>

    <!-- 日期 -->
    <div class="text-center">
      <div class="text-[9px] font-display text-holo-mint/50 uppercase tracking-wider">
        {{ dayName }}
      </div>
      <div class="text-[9px] text-fg-secondary/60 mt-0.5">
        {{ dateStr }}
      </div>
    </div>
  </div>
</template>
