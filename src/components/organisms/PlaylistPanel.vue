<script setup lang="ts">
import { ref, computed, watch, onMounted } from "vue";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import { scanLibrary, searchLocal } from "@/services/api";
import SearchBar from "@/components/molecules/SearchBar.vue";
import type { Track } from "@/types";

const playerStore = usePlayerStore();
const systemStore = useSystemStore();

// ── 状态 ──────────────────────────────────────────────
const tracks = ref<Track[]>([]);
const loading = ref(false);
const searchQuery = ref("");
const filterText = ref("");

// ── 过滤后的曲目列表 ──────────────────────────────────
const filteredTracks = computed(() => {
  if (!filterText.value.trim()) return tracks.value;
  const q = filterText.value.toLowerCase();
  return tracks.value.filter(
    (t) =>
      t.title.toLowerCase().includes(q) ||
      t.author.toLowerCase().includes(q) ||
      t.subdir.toLowerCase().includes(q),
  );
});

// ── 加载曲库 ──────────────────────────────────────────
async function loadTracks() {
  loading.value = true;
  try {
    if (searchQuery.value.trim()) {
      const res = await searchLocal(searchQuery.value);
      tracks.value = res.tracks;
    } else {
      const res = await scanLibrary();
      tracks.value = res.tracks;
    }
  } catch {
    tracks.value = [];
  } finally {
    loading.value = false;
  }
}

/** 搜索回调 */
function onSearch(query: string) {
  searchQuery.value = query;
  loadTracks();
}

function onSearchClear() {
  searchQuery.value = "";
  loadTracks();
}

/** 点击曲目播放 */
function onPlayTrack(track: Track) {
  playerStore.playTrack(track);
}

/** 添加曲目到队列（不立即播放） */
function onAddToQueue(track: Track) {
  playerStore.addTracks([track], false);
}

/** 判断是否为当前播放曲目 */
function isCurrentTrack(track: Track): boolean {
  return playerStore.currentTrack?.id === track.id;
}

// ── 初始化加载（onMounted 确保 DOM 已挂载后再发请求）────────
onMounted(loadTracks);
watch(() => systemStore.libraryRefreshToken, loadTracks);
</script>

<template>
  <div class="glass-panel flex flex-col h-full overflow-hidden">
    <!-- 头部 -->
    <div class="flex items-center justify-between px-3 py-2 border-b border-white/10">
      <span class="text-[11px] font-display uppercase tracking-wider text-holo-mint">
        曲库
        <span class="text-fg-muted ml-1">[{{ filteredTracks.length }}/{{ tracks.length }}]</span>
      </span>
      <button
        class="text-[10px] text-fg-muted hover:text-white font-mono transition-colors"
        title="刷新曲库"
        @click="loadTracks"
      >
        刷新
      </button>
    </div>

    <!-- 搜索 + 过滤 -->
    <div class="px-2 py-1.5 space-y-1.5">
      <SearchBar @search="onSearch" @clear="onSearchClear" />
      <input
        v-model="filterText"
        class="w-full bg-transparent text-[11px] text-fg-muted outline-none
               placeholder:text-fg-muted/50 px-1"
        placeholder="快速过滤..."
      />
    </div>

    <!-- 曲目列表 -->
    <div class="flex-1 overflow-y-auto thin-scroll">
      <!-- 加载中 -->
      <div v-if="loading" class="flex items-center justify-center py-8">
        <span class="text-xs text-fg-muted">加载中...</span>
      </div>

      <!-- 空状态 -->
      <div v-else-if="tracks.length === 0" class="flex flex-col items-center justify-center py-8 gap-2">
        <svg class="w-8 h-8 text-fg-muted/40" fill="currentColor" viewBox="0 0 24 24">
          <path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55C7.79 13 6 14.79 6 17s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/>
        </svg>
        <p class="text-xs text-fg-muted text-center leading-relaxed">
          本地曲库为空<br />
          <span class="text-fg-muted/60">将音乐文件放入 Music/shiyin 目录</span>
        </p>
      </div>

      <!-- 无匹配 -->
      <div v-else-if="filteredTracks.length === 0" class="py-8 text-center">
        <p class="text-xs text-fg-muted">无匹配曲目</p>
      </div>

      <!-- 曲目行 -->
      <div v-else class="py-1">
        <button
          v-for="track in filteredTracks"
          :key="track.id"
          class="w-full flex items-center gap-2 px-3 py-1.5 text-left
                 hover:bg-white/5 transition-colors group"
          :class="{
            'bg-white/5 border-l-2 border-holo-mint pl-2.5': isCurrentTrack(track),
          }"
          @dblclick="onPlayTrack(track)"
        >
          <!-- 序号/播放图标 -->
          <span class="w-6 text-center flex-shrink-0">
            <span v-if="isCurrentTrack(track) && playerStore.isPlaying" class="text-holo-mint text-xs">
              ▶
            </span>
            <span v-else class="text-[10px] text-fg-muted font-mono">
              {{ filteredTracks.indexOf(track) + 1 }}
            </span>
          </span>

          <!-- 曲目信息 -->
          <div class="min-w-0 flex-1">
            <div
              class="text-xs truncate"
              :class="isCurrentTrack(track) ? 'text-holo-mint' : 'text-fg-primary'"
            >
              {{ track.title }}
            </div>
            <div class="text-[10px] text-fg-muted truncate">
              {{ track.author }}
              <span v-if="track.subdir" class="text-fg-muted/50 ml-1">· {{ track.subdir }}</span>
            </div>
          </div>

          <!-- 格式标签 -->
          <span class="text-[9px] text-fg-muted/50 font-mono flex-shrink-0">
            {{ track.ext.replace(".", "").toUpperCase() }}
          </span>

          <!-- 播放按钮（hover 显示） -->
          <div
            class="w-6 h-6 flex items-center justify-center rounded text-fg-muted
                   hover:text-white hover:bg-white/10 transition-all flex-shrink-0
                   opacity-0 group-hover:opacity-100 cursor-pointer"
            title="立即播放"
            @click.stop="onPlayTrack(track)"
          >
            <svg class="w-3 h-3" fill="currentColor" viewBox="0 0 24 24">
              <path d="M8 5v14l11-7z"/>
            </svg>
          </div>

          <!-- 加入队列按钮 -->
          <div
            class="w-6 h-6 flex items-center justify-center rounded text-fg-muted
                   hover:text-holo-mint hover:bg-white/10 transition-all flex-shrink-0
                   opacity-0 group-hover:opacity-100 cursor-pointer"
            title="加入队列"
            @click.stop="onAddToQueue(track)"
          >
            <svg class="w-3 h-3" fill="currentColor" viewBox="0 0 24 24">
              <path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"/>
            </svg>
          </div>
        </button>
      </div>
    </div>

    <!-- 底部统计 -->
    <div class="px-3 py-1 border-t border-white/10 text-[9px] text-fg-muted/50 font-mono flex justify-between">
      <span>{{ tracks.reduce((sum, t) => sum + t.size, 0) > 0 ? (tracks.reduce((sum, t) => sum + t.size, 0) / 1024 / 1024).toFixed(1) + ' MB' : '0 MB' }}</span>
      <span>{{ tracks.length }} 首</span>
    </div>
  </div>
</template>
