import { defineStore } from "pinia";
import { computed, reactive, watch } from "vue";
import { biliDanmaku } from "@/services/bridge";
import type { DanmakuItem } from "@/types";
import { usePlayerStore } from "./player";
import { useSystemStore } from "./system";

export const useDanmakuStore = defineStore("danmaku", () => {
  const player = usePlayerStore();
  const system = useSystemStore();

  const cache = reactive(new Map<string, DanmakuItem[]>());
  const pending = reactive(new Set<string>());
  const failed = reactive(new Set<string>());

  const bvid = computed(() => player.currentTrack?.bvid ?? "");
  const cid = computed(() => {
    const value = player.currentTrack?.cid;
    return typeof value === "number" && Number.isInteger(value) && value > 0 ? value : undefined;
  });
  const cacheKey = computed(() => (bvid.value ? (cid.value ? `${bvid.value}:${cid.value}` : bvid.value) : ""));

  const items = computed(() => cache.get(cacheKey.value) ?? []);
  const loading = computed(() => pending.has(cacheKey.value));
  const error = computed(() => failed.has(cacheKey.value));

  function hasDanmaku() {
    return items.value.length > 0;
  }

  async function fetchDanmaku(id: string, partCid?: number) {
    if (!id) return;
    const validCid = typeof partCid === "number" && Number.isInteger(partCid) && partCid > 0 ? partCid : undefined;
    const key = validCid ? `${id}:${validCid}` : id;
    if (cache.has(key) || pending.has(key)) return;
    pending.add(key);
    failed.delete(key);
    try {
      const response = await biliDanmaku(id, validCid);
      const sorted = [...response.items].sort((a, b) => a.time - b.time);
      cache.set(key, sorted);
    } catch {
      // Non-intrusive failure state; retrying on toggle or track change.
      failed.add(key);
    } finally {
      pending.delete(key);
    }
  }

  watch(
    [bvid, cid, () => system.danmakuEnabled],
    ([id, partCid, enabled]) => {
      if (enabled && id) void fetchDanmaku(id, partCid);
    },
    { immediate: true },
  );

  return { items, loading, error, hasDanmaku, fetchDanmaku };
});
