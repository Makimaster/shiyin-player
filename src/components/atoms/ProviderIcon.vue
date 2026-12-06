<script setup lang="ts">
import type { AiProvider } from "@/types";

defineProps<{
  id: AiProvider;
}>();
</script>

<template>
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.65"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <template v-if="id === 'deepseek'">
      <path d="M3.5 14.5c1.2-4.6 5.4-7.5 10.2-7.5 2.7 0 4.8 1.2 6.3 3.2-1.8.4-3.1 1.6-3.7 3.3-.9 2.4-3.1 3.8-6 3.8-2.9 0-5.4-1-6.8-2.8Z" />
      <path d="M18.2 7.5c.8-1.5 1.8-2.2 2.8-2.5-.2 1.4-.4 2.5-1.1 3.7" />
      <circle cx="11.4" cy="11.3" r="0.9" fill="currentColor" stroke="none" />
    </template>

    <template v-else-if="id === 'qwen'">
      <path d="M12 3.5 19 7.6v8.8L12 20.5 5 16.4V7.6L12 3.5Z" />
      <path d="M12 7.5 15.8 12 12 16.5 8.2 12 12 7.5Z" />
      <path d="M15.8 12h3.2M12 16.5v4" />
    </template>

    <template v-else-if="id === 'kimi'">
      <path d="M18.2 14.8A7.2 7.2 0 1 1 9.8 5.2a5.7 5.7 0 0 0 8.4 9.6Z" />
      <path d="M16.5 5v3.2M14.9 6.6h3.2" />
    </template>

    <template v-else-if="id === 'zhipu'">
      <rect x="4" y="4" width="16" height="16" rx="3.5" />
      <path d="M8.5 8.5h7l-7 7h7" />
    </template>

    <template v-else-if="id === 'minimax'">
      <path d="M4.5 10v4" />
      <path d="M8.2 7v10" />
      <path d="M12 4.5v15" />
      <path d="M15.8 7v10" />
      <path d="M19.5 10v4" />
    </template>

    <template v-else-if="id === 'volcengine'">
      <path d="M3.5 18.5 10 6l4 7.5 2.5-4 4 9H3.5Z" />
      <path d="M8.1 10.2h3.8" />
    </template>

    <template v-else-if="id === 'siliconflow'">
      <path d="M12 3.5 20.5 12 12 20.5 3.5 12 12 3.5Z" />
      <path d="M8.5 12c1.2-2 2.4-2 3.5 0s2.3 2 3.5 0" />
    </template>

    <template v-else-if="id === 'openai'">
      <circle cx="12" cy="12" r="2.7" />
      <path d="M12 4a3.2 3.2 0 0 1 3.1 4.1l-1.5 2.6" />
      <path d="M18.9 8a3.2 3.2 0 0 1-1.9 4.8l-2.9.2" />
      <path d="M18.9 16a3.2 3.2 0 0 1-5 .7l-1.6-2.5" />
      <path d="M12 20a3.2 3.2 0 0 1-3.1-4.1l1.5-2.6" />
      <path d="M5.1 16a3.2 3.2 0 0 1 1.9-4.8l2.9-.2" />
      <path d="M5.1 8a3.2 3.2 0 0 1 5-.7l1.6 2.5" />
    </template>

    <template v-else-if="id === 'anthropic'">
      <path d="M4.5 18.5 9.8 5.5l5.3 13" />
      <path d="M6.8 14h6" />
      <path d="M14.2 5.5 19.5 18.5" />
    </template>

    <template v-else-if="id === 'gemini'">
      <path d="M12 3.2c.8 4.9 3.9 8 8.8 8.8-4.9.8-8 3.9-8.8 8.8-.8-4.9-3.9-8-8.8-8.8 4.9-.8 8-3.9 8.8-8.8Z" />
    </template>

    <template v-else>
      <path d="M4 7h6M14 7h6" />
      <circle cx="12" cy="7" r="2" />
      <path d="M4 12h10M18 12h2" />
      <circle cx="16" cy="12" r="2" />
      <path d="M4 17h3M11 17h9" />
      <circle cx="9" cy="17" r="2" />
    </template>
  </svg>
</template>
