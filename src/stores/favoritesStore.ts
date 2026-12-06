import { defineStore } from "pinia";
import { ref, watch, computed } from "vue";
import type { Track } from "@/types";

const STORAGE_KEY = "shiyin.favorites";

export interface FavEntry {
  id: string;
  title: string;
  author: string;
  source: string;
}

function _entryFromTrack(t: Track): FavEntry {
  return { id: t.id, title: t.title || "", author: t.author || "", source: t.source };
}

function _load(): FavEntry[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    // 兼容旧的纯字符串数组
    return parsed.map((x: any) =>
      typeof x === "string"
        ? { id: x, title: "", author: "", source: "local" }
        : { id: x.id, title: x.title ?? "", author: x.author ?? "", source: x.source ?? "local" },
    );
  } catch {
    return [];
  }
}

export const useFavoritesStore = defineStore("favorites", () => {
  const entries = ref<FavEntry[]>(_load());
  const favIds = computed(() => entries.value.map((e) => e.id));

  watch(entries, (v) => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(v));
  }, { deep: true });

  function isFavorite(trackId: string) {
    return entries.value.some((e) => e.id === trackId);
  }

  function addTrack(track: Track) {
    if (!isFavorite(track.id)) entries.value.push(_entryFromTrack(track));
  }

  function remove(trackId: string) {
    entries.value = entries.value.filter((e) => e.id !== trackId);
  }

  function toggle(track: Track) {
    if (isFavorite(track.id)) remove(track.id);
    else addTrack(track);
  }

  return { entries, favIds, isFavorite, addTrack, remove, toggle };
});
