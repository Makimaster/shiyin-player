<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { bridgeAvailable, errorMessage } from "@/services/bridge";
import { extractBiliSeriesGroups, getCachedBiliInfo, type BiliSeriesGroup } from "@/services/biliInfoCache";
import type { Track } from "@/types";
import { useLibraryStore } from "@/stores/library";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import { useFavoritesStore } from "@/stores/favoritesStore";
import { useHistoryStore } from "@/stores/historyStore";
import { useToastStore } from "@/stores/toast";

const library = useLibraryStore();
const player = usePlayerStore();
const system = useSystemStore();
const favorites = useFavoritesStore();
const history = useHistoryStore();
const toast = useToastStore();

const view = ref<"queue" | "library">(system.mode === "cloud" ? "queue" : "library");
const input = ref("");
const queueQuery = ref("");
const filter = ref<"all" | "favorites" | "history">("all");
const menu = ref<string>();
const busy = ref(false);

// 当前播放 B 站视频自动发现的多 P / 合集
const activeSeries = ref<BiliSeriesGroup[]>([]);
const activeSeriesOpen = ref(false);
let seriesRequest = 0;

watch(
  () => system.mode,
  (mode) => {
    view.value = mode === "cloud" ? "queue" : "library";
  },
);

watch(
  () => player.currentTrack?.bvid,
  async (bvid) => {
    const req = ++seriesRequest;
    activeSeries.value = [];
    activeSeriesOpen.value = false;
    if (!bvid || !bridgeAvailable()) return;
    try {
      const info = await getCachedBiliInfo(bvid);
      if (req !== seriesRequest) return;
      activeSeries.value = extractBiliSeriesGroups(info);
    } catch { /* Silent background discovery. */ }
  },
  { immediate: true },
);

const rows = computed(() => {
  const ids =
    filter.value === "favorites"
      ? favorites.favIds
      : filter.value === "history"
        ? history.recentIds
        : undefined;
  if (!ids) return library.tracks;
  const tracks = new Map(library.tracks.map((track) => [track.id, track]));
  return ids.flatMap((id) => {
    const track = tracks.get(id);
    return track ? [track] : [];
  });
});

const queueEntries = computed(() => {
  const q = queueQuery.value.trim().toLowerCase();
  return player.playlist
    .map((track, index) => ({ track, index }))
    .filter(({ track }) => {
      if (!q) return true;
      return (
        track.title.toLowerCase().includes(q) ||
        track.author.toLowerCase().includes(q) ||
        track.album.toLowerCase().includes(q)
      );
    });
});

const primarySeries = computed(() => activeSeries.value[0]);

