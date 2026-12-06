<script setup lang="ts">
/**
 * 单条弹幕 — CSS 动画从左至右滚动
 *
 * 接收弹幕数据（文本、颜色、字号），
 * 使用 CSS animation + translateX 实现平滑滚动。
 * 动画结束后自动 emit "done" 信号。
 */
import { ref, onMounted } from "vue";
import type { DanmakuItem } from "@/types";

const props = defineProps<{
  item: DanmakuItem;
  /** 所在轨道行号 (0-6) */
  row: number;
  /** 总轨道数 */
  totalRows: number;
}>();

const emit = defineEmits<{
  (e: "done"): void;
}>();

const elRef = ref<HTMLElement | null>(null);

// ── 轨道位置 ──────────────────────────────────────────
const topPercent = 8 + (props.row / props.totalRows) * 70; // 8% ~ 78%

// ── 滚动时长 ──────────────────────────────────────────
const baseDuration = 12; // 秒
const jitter = ((props.item.text.charCodeAt(0) || 0) % 100) / 100 * 1.5;
const duration = baseDuration + jitter;

// ── 字号 ─────────────────────────────────────────────
const fontSizeMap: Record<string, string> = {
  small: "11px",
  normal: "13px",
  large: "16px",
};

// ── 动画结束回调 ─────────────────────────────────────
function onAnimationEnd() {
  emit("done");
}

onMounted(() => {
  elRef.value?.addEventListener("animationend", onAnimationEnd);
});
</script>

<template>
  <span
    ref="elRef"
    class="absolute whitespace-nowrap select-none"
    :style="{
      top: `${topPercent}%`,
      color: item.color || '#ffffff',
      fontSize: fontSizeMap[item.size] || '13px',
      textShadow: '0 1px 3px rgba(0,0,0,0.8), 0 0 4px rgba(0,0,0,0.5)',
      opacity: 0.85,
      fontWeight: item.size === 'large' ? '600' : '400',
      animation: `dm-scroll ${duration}s linear forwards`,
    }"
  >
    {{ item.text }}
  </span>
</template>
