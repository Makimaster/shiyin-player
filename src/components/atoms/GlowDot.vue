<script setup lang="ts">
const props = withDefaults(defineProps<{
  color?: "primary" | "error" | "amber";
  size?: number;
  pulse?: boolean;
}>(), {
  color: "primary",
  size: 6,
  pulse: true,
});
</script>

<template>
  <span
    class="inline-block shrink-0 rounded-full"
    :class="{
      'animate-[pulse-dot_2.4s_ease-in-out_infinite]': props.pulse,
      'bg-holo-mint shadow-[0_0_8px_rgba(74,212,180,0.55)]': props.color === 'primary',
      'bg-holo-error shadow-[0_0_8px_rgba(240,113,120,0.55)]': props.color === 'error',
      'bg-holo-amber shadow-[0_0_8px_rgba(232,184,90,0.55)]': props.color === 'amber',
    }"
    :style="{ width: `${props.size}px`, height: `${props.size}px` }"
  />
</template>
