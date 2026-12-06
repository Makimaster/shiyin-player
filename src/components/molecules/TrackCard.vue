<script setup lang="ts">
import { computed, ref } from "vue";
import { cloudTrack, type AppMode, type Track, type TrackCandidate } from "@/types";
import { coverImageUrl, httpsCover } from "@/services/mediaUrl";
import { extractBiliSeriesGroups, getCachedBiliInfo, type BiliSeriesGroup } from "@/services/biliInfoCache";
import { usePlayerStore } from "@/stores/player";
import { useDownloadStore } from "@/stores/download";
import { useToastStore } from "@/stores/toast";

const props = defineProps<{ track: TrackCandidate; mode?: AppMode }>();
const player = usePlayerStore();
const downloads = useDownloadStore();
const toast = useToastStore();

const bvid = computed(() => props.track.bvid || props.track.track?.bvid || "");
const job = computed(
  () =>
    [...downloads.jobs.values()]
      .filter((item) => item.bvid === bvid.value)
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt))[0],
);
const local = computed(() => props.track.track ?? job.value?.track);
const playable = computed(
  () =>
    local.value ??
    (props.mode === "cloud" && bvid.value
      ? cloudTrack({ ...props.track, bvid: bvid.value })
      : undefined),
);
const inQueue = computed(() => player.isInQueue(playable.value));
const cover = computed(() =>
  local.value ? coverImageUrl(local.value) : httpsCover(props.track.cover),
);
const durationSeconds = computed(() => local.value?.duration || props.track.duration || 0);
const durationText = computed(() => formatDuration(durationSeconds.value));

const busy = ref(false);
const seriesOpen = ref(false);
const seriesLoading = ref(false);
const seriesLoaded = ref(false);
const seriesError = ref("");
const seriesGroups = ref<BiliSeriesGroup[]>([]);

