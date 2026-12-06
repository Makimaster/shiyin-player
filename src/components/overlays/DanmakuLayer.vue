<script setup lang="ts">
/**
 * 弹幕覆盖层 — z-10 独立层
 *
 * 全屏 CSS 动画弹幕轨道（5-7 条），pointer-events-none。
 * 从 danmakuStore 读取当前时间窗口内的弹幕数据，
 * 按行分配每条弹幕到不同轨道避免重叠。
 */
import { ref, watch, onMounted, onUnmounted } from "vue";
import { useDanmakuStore } from "@/stores/danmaku";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import DanmakuItem from "@/components/atoms/DanmakuItem.vue";
import type { DanmakuItem as DanmakuItemType } from "@/types";

const danmakuStore = useDanmakuStore();
const playerStore = usePlayerStore();
const systemStore = useSystemStore();

const ROWS = 6;

/** 当前正在显示的弹幕列表（含行号分配） */
interface ActiveDanmaku {
  item: DanmakuItemType;
  row: number;
  key: string;
}

const displayed = ref<ActiveDanmaku[]>([]);

// 已分配的行轮转计数器（避免同时间弹幕重叠）
const rowCursor = ref(0);

/** 将新弹幕分配到行 */
function assignRow(): number {
  const row = rowCursor.value;
  rowCursor.value = (rowCursor.value + 1) % ROWS;
  return row;
}

/** 从 danmakuStore.activeItems 同步到 displayed */
function sync() {
  const newItems = danmakuStore.activeItems;
  const existingKeys = new Set(displayed.value.map((d) => d.key));

  // 添加新的弹幕
  for (const item of newItems) {
    const key = `${item.time}-${item.text.slice(0, 10)}`;
    if (!existingKeys.has(key)) {
      displayed.value.push({
        item,
        row: assignRow(),
        key,
      });
    }
  }

  // 清理已完成动画的弹幕（保留最近 40 条）
  if (displayed.value.length > 40) {
    displayed.value = displayed.value.slice(-40);
  }
}

/** 弹幕动画结束回调 */
function onDanmakuDone(key: string) {
  displayed.value = displayed.value.filter((d) => d.key !== key);
}

// ── 每 200ms 同步弹幕列表 ─────────────────────────────
let syncTimer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  syncTimer = setInterval(() => {
    if (!systemStore.danmakuEnabled) return;
    danmakuStore.updateVisibleItems(playerStore.progress);
    sync();
  }, 200);
});

onUnmounted(() => {
  if (syncTimer) clearInterval(syncTimer);
});
</script>

<template>
  <div
    v-if="systemStore.danmakuEnabled"
    class="absolute inset-0 overflow-hidden pointer-events-none"
    style="mask-image: linear-gradient(to bottom, transparent 4%, white 10%, white 90%, transparent 96%)"
  >
    <DanmakuItem
      v-for="d in displayed"
      :key="d.key"
      :item="d.item"
      :row="d.row"
      :total-rows="ROWS"
      @done="onDanmakuDone(d.key)"
    />
  </div>
</template>
