import { afterEach, beforeEach, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount } from "@vue/test-utils";
import ChatMessage from "@/components/molecules/ChatMessage.vue";
import { resetBridgeAdapter } from "@/services/bridge";
import type { AgentEvent } from "@/types";
import { mockBridge, track } from "@/__tests__/bridgeFixtures";
import { useAgentStore } from "../agent";

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  resetBridgeAdapter();
  localStorage.clear();
});

it.each([true, false])("renders the same assistant card with tracks-first=%s", async (first) => {
  const pinia = createPinia(); setActivePinia(pinia);
  mockBridge((_, args) => {
    const emit = args?.onEvent as (event: AgentEvent) => void;
    const tracks: AgentEvent = { type: "tracks", tracks: [{ title: track.title, author: track.author, track }] };
    const text: AgentEvent = { type: "textDelta", delta: "推荐如下" };
    for (const event of first ? [tracks, text] : [text, tracks]) emit(event);
    emit({ type: "done", requestId: "mock" }); return "mock";
  });
  const store = useAgentStore(); await store.send("推荐", "local");
  const wrapper = mount(ChatMessage, { props: { message: store.messages[1] }, global: { plugins: [pinia] } });
  expect(wrapper.text()).toContain("推荐如下"); expect(wrapper.get(".track-card").text()).toContain(track.title);
  expect(store.loading).toBe(false); wrapper.unmount();
});

it.each(["AI_NOT_CONFIGURED", "MAX_TURNS_EXCEEDED", "CHAT_CANCELLED"])("renders a useful message for %s", async (code) => {
  setActivePinia(createPinia());
  const bridge = mockBridge((name, args) => {
    if (name === "send_chat") {
      receive = args?.onEvent as (event: AgentEvent) => void; return "chat-id";
    }
    receive({ type: "error", code, message: "backend" }); return true;
  });
  let receive!: (event: AgentEvent) => void;
  const store = useAgentStore(); await store.send("推荐", "local");
  if (code === "CHAT_CANCELLED") { await store.cancel(); expect(bridge.invoke).toHaveBeenCalledWith("cancel_chat", { requestId: "chat-id" }); }
  else receive({ type: "error", code, message: "backend" });
  expect(store.status).not.toBe("backend"); expect(store.messages.at(-1)?.role).toBe("system"); expect(store.loading).toBe(false);
});

it("persists operator/agent chat history across restarts and clears it cleanly", async () => {
  setActivePinia(createPinia());
  mockBridge((_, args) => {
    const emit = args?.onEvent as (event: AgentEvent) => void;
    emit({ type: "textDelta", delta: "已为你找到曲目" });
    emit({ type: "tracks", tracks: [{ title: track.title, author: track.author, track }] });
    emit({ type: "done", requestId: "p1" });
    return "p1";
  });
  const first = useAgentStore();
  await first.send("来首轻音乐", "local");
  expect(localStorage.getItem("shiyin.chatHistory")).toContain("来首轻音乐");

  // 模拟重启恢复
  setActivePinia(createPinia());
  const restored = useAgentStore();
  expect(restored.messages).toHaveLength(2);
  expect(restored.messages[0].content).toBe("来首轻音乐");
  expect(restored.messages[1].trackCandidates?.[0].title).toBe(track.title);

  // 清空对话同时移除持久化记录
  restored.clear();
  expect(restored.messages).toHaveLength(0);
  expect(localStorage.getItem("shiyin.chatHistory")).toBeNull();
});