function formatDuration(s: number) {
  if (!s || !Number.isFinite(s) || s <= 0) return "";
  return `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
}

function enqueueTrack(target?: Track) {
  if (!target) return;
  const added = player.addTracks([target], false);
  if (added > 0) {
    toast.success(`已加入播放队列（队列共 ${player.playlist.length} 首）`);
  } else {
    toast.info("该曲目已在播放队列中");
  }
}

function enqueueGroup(tracks: Track[]) {
  const added = player.addTracks(tracks, false);
  if (added > 0) {
    toast.success(`已加入 ${added} 首到播放队列（队列共 ${player.playlist.length} 首）`);
  } else {
    toast.info("该列表曲目均已在播放队列中");
  }
}

async function toggleSeries() {
  if (!bvid.value) return;
  seriesOpen.value = !seriesOpen.value;
  if (!seriesOpen.value || seriesLoaded.value || seriesLoading.value) return;
  seriesLoading.value = true;
  seriesError.value = "";
  try {
    const info = await getCachedBiliInfo(bvid.value);
    seriesGroups.value = extractBiliSeriesGroups(info);
    seriesLoaded.value = true;
  } catch {
    seriesError.value = "无法获取分 P / 合集信息";
  } finally {
    seriesLoading.value = false;
  }
}

async function changeDownload(action: () => Promise<unknown>) {
  busy.value = true;
  try {
    await action();
  } catch {
    toast.error("无法更新下载，请重试");
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <article class="track-card">
    <div class="card-top">
      <div class="card-cover">
        <img v-if="cover" :src="cover" alt="" />
        <div v-else class="cover-fallback" aria-hidden="true">
          <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 14.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm0 0V5.5l8-1.5v8.5" />
            <circle cx="14" cy="12.5" r="2" />
          </svg>
        </div>
      </div>

      <div class="card-info">
        <div class="title-line">
          <p class="card-title" :title="track.title">{{ track.title }}</p>
          <span v-if="durationText" class="card-dur tabular-nums">{{ durationText }}</span>
        </div>
        <p class="card-author">{{ track.author }}</p>
        <p v-if="track.reason" class="card-reason">{{ track.reason }}</p>
      </div>
    </div>

    <!-- 活跃下载进度条 -->
    <div
      v-if="job && ['queued', 'downloading', 'transcoding'].includes(job.status)"
      class="dl-progress-bar"
      aria-hidden="true"
    >
      <span class="dl-progress-fill" :style="{ width: `${Math.min(100, Math.max(0, job.progress))}%` }" />
    </div>

    <div class="card-actions">
      <button v-if="playable" class="act-btn primary" @click="player.playTrack(playable)">
        <svg viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
          <path d="M5 3.6a.7.7 0 0 1 1.08-.58l6.8 4.4a.7.7 0 0 1 0 1.16l-6.8 4.4A.7.7 0 0 1 5 12.4V3.6Z" />
        </svg>
        播放
      </button>

      <button
        v-if="playable"
        class="act-btn"
        :class="{ 'in-queue': inQueue }"
        data-enqueue-track
        @click="enqueueTrack(playable)"
      >
        <svg v-if="inQueue" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
        </svg>
        <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
          <path d="M8 3.5v9M3.5 8h9" />
        </svg>
        <span>{{ inQueue ? '已加入' : '加入队列' }}</span>
      </button>

      <button
        v-if="props.mode === 'cloud' && bvid"
        type="button"
        class="act-btn"
        :class="{ active: seriesOpen }"
        data-bili-series
        :aria-expanded="seriesOpen"
        @click="toggleSeries"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M2.5 4.5h11M2.5 8h11M2.5 11.5h7" />
        </svg>
        <span>分P / 合集</span>
      </button>

      <template v-if="job && ['failed', 'cancelled'].includes(job.status)">
        <button class="act-btn danger" :disabled="busy" @click="changeDownload(() => downloads.retry(job!.id))">重试</button>
        <span v-if="job.error" class="dl-error">{{ job.error }}</span>
      </template>

      <template v-else-if="job && ['queued', 'downloading', 'transcoding'].includes(job.status)">
        <span class="dl-status tabular-nums">
          {{ job.status === 'transcoding' ? '转码中' : job.status === 'queued' ? '排队中' : '下载中' }}
          {{ Math.round(job.progress) }}%
        </span>
        <button class="act-btn" :disabled="busy" @click="changeDownload(() => downloads.cancel(job!.id))">取消</button>
      </template>

      <span v-else-if="job?.status === 'completed'" class="dl-done">
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
        </svg>
        已下载
      </span>

      <button
        v-else-if="props.mode === 'cloud' && bvid && !local"
        class="act-btn accent"
        :disabled="busy"
        @click="changeDownload(() => downloads.enqueue([bvid]))"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M8 3v7.2M5 7.7 8 10.7l3-3M3.2 13h9.6" />
        </svg>
        下载
      </button>
    </div>

    <!-- 分 P / 合集子列表 -->
    <div v-if="seriesOpen" class="series-panel">
      <p v-if="seriesLoading" class="series-hint">正在读取分 P 与合集…</p>
      <p v-else-if="seriesError" class="series-hint error">{{ seriesError }}</p>
      <p v-else-if="!seriesGroups.length" class="series-hint">该视频为单集，无分 P 或合集</p>
      <template v-else>
        <div v-for="group in seriesGroups" :key="group.kind" class="series-group">
          <div class="series-group-head">
            <span class="series-group-title" :title="group.title">{{ group.title }}</span>
            <button
              type="button"
              class="series-all-btn"
              data-series-enqueue-all
              @click="enqueueGroup(group.tracks)"
            >
              全部加入队列
            </button>
          </div>
          <ul class="series-list thin-scroll">
            <li v-for="ep in group.tracks" :key="ep.id" class="series-row">
              <button
                type="button"
                class="series-row-play"
                data-series-play
                @click="player.playTrack(ep)"
              >
                <span class="series-row-title" :title="ep.title">{{ ep.title }}</span>
                <span v-if="formatDuration(ep.duration)" class="series-row-dur tabular-nums">
                  {{ formatDuration(ep.duration) }}
                </span>
              </button>
              <button
                type="button"
                class="series-row-add"
                :class="{ added: player.isInQueue(ep) }"
                data-series-enqueue
                @click="enqueueTrack(ep)"
              >
                <svg v-if="player.isInQueue(ep)" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
                </svg>
                <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                  <path d="M8 3.5v9M3.5 8h9" />
                </svg>
                <span>{{ player.isInQueue(ep) ? '已加入' : '加入' }}</span>
              </button>
            </li>
          </ul>
        </div>
      </template>
    </div>
  </article>
</template>

<style scoped>
.track-card {
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 9px;
  border-radius: 10px;
  background: rgba(16, 20, 30, 0.72);
  border: 1px solid var(--border-subtle);
  transition: border-color 0.16s var(--ease-out), background-color 0.16s var(--ease-out);
}

.track-card:hover {
  border-color: var(--border-default);
  background: rgba(20, 25, 37, 0.84);
}

.card-top {
  display: flex;
  align-items: flex-start;
  gap: 9px;
}

.card-cover {
  width: 42px;
  height: 42px;
  border-radius: 8px;
  overflow: hidden;
  flex-shrink: 0;
  background: #131825;
  border: 1px solid var(--border-subtle);
}

.card-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.cover-fallback {
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
  color: var(--fg-muted);
}

.cover-fallback svg {
  width: 17px;
  height: 17px;
}

.card-info {
  min-width: 0;
  flex: 1;
}

.title-line {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px;
}

.card-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.card-dur {
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
}

.card-author {
  margin-top: 1px;
  font-size: 11px;
  color: var(--fg-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.card-reason {
  margin-top: 3px;
  font-size: 11px;
  line-height: 1.4;
  color: var(--fg-muted);
  word-break: break-word;
}

.dl-progress-bar {
  height: 3px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.08);
  overflow: hidden;
}

.dl-progress-fill {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, var(--accent), var(--accent-soft));
  transition: width 0.25s var(--ease-out);
}

.card-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
}

.act-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 8px;
  border-radius: 6px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.04);
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-secondary);
  transition: background-color 0.14s, color 0.14s, border-color 0.14s;
}

.act-btn svg {
  width: 11.5px;
  height: 11.5px;
}

.act-btn:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.09);
  border-color: var(--border-default);
}

.act-btn.primary {
  color: var(--accent-fg);
  background: var(--accent);
  border-color: transparent;
  font-weight: 600;
}

.act-btn.primary:hover:not(:disabled) {
  background: var(--accent-soft);
}

.act-btn.in-queue,
.act-btn.active {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.28);
}

.act-btn.accent {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.24);
}

.act-btn.accent:hover:not(:disabled) {
  background: var(--accent-dim-hover);
}

.act-btn.danger {
  color: var(--color-danger);
  background: var(--color-danger-dim);
  border-color: rgba(240, 113, 120, 0.28);
}

.act-btn:disabled {
  opacity: 0.45;
}

.dl-status {
  font-family: var(--font-mono);
  font-size: 10.5px;
  color: var(--accent-soft);
}

.dl-done {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 11px;
  color: var(--accent-soft);
}

.dl-done svg {
  width: 12px;
  height: 12px;
}

.dl-error {
  font-size: 10.5px;
  color: var(--color-danger);
  word-break: break-word;
}

/* Multi-P & Collection expansion panel */
.series-panel {
  margin-top: 2px;
  padding: 8px;
  border-radius: 8px;
  background: rgba(9, 12, 19, 0.72);
  border: 1px solid var(--border-subtle);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.series-hint {
  font-size: 11px;
  color: var(--fg-muted);
}

.series-hint.error {
  color: var(--color-danger);
}

.series-group {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.series-group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.series-group-title {
  min-width: 0;
  flex: 1;
  font-size: 11px;
  font-weight: 600;
  color: var(--accent-soft);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.series-all-btn {
  flex-shrink: 0;
  height: 20px;
  padding: 0 7px;
  border-radius: 5px;
  border: 1px solid rgba(74, 212, 180, 0.28);
  background: var(--accent-dim);
  color: var(--accent-bright);
  font-size: 10px;
  font-weight: 550;
}

.series-all-btn:hover {
  background: var(--accent-dim-hover);
}

.series-list {
  list-style: none;
  margin: 0;
  padding: 0;
  max-height: 148px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.series-row {
  display: flex;
  align-items: center;
  gap: 5px;
  border-radius: 6px;
  padding: 1px 3px;
}

.series-row:hover {
  background: rgba(255, 255, 255, 0.05);
}

.series-row-play {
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

.series-row-title {
  font-size: 11px;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.series-row-dur {
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--fg-muted);
}

.series-row-add {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  flex-shrink: 0;
  height: 20px;
  padding: 0 6px;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.04);
  font-size: 10px;
  color: var(--fg-secondary);
}

.series-row-add svg {
  width: 10.5px;
  height: 10.5px;
}

.series-row-add:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.09);
}

.series-row-add.added {
  color: var(--accent-soft);
  border-color: rgba(74, 212, 180, 0.25);
  background: var(--accent-dim);
}
</style>
