import { defineStore } from "pinia";
import { ref } from "vue";
import { createDownload, openDownloadStream } from "@/services/api";
import { usePlayerStore } from "./player";
import type { DownloadJob } from "@/types";
import { useToastStore } from "@/stores/toast";

/** 下载作业状态管理 */
export const useDownloadStore = defineStore("download", () => {
  // ── 状态 ──────────────────────────────────────────
  /** 所有下载作业（按 jobId 索引） */
  const jobs = ref<Map<string, DownloadJob>>(new Map());
  const toast = useToastStore();
  const terminalNotified = new Set<string>();
  /** SSE 进度流连接 */
  let progressStream: AbortController | null = null;
  let progressActive = false;

  // ── 提交下载 ──────────────────────────────────────
  async function enqueue(bvids: string[]) {
    try {
      const res = await createDownload(bvids);
      for (const job of res.jobs) {
        jobs.value.set(job.id, job);
      }
      // 触发响应式更新
      jobs.value = new Map(jobs.value);
      // 连接进度流（如果还没连接）
      connectProgressStream();
    } catch (err: any) {
      toast.error(`下载提交失败：${err.message || "网络错误"}`);
    }
  }

  /** 获取指定作业的状态 */
  function getJob(jobId: string): DownloadJob | undefined {
    return jobs.value.get(jobId);
  }

  /** 连接 SSE 下载进度流 */
  function connectProgressStream() {
    if (progressActive) return;
    progressActive = true;

    const ctrl = new AbortController();
    progressStream = ctrl;

    openDownloadStream(ctrl.signal)
      .then(async (res) => {
        if (progressStream !== ctrl) return;
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const reader = res.body?.getReader();
        if (!reader) throw new Error("响应体为空");

        const decoder = new TextDecoder();
        let buffer = "";

        while (true) {
          const { done, value } = await reader.read();
          if (progressStream !== ctrl) return;
          if (done) break;

          buffer += decoder.decode(value, { stream: true });
          const parts = buffer.split("\n\n");
          buffer = parts.pop() || "";

          for (const part of parts) {
            const lines = part.split("\n");
            let data = "";
            for (const line of lines) {
              if (line.startsWith("data: ")) {
                data = line.slice(6);
              }
            }
            if (data) {
              try {
                const parsed = JSON.parse(data);
                if (parsed.id) {
                  if (progressStream !== ctrl) return;
                  if ((parsed.status === "completed" || parsed.status === "failed") && terminalNotified.has(parsed.id)) continue;
                  jobs.value.set(parsed.id, parsed);
                  // 作业完成 → 自动加入播放队列
                  if (parsed.status === "completed" && parsed.track) {
                    const playerStore = usePlayerStore();
                    playerStore.addTracks([parsed.track], true);
                  }
                  if (parsed.status === "failed" || parsed.status === "completed") {
                    terminalNotified.add(parsed.id);
                    if (parsed.status === "failed") toast.error(`下载失败：${parsed.error || "未知错误"}`);
                  }
                }
              } catch (err) {
                if (err instanceof SyntaxError) toast.error("下载进度数据格式错误");
                else throw err;
              }
            }
          }
        }
      })
      .catch((err) => {
        if (!ctrl.signal.aborted && progressStream === ctrl) toast.error(`下载连接错误：${err.message || "网络错误"}`);
      })
      .finally(() => {
        if (progressStream === ctrl) {
          progressActive = false;
          progressStream = null;
        }
      });
  }

  /** 断开进度流（组件卸载时调用） */
  function disconnect() {
    if (progressStream) {
      progressStream.abort();
      progressStream = null;
      progressActive = false;
    }
  }

  return {
    jobs,
    enqueue,
    getJob,
    connectProgressStream,
    disconnect,
  };
});
