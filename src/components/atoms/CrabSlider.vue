<script setup lang="ts">
/**
 * 全息螃蟹滑块 — atom
 *
 * 一个带有全息发光滤镜的像素螃蟹 SVG 图标。
 * 用 props 控制是否处于播放态（播放时发光增强）。
 */
defineProps<{
  /** 是否播放中（控制全息发光强度） */
  playing?: boolean;
}>();

withDefaults(defineProps<{
  playing?: boolean;
}>(), {
  playing: false,
});
</script>

<template>
  <div
    class="transition-all duration-300 pointer-events-none"
    :class="playing ? 'hologram-crab playing' : 'hologram-crab'"
  >
    <svg class="w-4 h-4" viewBox="0 0 16 16" fill="currentColor">
      <!-- 蟹钳（左） -->
      <rect x="2" y="3" width="3" height="2" rx="0.5" />
      <!-- 蟹钳（右） -->
      <rect x="11" y="3" width="3" height="2" rx="0.5" />
      <!-- 身体 -->
      <rect x="1" y="6" width="14" height="3" rx="1" />
      <!-- 蟹腿（左） -->
      <rect x="4" y="9" width="2" height="3" rx="0.5" />
      <!-- 蟹腿（右） -->
      <rect x="10" y="9" width="2" height="3" rx="0.5" />
      <!-- 眼睛之间的分界 -->
      <rect x="7" y="5" width="2" height="1" rx="0.5" />
    </svg>
  </div>
</template>
