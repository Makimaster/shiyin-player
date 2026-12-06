<script setup lang="ts">
import { useToastStore } from "@/stores/toast";

const toastStore = useToastStore();
</script>

<template>
  <div class="toast-stack" role="status" aria-live="polite">
    <TransitionGroup name="toast">
      <div
        v-for="toast in toastStore.toasts"
        :key="toast.id"
        class="toast-item glass-panel-strong"
        :class="`is-${toast.type}`"
        @click="toastStore.remove(toast.id)"
      >
        <span class="toast-icon" aria-hidden="true">
          <!-- success -->
          <svg v-if="toast.type === 'success'" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="8" cy="8" r="6" />
            <path d="M5.5 8.2 7.2 9.9 10.8 6.2" />
          </svg>
          <!-- error -->
          <svg v-else-if="toast.type === 'error'" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="8" cy="8" r="6" />
            <path d="m6 6 4 4M10 6l-4 4" />
          </svg>
          <!-- warning -->
          <svg v-else-if="toast.type === 'warning'" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 2.6 14 13H2L8 2.6Z" />
            <path d="M8 6.4v3M8 11.3h.01" />
          </svg>
          <!-- info -->
          <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="8" cy="8" r="6" />
            <path d="M8 7.2v3.3M8 5.3h.01" />
          </svg>
        </span>

        <span class="toast-msg">{{ toast.message }}</span>

        <button
          type="button"
          class="toast-close"
          aria-label="关闭通知"
          @click.stop="toastStore.remove(toast.id)"
        >
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
            <path d="M5 5l6 6M11 5l-6 6" />
          </svg>
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.toast-stack {
  position: fixed;
  top: 54px;
  right: 14px;
  z-index: 60;
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-width: 340px;
  pointer-events: none;
}

.toast-item {
  pointer-events: auto;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 9px 11px;
  border-radius: 10px;
  background: rgba(16, 20, 30, 0.94);
  border: 1px solid var(--border-default);
  cursor: pointer;
}

.toast-item.is-success {
  border-color: rgba(74, 212, 180, 0.34);
}
.toast-item.is-success .toast-icon {
  color: var(--accent);
}

.toast-item.is-error {
  border-color: rgba(240, 113, 120, 0.36);
}
.toast-item.is-error .toast-icon {
  color: var(--color-danger);
}

.toast-item.is-warning {
  border-color: rgba(232, 184, 90, 0.36);
}
.toast-item.is-warning .toast-icon {
  color: var(--color-warning);
}

.toast-item.is-info {
  border-color: rgba(122, 162, 247, 0.34);
}
.toast-item.is-info .toast-icon {
  color: var(--color-info);
}

.toast-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.toast-icon svg {
  width: 15px;
  height: 15px;
}

.toast-msg {
  flex: 1;
  min-width: 0;
  font-size: 12px;
  line-height: 1.4;
  color: var(--fg-primary);
  word-break: break-word;
}

.toast-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: 5px;
  color: var(--fg-muted);
  flex-shrink: 0;
  transition: color 0.14s, background-color 0.14s;
}

.toast-close svg {
  width: 12px;
  height: 12px;
}

.toast-close:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.22s var(--ease-out), transform 0.22s var(--ease-out);
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translateX(24px) scale(0.96);
}
</style>
