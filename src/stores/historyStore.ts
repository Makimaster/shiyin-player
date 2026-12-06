import { defineStore } from "pinia";
import { ref, watch, computed } from "vue";
import type { Track } from "@/types";

const STORAGE_KEY = "shiyin.history";
const MAX = 200;

export interface HistoryEntry {
  id: string;
  title: string;
  author: string;
  source: string;
}

function _load(): HistoryEntry[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return parsed.map((x: any) =>
      typeof x === "string"
        ? { id: x, title: "", author: "", source: "local" }
        : { id: x.id, title: x.title ?? "", author: x.author ?? "", source: x.source ?? "local" },
    );
  } catch {
    return [];
  }
}

export const useHistoryStore = defineStore("history", () => {
  const entries = ref<HistoryEntry[]>(_load());
  const recentIds = computed(() => entries.value.map((e) => e.id));

  watch(entries, (v) => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(v.slice(0, MAX)));
  }, { deep: true });

  function _push(entry: HistoryEntry) {
    const idx = entries.value.findIndex((e) => e.id === entry.id);
    if (idx >= 0) entries.value.splice(idx, 1);
    entries.value.unshift(entry);
    if (entries.value.length > MAX) entries.value.length = MAX;
  }

  /** 兼容旧调用：仅传 ID（元信息留空） */
  function add(trackId: string) {
    _push({ id: trackId, title: "", author: "", source: "local" });
  }

  /** 推荐用法：传完整 Track，保留元信息 */
  function addTrack(track: Track) {
    _push({ id: track.id, title: track.title || "", author: track.author || "", source: track.source });
  }

  function remove(trackId: string) {
    entries.value = entries.value.filter((e) => e.id !== trackId);
  }

  function clear() {
    entries.value = [];
    localStorage.removeItem(STORAGE_KEY);
  }

  return { entries, recentIds, add, addTrack, remove, clear };
});
