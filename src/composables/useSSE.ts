/**
 * SSE (Server-Sent Events) 流式通信
 *
 * 封装 fetch + ReadableStream 的 POST SSE 客户端。
 * 与标准 EventSource 不同，本实现支持 POST 请求体。
 *
 * 导出两个 API：
 *   - sseFetch(): 独立函数，适合 store 调用，回调作为参数传入
 *   - useSSE():   Vue composable，适合组件使用，自动管理 loading 状态
 */
import { ref } from "vue";

// ── 独立函数：纯 SSE fetch ────────────────────────────────

export function sseFetch(
  url: string,
  body: Record<string, unknown>,
  onEvent: (eventType: string, data: any) => void,
  onError: (err: Error) => void,
  onDone: () => void,
): AbortController {
  const controller = new AbortController();

  fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal: controller.signal,
  })
    .then(async (res) => {
      if (!res.ok) {
        const errBody = await res.json().catch(() => ({ detail: res.statusText }));
        throw new Error(errBody.detail || `HTTP ${res.status}`);
      }
      const reader = res.body?.getReader();
      if (!reader) throw new Error("响应体为空");

      const decoder = new TextDecoder();
      let buffer = "";
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        const parts = buffer.split("\n\n");
        buffer = parts.pop() || "";
        for (const part of parts) {
          const parsed = _parseSseFrame(part);
          if (parsed) onEvent(parsed.event, parsed.data);
        }
      }
    })
    .catch((err) => {
      if (err.name !== "AbortError") onError(err);
    })
    .finally(onDone);

  return controller;
}

// ── Vue Composable ────────────────────────────────────────

export interface SseOptions {
  baseBody?: Record<string, unknown>;
  onEvent?: (eventType: string, data: any) => void;
  onError?: (err: Error) => void;
  onDone?: () => void;
}

export function useSSE(url: string, options: SseOptions = {}) {
  const loading = ref(false);
  let abortController: AbortController | null = null;

  function send(message: string, extraBody?: Record<string, unknown>) {
    cancel();
    loading.value = true;
    abortController = sseFetch(
      url,
      { ...options.baseBody, message, ...extraBody },
      (event, data) => options.onEvent?.(event, data),
      (err) => { loading.value = false; options.onError?.(err); },
      () => { loading.value = false; abortController = null; options.onDone?.(); },
    );
  }

  function cancel() {
    if (abortController) { abortController.abort(); abortController = null; loading.value = false; }
  }

  return { send, cancel, loading };
}

// ── SSE 帧解析 ────────────────────────────────────────────

function _parseSseFrame(frame: string): { event: string; data: any } | null {
  const lines = frame.split("\n");
  let eventType = "message";
  let dataStr = "";
  for (const line of lines) {
    if (line.startsWith("event: ")) eventType = line.slice(7);
    else if (line.startsWith("data: ")) dataStr = line.slice(6);
  }
  if (!dataStr) return null;
  let data: any = dataStr;
  try { data = JSON.parse(dataStr); } catch {}
  return { event: eventType, data };
}
