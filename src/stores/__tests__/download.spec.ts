import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useDownloadStore } from "../download";
import { useToastStore } from "../toast";

const { addTracks, createDownload, openDownloadStream } = vi.hoisted(() => ({
  addTracks: vi.fn(),
  createDownload: vi.fn(),
  openDownloadStream: vi.fn(),
}));

vi.mock("@/services/api", () => ({ createDownload, openDownloadStream }));
vi.mock("@/stores/player", () => ({ usePlayerStore: () => ({ addTracks }) }));

function responseFromReads(reads: Array<IteratorResult<Uint8Array>>) {
  let index = 0;
  return {
    ok: true,
    body: {
      getReader: () => ({
        read: vi.fn(async () => reads[index++] ?? { done: true, value: undefined }),
      }),
    },
  } as any;
}

function frame(payload: unknown) {
  return new TextEncoder().encode(`data: ${JSON.stringify(payload)}\n\n`);
}

describe("download store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    createDownload.mockReset();
    openDownloadStream.mockReset();
    addTracks.mockReset();
  });

  it("reports HTTP failures and empty response bodies", async () => {
    const store = useDownloadStore();
    openDownloadStream.mockResolvedValueOnce({ ok: false, status: 500, statusText: "Server Error" });
    store.connectProgressStream();
    await vi.waitFor(() => expect(useToastStore().toasts.length).toBe(1));
    expect(useToastStore().toasts[0].message).toContain("HTTP 500");

    openDownloadStream.mockResolvedValueOnce({ ok: true, body: null });
    store.connectProgressStream();
    await vi.waitFor(() => expect(useToastStore().toasts.length).toBe(2));
    expect(useToastStore().toasts[1].message).toContain("响应体为空");
  });

  it("reports malformed JSON and reader failures", async () => {
    const store = useDownloadStore();
    const bad = new TextEncoder().encode("data: {bad json}\n\n");
    openDownloadStream.mockResolvedValueOnce(responseFromReads([{ done: false, value: bad }, { done: true, value: undefined }]));
    store.connectProgressStream();
    await vi.waitFor(() => expect(useToastStore().toasts.length).toBe(1));
    expect(useToastStore().toasts[0].message).toContain("格式错误");

    const reader = { read: vi.fn(async () => { throw new Error("读取失败"); }) };
    openDownloadStream.mockResolvedValueOnce({ ok: true, body: { getReader: () => reader } });
    store.connectProgressStream();
    await vi.waitFor(() => expect(openDownloadStream).toHaveBeenCalledTimes(2));
    await vi.waitFor(() => expect(useToastStore().toasts.length).toBe(2));
    expect(useToastStore().toasts[1].message).toContain("读取失败");
  });

  it("does not enqueue or notify duplicate terminal events", async () => {
    const store = useDownloadStore();
    const completed = { id: "job-1", status: "completed", track: { id: "t1" } };
    openDownloadStream.mockResolvedValue(responseFromReads([
      { done: false, value: frame(completed) },
      { done: false, value: frame(completed) },
      { done: true, value: undefined },
    ]));
    store.connectProgressStream();
    await vi.waitFor(() => expect(addTracks).toHaveBeenCalledTimes(1));
    expect(addTracks).toHaveBeenCalledWith([completed.track], true);
  });

  it("does not notify a failed job twice", async () => {
    const store = useDownloadStore();
    const failed = { id: "job-failed", status: "failed", error: "转码失败" };
    openDownloadStream.mockResolvedValue(responseFromReads([
      { done: false, value: frame(failed) },
      { done: false, value: frame(failed) },
      { done: true, value: undefined },
    ]));
    store.connectProgressStream();
    await vi.waitFor(() => expect(useToastStore().toasts.length).toBe(1));
    expect(useToastStore().toasts[0].message).toContain("转码失败");
  });

  it("does not let an old stream finally clear a newer stream", async () => {
    const store = useDownloadStore();
    let resolveOld!: (value: any) => void;
    openDownloadStream.mockReturnValueOnce(new Promise((resolve) => { resolveOld = resolve; }));
    store.connectProgressStream();
    store.disconnect();

    const pendingRead = new Promise<never>(() => {});
    openDownloadStream.mockResolvedValueOnce({ ok: true, body: { getReader: () => ({ read: () => pendingRead }) } });
    store.connectProgressStream();
    await vi.waitFor(() => expect(openDownloadStream).toHaveBeenCalledTimes(2));
    resolveOld(responseFromReads([{ done: true, value: undefined }]));
    await vi.waitFor(() => expect(openDownloadStream).toHaveBeenCalledTimes(2));

    store.connectProgressStream();
    expect(openDownloadStream).toHaveBeenCalledTimes(2);
  });

  it("does not toast when disconnect aborts an active stream", async () => {
    const store = useDownloadStore();
    let reject!: (reason: unknown) => void;
    openDownloadStream.mockReturnValueOnce(new Promise((_resolve, rej) => { reject = rej; }));
    store.connectProgressStream();
    store.disconnect();
    reject(Object.assign(new Error("aborted"), { name: "AbortError" }));
    await Promise.resolve();
    expect(useToastStore().toasts).toHaveLength(0);
  });
});
