<script setup lang="ts">
/**
 * 终端风格命令输入框
 *
 * ▸ 提示符 + 原生光标 + 自适应高度
 * Enter 提交，Shift+Enter 换行
 * busy 时显示取消按钮而非发送按钮
 */
import { ref, computed, nextTick } from "vue";

const props = withDefaults(defineProps<{
  /** 是否禁用输入 */
  disabled?: boolean;
  /** 是否正在等待 AI 响应 */
  busy?: boolean;
  /** 占位文本 */
  placeholder?: string;
}>(), {
  disabled: false,
  busy: false,
  placeholder: "输入消息... (Enter 发送, Shift+Enter 换行)",
});

const emit = defineEmits<{
  (e: "submit", text: string): void;
  (e: "cancel"): void;
}>();

const text = ref("");
const textareaRef = ref<HTMLTextAreaElement | null>(null);

/** 是否为空 */
const isEmpty = computed(() => !text.value.trim());

/** 自动调整高度 */
function autoResize() {
  nextTick(() => {
    const el = textareaRef.value;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = Math.min(el.scrollHeight, 160) + "px";
  });
}

/** 处理键盘事件 */
function onKeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    submit();
  }
}

/** 提交消息 */
function submit() {
  const content = text.value.trim();
  if (!content || props.disabled) return;
  emit("submit", content);
  text.value = "";
  nextTick(autoResize);
}

/** 聚焦输入框 */
function focus() {
  textareaRef.value?.focus();
}

defineExpose({ focus });
</script>

<template>
  <div
    class="flex items-end gap-2 glass-input cursor-text"
    @click="focus"
  >
    <!-- ▸ 提示符 -->
    <span class="text-holo-mint font-mono text-sm flex-shrink-0 pb-1.5 select-none">▸</span>

    <!-- 输入区域 -->
    <div class="flex-1 relative min-h-[28px]">
      <textarea
        ref="textareaRef"
        v-model="text"
        class="w-full bg-transparent text-sm text-fg-primary outline-none
               placeholder:text-fg-muted/50 resize-none py-1.5 leading-relaxed
               block"
        :class="{ 'opacity-50': disabled }"
        :disabled="disabled || busy"
        :placeholder="placeholder"
        rows="1"
        style="caret-color: var(--color-holo-mint)"
        @input="autoResize"
        @keydown="onKeydown"
      />
    </div>

    <!-- 操作按钮 -->
    <div class="flex items-center gap-1 pb-1 flex-shrink-0">
      <!-- 取消按钮（busy 时） -->
      <button
        v-if="busy"
        class="w-8 h-8 flex items-center justify-center rounded-lg
               text-holo-error hover:bg-white/10 transition-colors"
        title="停止"
        @click.stop="emit('cancel')"
      >
        <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
          <path d="M6 6h12v12H6z"/>
        </svg>
      </button>

      <!-- 发送按钮 -->
      <button
        v-else
        class="w-8 h-8 flex items-center justify-center rounded-lg
               transition-all"
        :class="isEmpty
          ? 'text-fg-muted/40 cursor-default'
          : 'bg-gradient-to-r from-aurora-indigo to-aurora-violet text-white shadow-lg shadow-aurora-violet/30 hover:from-aurora-violet hover:to-aurora-pink'"
        :disabled="isEmpty"
        @click.stop="submit"
      >
        <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
          <path d="M2.01 21L23 12 2.01 3 2 10l15 2-15 2z"/>
        </svg>
      </button>
    </div>
  </div>
</template>
