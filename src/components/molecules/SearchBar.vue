<script setup lang="ts">
import { ref } from "vue";

const emit = defineEmits<{
  (e: "search", query: string): void;
  (e: "clear"): void;
}>();

const query = ref("");
const inputRef = ref<HTMLInputElement | null>(null);

function onSubmit() {
  emit("search", query.value.trim());
}

function onClear() {
  query.value = "";
  emit("clear");
  inputRef.value?.focus();
}

function focus() {
  inputRef.value?.focus();
}

defineExpose({ focus });
</script>

<template>
  <div class="flex items-center gap-2 glass-input" @click="focus">
    <!-- 搜索图标 -->
    <svg class="w-4 h-4 text-fg-muted flex-shrink-0" fill="currentColor" viewBox="0 0 24 24">
      <path d="M15.5 14h-.79l-.28-.27C15.41 12.59 16 11.11 16 9.5 16 5.91 13.09 3 9.5 3S3 5.91 3 9.5 5.91 16 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/>
    </svg>

    <!-- 输入框 -->
    <input
      ref="inputRef"
      v-model="query"
      class="flex-1 bg-transparent text-sm text-fg-primary outline-none
             placeholder:text-fg-muted min-w-0"
      :placeholder="'搜索曲库...'"
      @keyup.enter="onSubmit"
    />

    <!-- 清除按钮 -->
    <button
      v-if="query"
      class="text-fg-muted hover:text-white flex-shrink-0 text-sm"
      @click.stop="onClear"
    >
      ✕
    </button>
  </div>
</template>
