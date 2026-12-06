import { defineStore } from "pinia";
import { computed, reactive } from "vue";
import { cancelDownload, enqueueDownloads, listDownloads, onDownloadUpdated, retryDownload } from "@/services/bridge";
import type { DownloadJob } from "@/types";
import { usePlayerStore } from "./player";
import { useToastStore } from "./toast";

export const useDownloadStore = defineStore("download", () => {
  const jobs = reactive(new Map<string, DownloadJob>());
  const player = usePlayerStore(), toast = useToastStore();
  const announced = new Set<string>();
  const activeCount = computed(() => [...jobs.values()].filter((job) => ["queued", "downloading", "transcoding"].includes(job.status)).length);
  function merge(job: DownloadJob, notify = false) {
    const previous = jobs.get(job.id);
    if (previous && previous.updatedAt > job.updatedAt) return;
    jobs.set(job.id, job);
    if (notify && job.status === "completed" && job.track && !announced.has(job.id)) {
      announced.add(job.id);
      player.addTracks([job.track], false);
      toast.success(`下载完成 · ${job.track.title}`);
    }
  }
  async function restore() { for (const job of await listDownloads()) merge(job); }
  function subscribe() { return onDownloadUpdated((job) => merge(job, true)); }
  async function enqueue(bvids: string[]) { for (const job of await enqueueDownloads(bvids)) merge(job); }
  async function retry(id: string) { merge(await retryDownload(id)); }
  async function cancel(id: string) { return cancelDownload(id); }
  return { jobs, activeCount, restore, subscribe, enqueue, retry, cancel };
});
