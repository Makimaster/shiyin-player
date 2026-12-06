import { defineStore } from "pinia";
import { ref } from "vue";
import { cancelChat, errorMessage, sendChat } from "@/services/bridge";
import { cloudTrack, type AgentEvent, type AppMode, type BiliVideoInfo, type ChatMessage, type SendChatParams } from "@/types";
import { usePlayerStore } from "./player";

const CHAT_STORAGE_KEY = "shiyin.chatHistory";
const MAX_STORED_MESSAGES = 60;

const hints: Record<string, string> = {
  AI_NOT_CONFIGURED: "请在设置中配置 AI 提供商的 API Key。",
  MAX_TURNS_EXCEEDED: "已达到工具调用上限，请缩小问题范围。",
  CHAT_CANCELLED: "对话已取消。",
};

const makeMessage = (role: ChatMessage["role"], content = ""): ChatMessage => ({
  id: crypto.randomUUID(),
  role,
  content,
  timestamp: Date.now(),
});

function loadChatHistory(): ChatMessage[] {
  try {
    const raw = localStorage.getItem(CHAT_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is ChatMessage =>
          Boolean(
            item &&
            typeof item === "object" &&
            typeof item.id === "string" &&
            (item.role === "operator" || item.role === "agent") &&
            typeof item.content === "string" &&
            typeof item.timestamp === "number" &&
            (item.content.trim().length > 0 || (Array.isArray(item.trackCandidates) && item.trackCandidates.length > 0)),
          ),
      )
      .slice(-MAX_STORED_MESSAGES);
  } catch {
    return [];
  }
}

function saveChatHistory(list: ChatMessage[]) {
  try {
    const persistable = list
      .filter(
        (item) =>
          (item.role === "operator" || item.role === "agent") &&
          (item.content.trim().length > 0 || Boolean(item.trackCandidates?.length)),
      )
      .slice(-MAX_STORED_MESSAGES);
    if (!persistable.length) {
      localStorage.removeItem(CHAT_STORAGE_KEY);
      return;
    }
    localStorage.setItem(CHAT_STORAGE_KEY, JSON.stringify(persistable));
  } catch { /* Ignore storage quota errors. */ }
}

export const useAgentStore = defineStore("agent", () => {
  const messages = ref<ChatMessage[]>(loadChatHistory());
  const loading = ref(false);
  const status = ref("");
  const player = usePlayerStore();
  let active: { id: string; cancelled: boolean; ready: boolean } | undefined;

  function finish() {
    loading.value = false;
    active = undefined;
    saveChatHistory(messages.value);
  }

  async function send(text: string, mode: AppMode) {
    const message = text.trim();
    if (!message || active) return;
    const history: SendChatParams["history"] = messages.value
      .filter((item) => item.content && ["agent", "operator"].includes(item.role))
      .slice(-20)
      .map(({ role, content }) => ({ role: role === "operator" ? "user" : "assistant", content }));
    const request = { id: String(crypto.randomUUID()), cancelled: false, ready: false };
    active = request;
    loading.value = true;
    status.value = "思考中";
    messages.value.push(makeMessage("operator", message));
    saveChatHistory(messages.value);

    let assistantId: string | undefined;
    function assistant() {
      if (!assistantId) {
        const item = { ...makeMessage("agent"), mode };
        assistantId = item.id;
        messages.value.push(item);
      }
      return messages.value.find((item) => item.id === assistantId)!;
    }

    function receive(event: AgentEvent) {
      if (active !== request || (request.cancelled && event.type !== "error" && event.type !== "done")) return;
      switch (event.type) {
        case "status":
          status.value = event.status === "thinking" ? "思考中" : event.status;
          break;
        case "textDelta":
          assistant().content += event.delta;
          break;
        case "tracks":
          if (event.tracks.length) {
            const item = assistant();
            item.trackCandidates = [...(item.trackCandidates ?? []), ...event.tracks];
            saveChatHistory(messages.value);
          }
          break;
        case "toolUse":
          status.value = `正在调用 ${event.tool}`;
          break;
        case "toolResult": {
          status.value = event.isError ? `${event.tool} 失败` : "整理结果";
          if (event.isError) messages.value.push(makeMessage("tool", status.value));
          if (mode === "cloud" && !event.isError && event.tool === "get_bili_info" && /播放|试听|在线听|听一下|来一首/.test(message)) {
            const info = event.result as Partial<BiliVideoInfo> | null;
            if (info?.bvid && info.title) {
              player.playTrack(cloudTrack({ ...info, bvid: info.bvid, title: info.title, author: info.author ?? "未知艺术家" }));
            }
          }
          break;
        }
        case "done":
          status.value = "";
          finish();
          break;
        case "error":
          status.value = hints[event.code] ?? event.message;
          messages.value.push(makeMessage("system", status.value));
          finish();
          break;
      }
    }

    try {
      const id = await sendChat({ requestId: request.id, message, mode, history }, receive);
      request.id = id;
      request.ready = true;
      if (active === request && request.cancelled) await cancel();
    } catch (error) {
      receive({ type: "error", code: "IPC_ERROR", message: errorMessage(error, "无法发送对话") });
    }
  }

  async function cancel() {
    const request = active;
    if (!request) return;
    request.cancelled = true;
    status.value = "正在取消";
    if (!request.ready) return;
    try {
      const hit = await cancelChat(request.id);
      if (active === request && !hit) {
        status.value = hints.CHAT_CANCELLED;
        finish();
      }
    } catch {
      if (active === request) {
        request.cancelled = false;
        status.value = "取消失败，请重试";
      }
    }
  }

  function clear() {
    if (active) return;
    messages.value = [];
    try { localStorage.removeItem(CHAT_STORAGE_KEY); } catch { /* Ignore storage errors. */ }
  }

  return { messages, loading, status, send, cancel, clear };
});
