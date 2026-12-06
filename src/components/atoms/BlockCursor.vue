<script setup lang="ts">
/**
 * 终端块光标 — atom
 *
 * 一个闪烁的实心块，模拟终端光标效果。
 * 每 530ms 切换可见/不可见。
 */
import { ref, onMounted, onUnmounted } from "vue";

const visible = ref(true);
let timer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  timer = setInterval(() => {
    visible.value = !visible.value;
  }, 530);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});
</script>

<template>
  <span
    class="inline-block select-none pointer-events-none"
    :class="{ 'opacity-100': visible, 'opacity-0': !visible }"
    style="width: 0.6em; height: 1.1em; background: var(--color-holo-mint); vertical-align: text-bottom"
    aria-hidden="true"
  />
</template>
