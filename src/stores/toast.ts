import { defineStore } from "pinia";
import { ref } from "vue";

/** 通知类型 */
export type ToastType = "success" | "error" | "warning" | "info";

/** 单条通知 */
export interface Toast {
  id: string;
  type: ToastType;
  message: string;
  durationMs: number;
}

/** Toast 通知管理 */
export const useToastStore = defineStore("toast", () => {
  const toasts = ref<Toast[]>([]);
  let counter = 0;

  /** 添加通知 */
  function add(type: ToastType, message: string, durationMs: number = 3000) {
    const id = `toast-${++counter}-${Date.now().toString(36)}`;
    const toast: Toast = { id, type, message, durationMs };
    toasts.value.push(toast);

    // 自动移除
    if (durationMs > 0) {
      setTimeout(() => remove(id), durationMs);
    }

    return id;
  }

  function success(msg: string, dur?: number) {
    return add("success", msg, dur);
  }
  function error(msg: string, dur?: number) {
    return add("error", msg, dur || 5000);
  }
  function warning(msg: string, dur?: number) {
    return add("warning", msg, dur || 4000);
  }
  function info(msg: string, dur?: number) {
    return add("info", msg, dur);
  }

  /** 移除通知 */
  function remove(id: string) {
    toasts.value = toasts.value.filter((t) => t.id !== id);
  }

  return { toasts, add, success, error, warning, info, remove };
});
