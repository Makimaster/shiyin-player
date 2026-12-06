<script setup lang="ts">
const props = withDefaults(defineProps<{
  color?: "primary" | "error" | "amber";
  size?: number;
}>(), {
  color: "primary",
  size: 8,
});
</script>

<template>
  <span
    class="inline-block rounded-full animate-[pulse-dot_2.4s_ease-in-out_infinite]"
    :class="{
      'bg-holo-mint shadow-[0_0_6px_rgba(111,238,225,0.6)]': props.color === 'primary',
      'bg-holo-error shadow-[0_0_6px_rgba(255,107,107,0.6)]': props.color === 'error',
      'bg-holo-amber shadow-[0_0_6px_rgba(255,217,61,0.6)]': props.color === 'amber',
    }"
    :style="{ width: `${props.size}px`, height: `${props.size}px` }"
  />
</template>
