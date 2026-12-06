<script setup lang="ts">
import { ref, computed, nextTick } from "vue";

const props = withDefaults(defineProps<{
  disabled?: boolean;
  busy?: boolean;
  placeholder?: string;
}>(), {
  disabled: false,
  busy: false,
  placeholder: "输入消息… (Enter 发送, Shift+Enter 换行)",
});

const emit = defineEmits<{
  (e: "submit", text: string): void;
  (e: "cancel"): void;
}>();

const text = ref("");
const textareaRef = ref<HTMLTextAreaElement | null>(null);
const isEmpty = computed(() => !text.value.trim());

function autoResize() {
  nextTick(() => {
    const el = textareaRef.value;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = Math.min(el.scrollHeight, 136) + "px";
  });
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    submit();
  }
}

function submit() {
  const content = text.value.trim();
  if (!content || props.disabled || props.busy) return;
  emit("submit", content);
  text.value = "";
  nextTick(autoResize);
}

function focus() {
  textareaRef.value?.focus();
}

defineExpose({ focus });
</script>

<template>
  <div class="cmd-box glass-input" @click="focus">
    <textarea
      ref="textareaRef"
      v-model="text"
      class="cmd-textarea thin-scroll"
      :class="{ 'is-disabled': disabled }"
      :disabled="disabled || busy"
      :placeholder="placeholder"
      rows="1"
      style="caret-color: var(--accent)"
      @input="autoResize"
      @keydown="onKeydown"
    />

    <div class="cmd-actions">
      <button
        v-if="busy"
        type="button"
        class="action-btn stop"
        title="停止生成"
        aria-label="停止生成"
        @click.stop="emit('cancel')"
      >
        <svg viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
          <rect x="4" y="4" width="8" height="8" rx="1.6" />
        </svg>
      </button>

      <button
        v-else
        type="button"
        class="action-btn send"
        :class="{ ready: !isEmpty && !disabled }"
        :disabled="isEmpty || disabled"
        title="发送"
        aria-label="发送消息"
        @click.stop="submit"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M8 12.5V3.5M4.5 7 8 3.5 11.5 7" />
        </svg>
      </button>
    </div>
  </div>
</template>

<style scoped>
.cmd-box {
  display: flex;
  align-items: flex-end;
  gap: 8px;
  padding: 6px 6px 6px 11px;
  border-radius: 11px;
  cursor: text;
}

.cmd-textarea {
  flex: 1;
  min-width: 0;
  min-height: 26px;
  background: transparent;
  border: 0;
  outline: none;
  resize: none;
  padding: 3px 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--fg-primary);
}

.cmd-textarea::placeholder {
  color: var(--fg-muted);
}

.cmd-textarea.is-disabled {
  opacity: 0.5;
}

.cmd-actions {
  display: flex;
  align-items: center;
  flex-shrink: 0;
}

.action-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  transition: background-color 0.15s var(--ease-out), color 0.15s var(--ease-out), transform 0.12s var(--ease-out);
}

.action-btn svg {
  width: 14px;
  height: 14px;
}

.action-btn.send {
  color: var(--fg-muted);
  background: rgba(255, 255, 255, 0.05);
}

.action-btn.send.ready {
  color: var(--accent-fg);
  background: var(--accent);
  box-shadow: 0 2px 10px rgba(74, 212, 180, 0.28);
}

.action-btn.send.ready:hover {
  background: var(--accent-soft);
}

.action-btn.stop {
  color: var(--color-danger);
  background: var(--color-danger-dim);
  border: 1px solid rgba(240, 113, 120, 0.3);
}

.action-btn.stop:hover {
  background: rgba(240, 113, 120, 0.24);
}
</style>
