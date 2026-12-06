<script setup lang="ts">
import { computed } from "vue";
import { useDownloadStore } from "@/stores/download";
import { usePlayerStore } from "@/stores/player";
import { apiUrl } from "@/services/api";
import type { Track, TrackCandidate } from "@/types";

const props = defineProps<{
  track: TrackCandidate;
  /** 当前对话模式，'local' 时不显示在线播放按钮 */
  mode?: "local" | "cloud";
}>();

const downloadStore = useDownloadStore();
const playerStore = usePlayerStore();

/** 是否有 BVID（可下载/云端播放） */
const hasBvid = computed(() => !!props.track.bvid);

/** 是否来自 B站（可在线播放） */
const isBiliTrack = computed(() => props.mode === "cloud" && hasBvid.value);

/** 如果是本地曲目且 track 数据完整，可直接播放 */
const hasLocalTrack = computed(() => !!props.track.track);

/** 查找对应的下载作业 */
const downloadJob = computed(() => {
  if (!props.track.bvid) return undefined;
  for (const [, job] of downloadStore.jobs) {
    if (job.bvid === props.track.bvid && job.status !== "failed") {
      return job;
    }
  }
  return undefined;
});

/** 按钮状态 */
const btnState = computed<"add" | "queued" | "downloading" | "added" | "retry">(() => {
  const job = downloadJob.value;
  if (!job) return "add";
  if (job.status === "completed") return "added";
  if (job.status === "queued") return "queued";
  if (job.status === "downloading" || job.status === "transcoding") return "downloading";
  if (job.status === "failed") return "retry";
  return "add";
});

/** 按钮文本 */
const btnText = computed(() => {
  switch (btnState.value) {
    case "add": return "添加";
    case "queued": return "排队中";
    case "downloading": return `${Math.round(downloadJob.value?.progress || 0)}%`;
    case "added": return "已添加";
    case "retry": return "重试";
  }
});

/** 格式化时长 */
function fmtDuration(sec: number | undefined): string {
  if (!sec || !isFinite(sec)) return "";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

/** 构造 B站代理播放曲目 */
function toBiliTrack(): Track | null {
  if (!props.track.bvid) return null;
  return {
    id: `bili_${props.track.bvid}`,
    title: props.track.title,
    author: props.track.author || "未知艺术家",
    duration: props.track.duration || 0,
    cover: props.track.cover || "",
    ext: ".mp4",
    url: apiUrl(`/bili/audio?bvid=${props.track.bvid}`),
    bvid: props.track.bvid,
    subdir: "",
    size: 0,
    source: "bili" as const,
    addedAt: new Date().toISOString(),
  };
}

/** 云端在线播放 */
function playOnline() {
  const biliTrack = toBiliTrack();
  if (!biliTrack) return;
  playerStore.playTrack(biliTrack);
}

/** 云端加入播放队列 */
function queueOnline() {
  const biliTrack = toBiliTrack();
  if (!biliTrack) return;
  playerStore.addTracks([biliTrack], false);
}

/** 添加到下载/本地 */
function onAction() {
  if (btnState.value === "add" || btnState.value === "retry") {
    if (props.track.bvid) {
      downloadStore.enqueue([props.track.bvid]);
    } else if (props.track.track) {
      playerStore.addTracks([props.track.track]);
    }
  }
}
</script>

<template>
  <div class="flex items-center gap-2.5 p-2 rounded-lg border transition-colors"
       :class="{
         'border-white/10 bg-white/5 hover:border-white/20': btnState === 'add',
         'border-holo-mint/30 bg-holo-mint/5': btnState === 'added',
         'border-amber-500/30 bg-amber-500/5': btnState === 'downloading' || btnState === 'queued',
         'border-holo-error/30 bg-holo-error/5': btnState === 'retry',
       }"
  >
    <!-- 封面缩略图 -->
    <div class="flex-shrink-0 w-10 h-10 rounded overflow-hidden bg-aurora-indigo/20">
      <img
        v-if="track.cover"
        :src="track.cover"
        class="w-full h-full object-cover"
        alt=""
      />
      <div v-else class="w-full h-full flex items-center justify-center">
        <svg class="w-4 h-4 text-aurora-indigo/50" fill="currentColor" viewBox="0 0 24 24">
          <path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55C7.79 13 6 14.79 6 17s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/>
        </svg>
      </div>
    </div>

    <!-- 曲目信息 -->
    <div class="flex-1 min-w-0">
      <div class="text-xs font-medium text-fg-primary truncate">
        {{ track.title }}
      </div>
      <div class="text-[10px] text-fg-muted truncate mt-0.5">
        {{ track.author }}
        <span v-if="track.duration" class="ml-1">· {{ fmtDuration(track.duration) }}</span>
      </div>
      <div v-if="track.reason" class="text-[9px] text-holo-mint/60 mt-0.5 italic">
        {{ track.reason }}
      </div>
    </div>

    <!-- 操作按钮 -->
    <div class="flex items-center gap-1.5">
      <!-- 云端在线播放按钮 -->
      <button
        v-if="isBiliTrack"
        class="flex-shrink-0 px-2.5 py-1 rounded-md text-[10px] font-display uppercase tracking-wider
               border border-aurora-cyan/30 text-aurora-cyan hover:bg-aurora-cyan/10 transition-all"
        data-testid="play-online"
        @click.stop="playOnline"
      >
        播放
      </button>
      <button
        v-if="isBiliTrack"
        class="flex-shrink-0 px-2.5 py-1 rounded-md text-[10px] font-display uppercase tracking-wider
               border border-holo-mint/30 text-holo-mint hover:bg-holo-mint/10 transition-all"
        title="加入队列"
        data-testid="queue-online"
        @click.stop="queueOnline"
      >
        队列
      </button>
      <!-- 本地直接播放按钮 -->
      <button
        v-else-if="hasLocalTrack"
        class="flex-shrink-0 px-2.5 py-1 rounded-md text-[10px] font-display uppercase tracking-wider
               border border-holo-mint/30 text-holo-mint hover:bg-holo-mint/10 transition-all"
        @click.stop="playerStore.addTracks([track.track!], true)"
      >
        播放
      </button>
      <!-- 下载/添加按钮 -->
      <button
        v-if="hasBvid"
        class="flex-shrink-0 px-2.5 py-1 rounded-md text-[10px] font-display uppercase tracking-wider
               transition-all"
        :class="{
          'bg-gradient-to-r from-aurora-indigo to-aurora-violet text-white shadow-md hover:from-aurora-violet hover:to-aurora-pink': btnState === 'add' || btnState === 'retry',
          'bg-holo-mint/20 text-holo-mint cursor-default': btnState === 'added',
          'bg-amber-500/20 text-amber-400 cursor-default': btnState === 'downloading' || btnState === 'queued',
        }"
        :disabled="btnState === 'added' || btnState === 'downloading' || btnState === 'queued'"
        @click.stop="onAction"
      >
        {{ btnText }}
      </button>
    </div>
  </div>
</template>
