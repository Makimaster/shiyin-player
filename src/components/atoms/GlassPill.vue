<script setup lang="ts">
defineProps<{
  label?: string;
  variant?: "neutral" | "primary" | "ok" | "warn" | "err";
}>();

withDefaults(defineProps<{
  label?: string;
  variant?: "neutral" | "primary" | "ok" | "warn" | "err";
}>(), {
  label: "",
  variant: "neutral",
});
</script>

<template>
  <span
    class="inline-flex items-center px-2 py-0.5 rounded-full text-[10px] font-display uppercase tracking-wider
           border transition-colors"
    :class="{
      'bg-white/5 border-white/10 text-fg-muted': variant === 'neutral',
      'bg-aurora-violet/15 border-aurora-violet/30 text-aurora-violet': variant === 'primary',
      'bg-green-500/10 border-green-500/30 text-green-400': variant === 'ok',
      'bg-amber-500/10 border-amber-500/30 text-amber-400': variant === 'warn',
      'bg-red-500/10 border-red-500/30 text-red-400': variant === 'err',
    }"
  >
    <slot>{{ label }}</slot>
  </span>
</template>
