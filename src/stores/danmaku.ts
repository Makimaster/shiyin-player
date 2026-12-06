import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { usePlayerStore } from "./player";
import { getDanmaku } from "@/services/api";
import type { DanmakuItem } from "@/types";

/** 弹幕状态管理 */
export const useDanmakuStore = defineStore("danmaku", () => {
  const playerStore = usePlayerStore();

  // ── 状态 ──────────────────────────────────────────
  /** 弹幕是否启用 */
  const enabled = ref(true);
  /** 按 bvid 缓存的弹幕数据 */
  const cache = ref<Map<string, DanmakuItem[]>>(new Map());
  /** 当前时间窗口内可见的弹幕 */
  const activeItems = ref<DanmakuItem[]>([]);
  /** 是否正在加载 */
  const loading = ref(false);

  // ── 计算属性 ──────────────────────────────────────
  /** 当前曲目是否有弹幕 */
  const hasDanmaku = () => {
    const bvid = playerStore.currentTrack?.bvid;
    return !!(bvid && cache.value.has(bvid));
  };

  // ── 获取弹幕 ──────────────────────────────────────
  async function fetchDanmaku(bvid: string) {
    if (cache.value.has(bvid)) return;

    loading.value = true;
    try {
      const res = await getDanmaku(bvid);
      cache.value.set(bvid, res.items || []);
      // 同步更新（Vue 3 的 Map 需要重新赋值以触发响应式）
      cache.value = new Map(cache.value);
    } catch {
      // 静默失败，下次再试
    } finally {
      loading.value = false;
    }
  }

  // ── 时间窗口过滤 ─────────────────────────────────
  /** 根据当前播放进度更新可见弹幕列表 */
  function updateVisibleItems(progress: number) {
    const bvid = playerStore.currentTrack?.bvid;
    if (!bvid || !enabled.value) {
      activeItems.value = [];
      return;
    }
    const items = cache.value.get(bvid);
    if (!items || items.length === 0) {
      activeItems.value = [];
      return;
    }

    // 显示 progress - 0.3s 到 progress + 6s 之间的弹幕
    const windowStart = progress - 0.3;
    const windowEnd = progress + 6;

    activeItems.value = items
      .filter((d) => d.time >= windowStart && d.time <= windowEnd)
      .slice(0, 30); // 最多 30 条同时显示
  }

  // ── 切换开关 ──────────────────────────────────────
  function toggle() {
    enabled.value = !enabled.value;
  }

  // ── 监听曲目变化 → 自动获取弹幕 ──────────────────
  watch(
    () => playerStore.currentTrack?.bvid,
    (bvid) => {
      if (bvid && !cache.value.has(bvid)) {
        fetchDanmaku(bvid);
      }
    },
  );

  return {
    enabled,
    cache,
    activeItems,
    loading,
    hasDanmaku,
    fetchDanmaku,
    updateVisibleItems,
    toggle,
  };
});
