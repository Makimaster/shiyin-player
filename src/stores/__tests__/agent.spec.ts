import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useAgentStore } from "../agent";
import { useToastStore } from "../toast";

let capturedOnEvent: ((eventType: string, data: any) => void) | null = null;
let capturedOnError: ((err: Error) => void) | null = null;
let capturedOnDone: (() => void) | null = null;
const playTrack = vi.fn();

vi.mock("@/composables/useSSE", () => ({
  sseFetch: vi.fn((_url, _body, onEvent, onError, onDone) => {
    capturedOnEvent = onEvent;
    capturedOnError = onError;
    capturedOnDone = onDone;
    return new AbortController();
  }),
}));

vi.mock("@/stores/player", () => ({
  usePlayerStore: () => ({
    playTrack,
  }),
}));

vi.mock("@/services/api", () => ({
  apiUrl: (path: string) => `/api${path}`,
}));

describe("agent store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    capturedOnEvent = null;
    capturedOnError = null;
    capturedOnDone = null;
    playTrack.mockClear();
  });

  it("starts online playback when a play request resolves Bilibili info", () => {
    const agent = useAgentStore();

    agent.send("立即在线播放 BV_TEST", "cloud");
    capturedOnEvent?.("tool_result", {
      tool: "get_bili_info",
      result: {
        bvid: "BV_TEST",
        title: "在线歌曲",
        author: "歌手",
        duration: 180,
        cover: "https://example.com/cover.jpg",
      },
    });

    expect(playTrack).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "bili_BV_TEST",
        bvid: "BV_TEST",
        source: "bili",
        title: "在线歌曲",
      }),
    );
  });

  it("does not start playback for non-play Bilibili info requests", () => {
    const agent = useAgentStore();

    agent.send("帮我看看 BV_TEST 是什么歌", "cloud");
    capturedOnEvent?.("tool_result", {
      tool: "get_bili_info",
      result: {
        bvid: "BV_TEST",
        title: "在线歌曲",
        duration: 180,
        cover: "https://example.com/cover.jpg",
      },
    });

    expect(playTrack).not.toHaveBeenCalled();
  });

  it("shows a toast when a tool result reports an error", () => {
    const agent = useAgentStore();
    agent.send("查询歌曲", "cloud");
    capturedOnEvent?.("tool_result", { tool: "search", result: { error: "服务不可用" } });
    expect(useToastStore().toasts.map((t) => t.message)).toContain("search 失败：服务不可用");
  });

  it("ignores callbacks from a cancelled request after a new request starts", () => {
    const agent = useAgentStore();
    agent.send("第一条", "cloud");
    const firstEvent = capturedOnEvent;
    const firstError = capturedOnError;
    const firstDone = capturedOnDone;
    agent.cancel();
    agent.send("第二条", "cloud");
    firstEvent?.("text_delta", { delta: "过期" });
    firstError?.(new Error("过期网络错误"));
    firstDone?.();
    expect(agent.loading).toBe(true);
    expect(agent.messages.some((m) => m.content.includes("过期"))).toBe(false);
  });

  it("shows Chinese toasts for SSE errors and network failures", () => {
    const agent = useAgentStore();
    agent.send("请求", "cloud");
    capturedOnEvent?.("error", { message: "服务端失败" });
    capturedOnError?.(new Error("断开"));
    const toastStore = useToastStore();
    expect(toastStore.toasts.map((t) => t.message)).toEqual(expect.arrayContaining([
      "服务端失败",
      "连接错误: 断开",
    ]));
  });
});
