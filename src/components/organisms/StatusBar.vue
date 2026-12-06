<script setup lang="ts">
import GlowDot from "@/components/atoms/GlowDot.vue";
</script>

<template>
  <footer class="glass-bar flex items-center justify-between px-4 text-[10px] font-mono text-fg-muted select-none">
    <div class="flex items-center gap-3">
      <span class="flex items-center gap-1.5">
        <GlowDot color="primary" :size="5" />
        <span class="text-holo-mint/70">SYS_ONLINE</span>
      </span>
      <span class="opacity-40">|</span>
      <span>MEM: --</span>
      <span class="opacity-40">|</span>
      <span>CPU: --</span>
    </div>
    <div class="flex items-center gap-3">
      <span>v0.1.0-alpha</span>
      <span class="opacity-40">|</span>
      <span class="text-holo-mint/50">STREAM: ACTIVE</span>
    </div>
  </footer>
</template>