function duration(seconds: number) {
  if (!seconds || !Number.isFinite(seconds) || seconds < 0) return "0:00";
  return `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
}

function enqueue(track: Track) {
  const added = player.addTracks([track], false);
  if (added > 0) {
    toast.success(`已加入播放队列（队列共 ${player.playlist.length} 首）`);
  } else {
    toast.info("该曲目已在播放队列中");
  }
}

function enqueueSeries(tracks: Track[]) {
  const added = player.addTracks(tracks, false);
  if (added > 0) {
    toast.success(`已加入 ${added} 首到播放队列（队列共 ${player.playlist.length} 首）`);
  } else {
    toast.info("该列表曲目均已在播放队列中");
  }
}

function clearSearch() {
  input.value = "";
  void library.search("");
}

function closeMenuOnEscape(event: KeyboardEvent) {
  if (event.key === "Escape" && menu.value) menu.value = undefined;
}

onMounted(() => window.addEventListener("keydown", closeMenuOnEscape));
onUnmounted(() => window.removeEventListener("keydown", closeMenuOnEscape));

async function importFiles() {
  busy.value = true;
  try {
    const paths = await open({
      multiple: true,
      filters: [{ name: "音频文件", extensions: ["mp3", "m4a", "flac", "wav", "ogg", "opus", "aac", "wma"] }],
    });
    if (!paths?.length) return;
    const result = await library.importFiles(paths);
    toast.success(`已导入 ${result.added} 首，跳过 ${result.skipped} 首`);
  } catch (cause) {
    toast.error(errorMessage(cause, "无法导入曲目"));
  } finally {
    busy.value = false;
  }
}

async function remove(track: Track, trash: boolean) {
  menu.value = undefined;
  busy.value = true;
  try {
    if (
      trash &&
      !(await ask(`删除《${track.title}》？\n文件将移至系统回收站，可在回收站恢复。`, {
        title: "删除文件",
        kind: "warning",
        okLabel: "移至回收站",
        cancelLabel: "取消",
      }))
    ) {
      return;
    }
    if (!(await library.removeTrack(track.id, trash))) {
      toast.info("曲目已不在曲库中");
      return;
    }
    player.removeTrack(track.id);
    favorites.remove(track.id);
    history.remove(track.id);
    toast.success(trash ? "文件已移至系统回收站" : "已移出曲库（原文件保留）");
  } catch (cause) {
    toast.error(errorMessage(cause, trash ? "无法将文件移至回收站" : "无法移出曲目"));
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="playlist-panel glass-panel flex flex-col overflow-hidden" aria-label="曲库与播放队列">
    <!-- 顶部主视图切换：播放队列 / 本地曲库 -->
    <nav class="view-switcher" aria-label="左侧视图">
      <button
        type="button"
        class="view-tab"
        data-panel-view="queue"
        :aria-pressed="view === 'queue'"
        @click="view = 'queue'"
      >
        <span>播放队列</span>
        <span class="tab-count tabular-nums">{{ player.playlist.length }}</span>
      </button>
      <button
        type="button"
        class="view-tab"
        data-panel-view="library"
        :aria-pressed="view === 'library'"
        @click="view = 'library'"
      >
        <span>本地曲库</span>
        <span class="tab-count tabular-nums">{{ library.total }}</span>
      </button>
    </nav>

    <!-- ════════════ 视图 1：播放队列 ════════════ -->
    <template v-if="view === 'queue'">
      <header class="panel-header">
        <div class="header-title">
          <h2>待播列表</h2>
          <span class="count-badge tabular-nums">{{ player.playlist.length }}</span>
        </div>
        <button
          type="button"
          class="hdr-btn danger"
          data-clear-panel-queue
          :disabled="!player.playlist.length"
          @click="player.clearQueue()"
        >
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 4.5h10M6.2 4.5V3.3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.2M4.4 4.5l.6 8.2a1 1 0 0 0 1 .9h4a1 1 0 0 0 1-.9l.6-8.2" />
          </svg>
          <span>清空队列</span>
        </button>
      </header>

      <!-- 队列过滤搜索 -->
      <div class="search-form">
        <div class="search-field glass-input">
          <svg class="search-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="7.2" cy="7.2" r="4.4" />
            <path d="m10.6 10.6 2.8 2.8" />
          </svg>
          <input
            v-model="queueQuery"
            aria-label="搜索播放队列"
            placeholder="过滤队列曲目"
          />
          <button
            v-if="queueQuery"
            type="button"
            class="clear-btn"
            aria-label="清空队列搜索"
            @click="queueQuery = ''"
          >
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
              <path d="M5 5l6 6M11 5l-6 6" />
            </svg>
          </button>
        </div>
      </div>

      <!-- 当前播放视频发现的多 P / 合集轻量条 -->
      <div v-if="primarySeries" class="series-banner">
        <div class="series-head">
          <span class="series-label" :title="primarySeries.title">发现 {{ primarySeries.title }}</span>
          <div class="series-actions">
            <button
              type="button"
              class="series-btn"
              data-toggle-active-series
              :aria-expanded="activeSeriesOpen"
              @click="activeSeriesOpen = !activeSeriesOpen"
            >
              {{ activeSeriesOpen ? '收起' : '展开' }}
            </button>
            <button
              type="button"
              class="series-btn accent"
              data-enqueue-active-series
              @click="enqueueSeries(primarySeries.tracks)"
            >
              全部加入
            </button>
          </div>
        </div>

        <ul v-if="activeSeriesOpen" class="series-list thin-scroll" aria-label="当前视频合集">
          <li v-for="ep in primarySeries.tracks" :key="ep.id" class="series-item">
            <button type="button" class="series-play" @click="player.playTrack(ep)">
              <span class="series-ep-title">{{ ep.title }}</span>
              <span class="series-ep-dur tabular-nums">{{ duration(ep.duration) }}</span>
            </button>
            <button
              type="button"
              class="series-add"
              :class="{ added: player.isInQueue(ep) }"
              :aria-label="player.isInQueue(ep) ? '已加入队列' : `将 ${ep.title} 加入队列`"
              @click="enqueue(ep)"
            >
              <svg v-if="player.isInQueue(ep)" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
              </svg>
              <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                <path d="M8 3.5v9M3.5 8h9" />
              </svg>
            </button>
          </li>
        </ul>
      </div>

      <!-- 队列空状态 -->
      <div v-if="!player.playlist.length" class="state-box">
        <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3.5 5.5h9M3.5 10h6.5M3.5 14.5h6.5" />
          <path d="M14.5 8.5v5.5a1.5 1.5 0 1 1-1.5-1.5" />
        </svg>
        <span>播放队列为空</span>
        <small class="state-hint">在右侧 AI 控制台搜索，或点击 + 加入曲目</small>
      </div>

      <div v-else-if="!queueEntries.length" class="state-box">
        <span>没有匹配的队列曲目</span>
      </div>

      <!-- 队列列表 -->
      <ul v-else class="track-list thin-scroll" aria-label="队列曲目">
        <li
          v-for="{ track, index } in queueEntries"
          :key="track.id"
          class="track-item"
          :class="{ active: index === player.currentIndex }"
        >
          <div class="track-row">
            <button
              type="button"
              class="track-main"
              :data-panel-queue-index="index"
              @click="player.playIndex(index)"
            >
              <span
                v-if="index === player.currentIndex"
                class="eq-indicator"
                :class="{ paused: !player.isPlaying }"
                aria-hidden="true"
              >
                <i /><i /><i />
              </span>
              <span v-else class="queue-idx tabular-nums">{{ index + 1 }}</span>

              <span class="track-meta">
                <span class="track-title">{{ track.title }}</span>
                <small class="track-sub">{{ [track.author, track.album].filter(Boolean).join(' · ') || '未知艺术家' }}</small>
              </span>
            </button>

            <div class="track-right">
              <span class="track-duration tabular-nums">{{ duration(track.duration) }}</span>
              <div class="row-actions">
                <button
                  type="button"
                  class="row-btn danger"
                  data-remove-panel-queue
                  :aria-label="`从队列移出 ${track.title}`"
                  title="从队列移出"
                  @click="player.removeTrack(track.id)"
                >
                  <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                    <path d="M5 5l6 6M11 5l-6 6" />
                  </svg>
                </button>
              </div>
            </div>
          </div>
        </li>
      </ul>
    </template>

    <!-- ════════════ 视图 2：本地曲库 ════════════ -->
    <template v-else>
      <header class="panel-header">
        <div class="header-title">
          <h2>曲库</h2>
          <span class="count-badge tabular-nums">{{ library.total }}</span>
        </div>
        <div class="header-actions">
          <button
            class="hdr-btn"
            data-import-tracks
            title="导入本地音频文件"
            :disabled="busy"
            @click="importFiles"
          >
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M8 3.2v9.6M3.2 8h9.6" />
            </svg>
            <span>导入</span>
          </button>
          <button
            class="hdr-btn"
            title="刷新曲库"
            :disabled="busy || library.loading"
            @click="library.refresh(true)"
          >
            <svg :class="{ spinning: library.loading }" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M13 8a5 5 0 1 1-1.35-3.42" />
              <path d="M13 3.2v2.7h-2.7" />
            </svg>
            <span>扫描</span>
          </button>
        </div>
      </header>

      <!-- 搜索栏 -->
      <form class="search-form" @submit.prevent="library.search(input)">
        <div class="search-field glass-input">
          <svg class="search-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="7.2" cy="7.2" r="4.4" />
            <path d="m10.6 10.6 2.8 2.8" />
          </svg>
          <input
            v-model="input"
            aria-label="搜索曲库"
            placeholder="搜索歌名、歌手或专辑"
            @input="!input && library.search('')"
          />
          <button
            v-if="input"
            type="button"
            class="clear-btn"
            aria-label="清空搜索"
            @click="clearSearch"
          >
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
              <path d="M5 5l6 6M11 5l-6 6" />
            </svg>
          </button>
        </div>
      </form>

      <!-- 分段筛选标签 -->
      <nav class="filter-tabs" aria-label="曲库筛选">
        <button
          v-for="[key, label] in ([['all', '全部'], ['favorites', '收藏'], ['history', '最近']] as const)"
          :key="key"
          class="tab-btn"
          :aria-pressed="filter === key"
          @click="filter = key"
        >
          {{ label }}
        </button>
      </nav>

      <!-- 空/错误状态 -->
      <div v-if="library.error" class="state-box error-text">
        <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="10" cy="10" r="7.5" />
          <path d="M10 6.5v4.2M10 13.5h.01" />
        </svg>
        <span>无法读取曲库，请重试。</span>
      </div>

      <div v-else-if="!rows.length" class="state-box">
        <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M8 14.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm0 0V5.5l8-1.5v8.5" />
          <circle cx="14" cy="12.5" r="2" />
        </svg>
        <span>{{ library.loading ? '正在读取曲库…' : filter === 'favorites' ? '暂无收藏曲目' : filter === 'history' ? '暂无播放记录' : '暂无曲目' }}</span>
      </div>

      <!-- 曲目列表 -->
      <ul v-else class="track-list thin-scroll" aria-label="曲目">
        <li
          v-for="track in rows"
          :key="track.id"
          class="track-item"
          :class="{
            active: player.currentTrack?.id === track.id,
            'menu-open': menu === track.id,
          }"
        >
          <div class="track-row">
            <button class="track-main" @click="player.playTrack(track)">
              <span v-if="player.currentTrack?.id === track.id" class="eq-indicator" :class="{ paused: !player.isPlaying }" aria-hidden="true">
                <i /><i /><i />
              </span>
              <span class="track-meta">
                <span class="track-title">{{ track.title }}</span>
                <small class="track-sub">{{ [track.author, track.album].filter(Boolean).join(' · ') || '未知艺术家' }}</small>
              </span>
            </button>

            <div class="track-right">
              <span v-if="favorites.isFavorite(track.id)" class="fav-dot" aria-hidden="true" />
              <span class="track-duration tabular-nums">{{ duration(track.duration) }}</span>

              <div class="row-actions">
                <button
                  class="row-btn"
                  :class="{ favorited: favorites.isFavorite(track.id) }"
                  :aria-label="favorites.isFavorite(track.id) ? '取消收藏' : '收藏'"
                  :title="favorites.isFavorite(track.id) ? '取消收藏' : '收藏'"
                  @click="favorites.toggle(track)"
                >
                  <svg viewBox="0 0 16 16" :fill="favorites.isFavorite(track.id) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M8 13.4s-4.9-3-4.9-6.6A2.85 2.85 0 0 1 8 4.85a2.85 2.85 0 0 1 4.9 1.95c0 3.6-4.9 6.6-4.9 6.6Z" />
                  </svg>
                </button>

                <button
                  class="row-btn"
                  :class="{ favorited: player.isInQueue(track) }"
                  aria-label="加入播放队列"
                  :title="player.isInQueue(track) ? '已在播放队列中' : '加入播放队列'"
                  @click="enqueue(track)"
                >
                  <svg v-if="player.isInQueue(track)" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
                  </svg>
                  <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M2.5 4.5h7.5M2.5 8h5.5M2.5 11.5h5.5M12 8.5v4.5M9.75 10.75h4.5" />
                  </svg>
                </button>

                <button
                  class="row-btn"
                  data-track-menu
                  :aria-label="`${track.title}的操作`"
                  :aria-expanded="menu === track.id"
                  title="更多操作"
                  :disabled="busy"
                  @click="menu = menu === track.id ? undefined : track.id"
                >
                  <svg viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                    <circle cx="3.5" cy="8" r="1.15" />
                    <circle cx="8" cy="8" r="1.15" />
                    <circle cx="12.5" cy="8" r="1.15" />
                  </svg>
                </button>
              </div>
            </div>
          </div>

          <!-- 更多操作浮动菜单 -->
          <div v-if="menu === track.id" class="track-menu" role="menu">
            <button data-remove-track class="menu-item" role="menuitem" @click="remove(track, false)">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M3 8h10M10 5l3 3-3 3" />
              </svg>
              <span>移出列表</span>
            </button>
            <button data-trash-track class="menu-item danger" role="menuitem" @click="remove(track, true)">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M3 4.5h10M6.2 4.5V3.3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.2M4.4 4.5l.6 8.2a1 1 0 0 0 1 .9h4a1 1 0 0 0 1-.9l.6-8.2" />
              </svg>
              <span>删除文件</span>
            </button>
          </div>
        </li>
      </ul>
    </template>
  </section>
</template>

<style scoped>
/* Top primary dual-view switcher */
.view-switcher {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 3px;
  padding: 6px 8px 4px;
  border-bottom: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.view-tab {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 27px;
  padding: 0 6px;
  border-radius: 7px;
  border: 1px solid transparent;
  font-size: 11.5px;
  font-weight: 550;
  color: var(--fg-muted);
  background: transparent;
  white-space: nowrap;
  transition: color 0.16s var(--ease-out), background-color 0.16s var(--ease-out), border-color 0.16s var(--ease-out);
}

.view-tab:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.04);
}

.view-tab[aria-pressed="true"] {
  color: var(--accent-bright);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.26);
}

.tab-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 17px;
  height: 15px;
  padding: 0 4px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.07);
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--fg-secondary);
}

.view-tab[aria-pressed="true"] .tab-count {
  background: rgba(74, 212, 180, 0.22);
  color: var(--accent-bright);
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 11px 5px;
  flex-shrink: 0;
}

.header-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.header-title h2 {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--fg-primary);
  letter-spacing: 0.02em;
}

.count-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 19px;
  height: 17px;
  padding: 0 5px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-subtle);
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-secondary);
}

.header-actions {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.hdr-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 23px;
  padding: 0 7px;
  border-radius: 6px;
  border: 1px solid transparent;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-secondary);
  background: transparent;
  transition: background-color 0.16s var(--ease-out), color 0.16s var(--ease-out), border-color 0.16s var(--ease-out);
}

.hdr-btn svg {
  width: 12px;
  height: 12px;
}

.hdr-btn:hover:not(:disabled) {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.22);
}

.hdr-btn.danger:hover:not(:disabled) {
  color: var(--color-danger);
  background: var(--color-danger-dim);
  border-color: rgba(240, 113, 120, 0.24);
}

.hdr-btn:disabled {
  opacity: 0.38;
}

.spinning {
  animation: spin-slow 0.9s linear infinite;
}

/* Search bar */
.search-form {
  padding: 2px 10px 6px;
  flex-shrink: 0;
}

.search-field {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 29px;
  padding: 0 9px;
  border-radius: 8px;
}

.search-icon {
  width: 12.5px;
  height: 12.5px;
  color: var(--fg-muted);
  flex-shrink: 0;
}

.search-field input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: 0;
  outline: none;
  font-size: 11.5px;
  color: var(--fg-primary);
}

.search-field input::placeholder {
  color: var(--fg-muted);
}

.clear-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 17px;
  height: 17px;
  border-radius: 999px;
  color: var(--fg-muted);
  transition: color 0.15s, background-color 0.15s;
}

.clear-btn svg {
  width: 11.5px;
  height: 11.5px;
}

.clear-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

/* Active Bili series discovery banner */
.series-banner {
  margin: 0 10px 6px;
  padding: 7px 8px;
  border-radius: 9px;
  background: rgba(74, 212, 180, 0.08);
  border: 1px solid rgba(74, 212, 180, 0.22);
  flex-shrink: 0;
}

.series-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.series-label {
  min-width: 0;
  flex: 1;
  font-size: 10.5px;
  font-weight: 550;
  color: var(--accent-soft);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.series-actions {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.series-btn {
  height: 20px;
  padding: 0 6px;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: rgba(12, 16, 24, 0.6);
  font-size: 10px;
  color: var(--fg-secondary);
}

.series-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.series-btn.accent {
  color: var(--accent-fg);
  background: var(--accent);
  border-color: transparent;
  font-weight: 600;
}

.series-btn.accent:hover {
  background: var(--accent-soft);
}

.series-list {
  margin: 6px 0 0;
  padding: 4px 0 0;
  border-top: 1px solid rgba(74, 212, 180, 0.16);
  list-style: none;
  max-height: 132px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.series-item {
  display: flex;
  align-items: center;
  gap: 4px;
  border-radius: 6px;
  padding: 0 3px;
}

.series-item:hover {
  background: rgba(255, 255, 255, 0.05);
}

.series-play {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 4px 3px;
  background: transparent;
  border: 0;
  text-align: left;
}

.series-ep-title {
  font-size: 11px;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.series-ep-dur {
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--fg-muted);
}

.series-add {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: 5px;
  color: var(--fg-secondary);
  background: transparent;
  flex-shrink: 0;
}

.series-add svg {
  width: 11.5px;
  height: 11.5px;
}

.series-add:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.series-add.added {
  color: var(--accent);
}

/* Segmented filter tabs */
.filter-tabs {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 2px;
  margin: 0 10px 6px;
  padding: 2px;
  border-radius: 8px;
  background: rgba(6, 9, 14, 0.56);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.tab-btn {
  height: 23px;
  border-radius: 6px;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-muted);
  transition: color 0.16s var(--ease-out), background-color 0.16s var(--ease-out);
}

.tab-btn:hover {
  color: var(--fg-secondary);
}

.tab-btn[aria-pressed="true"] {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.09);
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.28);
}

/* Empty & error */
.state-box {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 20px 14px;
  color: var(--fg-muted);
  font-size: 12px;
  text-align: center;
}

.state-box svg {
  width: 22px;
  height: 22px;
  opacity: 0.45;
}

.state-hint {
  font-size: 10.5px;
  color: var(--fg-muted);
  opacity: 0.8;
  line-height: 1.45;
}

.error-text {
  color: var(--color-danger);
}

/* Track list */
.track-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 2px 6px 8px;
  list-style: none;
  margin: 0;
}

.track-item {
  position: relative;
  border-radius: 8px;
  transition: background-color 0.14s var(--ease-out);
}

.track-item:hover,
.track-item:focus-within,
.track-item.menu-open {
  background: rgba(255, 255, 255, 0.05);
}

.track-item.active {
  background: linear-gradient(90deg, rgba(74, 212, 180, 0.13) 0%, rgba(74, 212, 180, 0.05) 100%);
}

.track-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 6px;
}

.track-main {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1;
  min-width: 0;
  padding: 6.5px 2px;
  text-align: left;
  background: transparent;
  border: 0;
}

.queue-idx {
  width: 14px;
  text-align: center;
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
  flex-shrink: 0;
}

/* Animated equalizer bars */
.eq-indicator {
  display: inline-flex;
  align-items: flex-end;
  gap: 2px;
  width: 12px;
  height: 12px;
  flex-shrink: 0;
}

.eq-indicator i {
  display: block;
  width: 2.5px;
  height: 100%;
  border-radius: 2px;
  background: var(--accent);
  transform-origin: bottom;
  animation: eq-bar 0.85s ease-in-out infinite;
}

.eq-indicator i:nth-child(2) {
  animation-delay: 0.22s;
  animation-duration: 0.72s;
}

.eq-indicator i:nth-child(3) {
  animation-delay: 0.42s;
  animation-duration: 0.94s;
}

.eq-indicator.paused i {
  animation: none;
  transform: scaleY(0.45);
  opacity: 0.75;
}

.track-meta {
  display: block;
  min-width: 0;
  flex: 1;
}

.track-title {
  display: block;
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1.3;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.track-item.active .track-title {
  color: var(--accent-soft);
}

.track-sub {
  display: block;
  margin-top: 2px;
  font-size: 10.5px;
  line-height: 1.25;
  color: var(--fg-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Right duration + hover-reveal action tray */
.track-right {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
  flex-shrink: 0;
}

.fav-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--accent);
  opacity: 0.85;
}

.track-duration {
  font-family: var(--font-mono);
  font-size: 10.5px;
  color: var(--fg-muted);
  transition: opacity 0.14s var(--ease-out);
}

.row-actions {
  position: absolute;
  right: 0;
  top: 50%;
  transform: translateY(-50%);
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px 3px;
  border-radius: 7px;
  background: rgba(16, 20, 30, 0.94);
  border: 1px solid var(--border-subtle);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.42);
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.15s var(--ease-out);
}

.track-item:hover .row-actions,
.track-item:focus-within .row-actions,
.track-item.menu-open .row-actions {
  opacity: 1;
  pointer-events: auto;
}

.track-item:hover .track-duration,
.track-item:focus-within .track-duration,
.track-item.menu-open .track-duration,
.track-item:hover .fav-dot,
.track-item:focus-within .fav-dot,
.track-item.menu-open .fav-dot {
  opacity: 0;
}

.row-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 5px;
  color: var(--fg-secondary);
  background: transparent;
  transition: color 0.14s, background-color 0.14s;
}

.row-btn svg {
  width: 13px;
  height: 13px;
}

.row-btn:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.1);
}

.row-btn.favorited {
  color: var(--accent);
}

.row-btn.danger:hover:not(:disabled) {
  color: var(--color-danger);
  background: var(--color-danger-dim);
}

/* Floating action menu for remove / trash */
.track-menu {
  display: flex;
  justify-content: flex-end;
  gap: 6px;
  margin: 0 6px 6px;
  padding: 5px 6px;
  border-radius: 8px;
  background: rgba(11, 14, 21, 0.92);
  border: 1px solid var(--border-default);
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.42);
}

.menu-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 8px;
  border-radius: 6px;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-secondary);
  background: transparent;
  transition: background-color 0.14s, color 0.14s;
}

.menu-item svg {
  width: 12.5px;
  height: 12.5px;
}

.menu-item:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.menu-item.danger {
  color: var(--color-danger);
}

.menu-item.danger:hover {
  background: var(--color-danger-dim);
}
</style>
