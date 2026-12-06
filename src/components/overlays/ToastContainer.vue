<script setup lang="ts">
/**
 * Toast 通知容器 — z-50 覆盖层
 *
 * 玻璃拟态通知气泡，四种类型（成功/错误/警告/信息），
 * 从右上角滑入，带自动关闭倒计时。
 */
import { useToastStore } from "@/stores/toast";

const toastStore = useToastStore();

/** 类型→样式映射 */
const typeStyles: Record<string, string> = {
  success: "border-holo-mint/30 bg-holo-mint/10 text-holo-mint",
  error: "border-holo-error/30 bg-holo-error/10 text-holo-error",
  warning: "border-amber-400/30 bg-amber-400/10 text-amber-400",
  info: "border-aurora-indigo/30 bg-aurora-indigo/10 text-aurora-indigo",
};

/** 类型→图标 */
const typeIcons: Record<string, string> = {
  success: "✓",
  error: "✕",
  warning: "!",
  info: "ℹ",
};
</script>

<template>
  <div class="fixed top-16 right-4 z-50 flex flex-col gap-2 pointer-events-none max-w-[360px]">
    <TransitionGroup name="toast">
      <div
        v-for="toast in toastStore.toasts"
        :key="toast.id"
        class="pointer-events-auto glass-panel-strong px-4 py-2.5 shadow-xl
               border flex items-start gap-2.5 text-sm cursor-pointer
               animate-[slide-in-right_0.3s_ease-out]"
        :class="typeStyles[toast.type]"
        @click="toastStore.remove(toast.id)"
      >
        <!-- 图标 -->
        <span class="font-mono text-base leading-none mt-0.5 flex-shrink-0">
          {{ typeIcons[toast.type] }}
        </span>

        <!-- 消息内容 -->
        <span class="flex-1 break-words text-xs leading-relaxed">
          {{ toast.message }}
        </span>

        <!-- 关闭按钮 -->
        <button
          class="flex-shrink-0 opacity-50 hover:opacity-100 text-xs leading-none"
          @click.stop="toastStore.remove(toast.id)"
        >
          ✕
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.toast-enter-active,
.toast-leave-active {
  transition: all 0.3s ease;
}
.toast-enter-from {
  opacity: 0;
  transform: translateX(100px);
}
.toast-leave-to {
  opacity: 0;
  transform: translateX(100px);
}

@keyframes slide-in-right {
  from {
    opacity: 0;
    transform: translateX(80px);
  }
  to {
    opacity: 1;
    transform: translateX(0);
  }
}
</style>
