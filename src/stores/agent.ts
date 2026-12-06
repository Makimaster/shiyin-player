import { defineStore } from "pinia";
import { ref } from "vue";
import { sseFetch } from "@/composables/useSSE";
import { apiUrl } from "@/services/api";
import { usePlayerStore } from "@/stores/player";
import type { ChatMessage, Track, TrackCandidate, ToolCall } from "@/types";
import { useToastStore } from "@/stores/toast";

function genId(): string {
  return Date.now().toString(36) + Math.random().toString(36).slice(2, 8);
}

function isPlayIntent(text: string): boolean {
  return /(播放|在线试听|在线听|立即|听一下|来一首)/.test(text);
}

function biliInfoToTrack(info: any): Track | null {
  if (!info?.bvid || !info?.title) return null;
  return {
    id: `bili_${info.bvid}`,
    title: info.title,
    author: info.author || "未知艺术家",
    duration: info.duration || 0,
    cover: info.cover || "",
    ext: ".mp4",
    url: apiUrl(`/bili/audio?bvid=${info.bvid}`),
    bvid: info.bvid,
    subdir: "",
    size: 0,
    source: "bili",
    addedAt: new Date().toISOString(),
  };
}

/** AI 对话状态管理 */
export const useAgentStore = defineStore("agent", () => {
  const playerStore = usePlayerStore();
  const toast = useToastStore();
  const messages = ref<ChatMessage[]>([]);
  const loading = ref(false);
  const sessionId = ref<string | null>(null);
  const activeToolCalls = ref<ToolCall[]>([]);
  let abortCtrl: AbortController | null = null;
  let requestSeq = 0;
  let activeRequestId = 0;

  function send(text: string, mode: string) {
    if (!text.trim() || loading.value) return;
    const requestId = ++requestSeq;
    activeRequestId = requestId;

    const userMsg: ChatMessage = { id: genId(), role: "operator", content: text, timestamp: Date.now() };
    messages.value.push(userMsg);
    loading.value = true;

    const history = messages.value
      .filter((m) => m.role === "operator" || m.role === "agent")
      .slice(-21, -1)
      .map((m) => ({ role: m.role === "operator" ? "user" : "assistant", content: m.content }));

    let assistantMsg: ChatMessage = { id: genId(), role: "agent", content: "", timestamp: Date.now(), mode: mode as "local" | "cloud" };
    let hasAssistantText = false;
    let requestCtrl: AbortController | null = null;

    requestCtrl = sseFetch(
      apiUrl("/chat"),
      { message: text, mode, history },
      // onEvent
      (eventType, data) => {
        if (requestId !== activeRequestId || (requestCtrl && abortCtrl !== requestCtrl)) return;
        switch (eventType) {
          case "text_delta": {
            if (!hasAssistantText) { messages.value.push(assistantMsg); hasAssistantText = true; }
            assistantMsg.content += data.delta || "";
            const idx = messages.value.findIndex((m) => m.id === assistantMsg.id);
            if (idx >= 0) messages.value[idx] = { ...assistantMsg };
            break;
          }
          case "tool_use": {
            activeToolCalls.value.push({ id: genId(), name: data.tool || "unknown", args: data.args || {}, status: "running" });
            messages.value.push({ id: genId(), role: "tool", content: `正在调用 ${data.tool}...`, timestamp: Date.now(), toolName: data.tool });
            break;
          }
          case "tool_result": {
            const tc = activeToolCalls.value.find((t) => t.name === data.tool && t.status === "running");
            if (tc) { tc.result = data.result; tc.status = data.result?.error ? "error" : "done"; }
            if (mode === "cloud" && data.tool === "get_bili_info" && isPlayIntent(text)) {
              const track = biliInfoToTrack(data.result);
              if (track) playerStore.playTrack(track);
            }
            messages.value.push({ id: genId(), role: "tool",
              content: data.result?.error ? `❌ ${data.tool} 失败` : `✅ ${data.tool} 完成`,
              timestamp: Date.now(), toolName: data.tool });
            if (data.result?.error) toast.error(`${data.tool || "工具"} 失败：${data.result.error}`);
            break;
          }
          case "tracks": {
            const tracks: TrackCandidate[] = (data.tracks || []).map((t: any) => ({
              title: t.title || "", author: t.author || "", bvid: t.bvid, duration: t.duration, cover: t.cover, reason: t.reason,
            }));
            if (tracks.length > 0 && hasAssistantText) {
              assistantMsg.trackCandidates = [...(assistantMsg.trackCandidates || []), ...tracks];
              const idx = messages.value.findIndex((m) => m.id === assistantMsg.id);
              if (idx >= 0) messages.value[idx] = { ...assistantMsg };
            }
            break;
          }
          case "done": sessionId.value = data.session_id || null; break;
          case "error": {
            const message = typeof data === "string" ? data : data?.message;
            toast.error(message || "AI 请求失败");
            messages.value.push({ id: genId(), role: "system", content: message || "AI 请求失败", timestamp: Date.now() });
            break;
          }
        }
      },
      // onError
      (err) => {
        if (requestId !== activeRequestId || (requestCtrl && abortCtrl !== requestCtrl)) return;
        const message = `连接错误: ${err.message || "网络错误"}`;
        toast.error(message);
        messages.value.push({ id: genId(), role: "system", content: message, timestamp: Date.now() });
      },
      // onDone
      () => {
        if (requestId !== activeRequestId || (requestCtrl && abortCtrl !== requestCtrl)) return;
        loading.value = false;
        if (abortCtrl === requestCtrl) abortCtrl = null;
        activeToolCalls.value = [];
        activeRequestId = 0;
      },
    );
    abortCtrl = requestCtrl;
  }

  function cancel() {
    activeRequestId = ++requestSeq;
    if (abortCtrl) { abortCtrl.abort(); abortCtrl = null; }
    loading.value = false;
    activeToolCalls.value = [];
  }

  function clear() { messages.value = []; sessionId.value = null; }

  return { messages, loading, sessionId, activeToolCalls, send, cancel, clear };
});
