import { defineStore } from "pinia";
import { ref, computed, watch, onMounted } from "vue";
import { useMediaControls } from "@vueuse/core";
import type { Track } from "@/types";
import { apiUrl } from "@/services/api";
import { useHistoryStore } from "./historyStore";

export type RepeatMode = "off" | "all" | "one";
export type PlaybackMode = "sequence" | "shuffle" | "one" | "all";

/** 音频播放器状态管理 */
export const usePlayerStore = defineStore("player", () => {
  const historyStore = useHistoryStore();
  // ── 音频元素 ──────────────────────────────────────
  const audio = ref(new Audio());
  const { playing, currentTime, duration, volume, muted } = useMediaControls(audio, {
    src: ref(""),
  });

  // ── 状态 ──────────────────────────────────────────
  const currentTrack = ref<Track | null>(null);
  const playlist = ref<Track[]>([]);
  const currentIndex = ref(-1);
  const shuffle = ref(false);
  const repeatMode = ref<RepeatMode>("off");
  const shuffleOrder = ref<number[]>([]);

  // ── 媒体会话 (Media Session API) ──────────────────
  onMounted(() => {
    if ("mediaSession" in navigator) {
      navigator.mediaSession.setActionHandler("play", () => togglePlay());
      navigator.mediaSession.setActionHandler("pause", () => {
        audio.value.pause();
      });
      navigator.mediaSession.setActionHandler("previoustrack", () => prev());
      navigator.mediaSession.setActionHandler("nexttrack", () => next());
    }
  });

  // 当曲目变化时更新媒体会话元数据
  watch(
    () => currentTrack.value,
    (t) => {
      if (t && "mediaSession" in navigator) {
        navigator.mediaSession.metadata = new MediaMetadata({
          title: t.title,
          artist: t.author || "未知艺术家",
          album: "拾音播放器",
          artwork: t.cover ? [{ src: t.cover }] : [],
        });
      }
    },
  );

  // ── 计算属性 ──────────────────────────────────────
  const progress = computed(() => currentTime.value);
  const sequentialHasNext = computed(() => currentIndex.value < playlist.value.length - 1);
  const sequentialHasPrev = computed(() => currentIndex.value > 0);
  const hasNext = computed(() => {
    if (playlist.value.length === 0) return false;
    if (repeatMode.value === "one" || repeatMode.value === "all") return true;
    if (shuffle.value) {
      if (shuffleOrder.value.length !== playlist.value.length) return playlist.value.length > 1;
      const orderIndex = shuffleOrder.value.indexOf(currentIndex.value);
      return orderIndex >= 0 && orderIndex < shuffleOrder.value.length - 1;
    }
    return sequentialHasNext.value;
  });
  const hasPrev = computed(() => {
    if (playlist.value.length === 0) return false;
    if (repeatMode.value === "one" || repeatMode.value === "all") return true;
    if (shuffle.value) {
      if (shuffleOrder.value.length !== playlist.value.length) return playlist.value.length > 1;
      return shuffleOrder.value.indexOf(currentIndex.value) > 0;
    }
    return sequentialHasPrev.value;
  });
  const isPlaying = computed(() => playing.value);
  const playbackMode = computed<PlaybackMode>(() => {
    if (shuffle.value) return "shuffle";
    if (repeatMode.value === "one") return "one";
    if (repeatMode.value === "all") return "all";
    return "sequence";
  });

  // ── 操作 ──────────────────────────────────────────
  function _buildShuffleOrder() {
    const indices = playlist.value.map((_, i) => i);
    const current = currentIndex.value;
    const rest = indices.filter((i) => i !== current);

    for (let i = rest.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [rest[i], rest[j]] = [rest[j], rest[i]];
    }

    shuffleOrder.value = current >= 0 && current < playlist.value.length
      ? [current, ...rest]
      : rest;
  }

  function toggleShuffle() {
    shuffle.value = !shuffle.value;
    if (shuffle.value) {
      _buildShuffleOrder();
    } else {
      shuffleOrder.value = [];
    }
  }

  function cycleRepeat() {
    if (repeatMode.value === "off") {
      repeatMode.value = "all";
    } else if (repeatMode.value === "all") {
      repeatMode.value = "one";
    } else {
      repeatMode.value = "off";
    }
  }

  function setPlaybackMode(mode: PlaybackMode) {
    if (mode === "shuffle") {
      shuffle.value = true;
      repeatMode.value = "off";
      _buildShuffleOrder();
      return;
    }

    shuffle.value = false;
    shuffleOrder.value = [];
    if (mode === "sequence") {
      repeatMode.value = "off";
    } else {
      repeatMode.value = mode;
    }
  }

  /** 批量添加曲目到播放队列，可选自动播放 */
  function addTracks(tracks: Track[], autoPlay = true) {
    const existingIds = new Set(playlist.value.map((t) => t.id));
    const newTracks = tracks.filter((t) => !existingIds.has(t.id));
    if (newTracks.length === 0) return;

    playlist.value = [...playlist.value, ...newTracks];

    // 当前无播放内容时自动开始播放
    if (autoPlay && !currentTrack.value) {
      currentIndex.value = playlist.value.length - newTracks.length;
      playIndex(currentIndex.value);
    }

    if (shuffle.value) _buildShuffleOrder();
  }

  /** 播放指定索引的曲目 */
  function playIndex(idx: number) {
    if (idx < 0 || idx >= playlist.value.length) return;
    currentIndex.value = idx;
    const track = playlist.value[idx];
    currentTrack.value = track;
    // B站云端曲目走代理流，本地曲目用直接文件 URL
    audio.value.src = track.source === "bili"
      ? apiUrl(`/bili/audio?bvid=${track.bvid}`)
      : track.url;
    audio.value.play().catch(() => {});
    // 记录播放历史
    if (track.id) historyStore.addTrack(track);
  }

  /** 播放指定曲目（如果不在队列中则先添加） */
  function playTrack(track: Track) {
    const idx = playlist.value.findIndex((t) => t.id === track.id);
    if (idx >= 0) {
      playIndex(idx);
    } else {
      addTracks([track], false);
      playIndex(playlist.value.length - 1);
    }
  }

  /** 切换播放/暂停 */
  function togglePlay() {
    if (!currentTrack.value && playlist.value.length > 0) {
      playIndex(0);
      return;
    }
    if (playing.value) {
      audio.value.pause();
    } else {
      audio.value.play().catch(() => {});
    }
  }

  function next() {
    if (playlist.value.length === 0) return;
    if (repeatMode.value === "one") {
      playIndex(currentIndex.value);
      return;
    }

    if (shuffle.value) {
      if (shuffleOrder.value.length !== playlist.value.length) _buildShuffleOrder();
      const orderIndex = shuffleOrder.value.indexOf(currentIndex.value);
      if (orderIndex >= 0 && orderIndex < shuffleOrder.value.length - 1) {
        playIndex(shuffleOrder.value[orderIndex + 1]);
      } else if (repeatMode.value === "all") {
        _buildShuffleOrder();
        playIndex(shuffleOrder.value[1] ?? shuffleOrder.value[0]);
      } else {
        audio.value.pause();
      }
      return;
    }

    if (sequentialHasNext.value) {
      playIndex(currentIndex.value + 1);
    } else if (repeatMode.value === "all") {
      playIndex(0);
    } else {
      audio.value.pause();
    }
  }

  function prev() {
    if (playlist.value.length === 0) return;
    if (repeatMode.value === "one") {
      playIndex(currentIndex.value);
      return;
    }

    if (shuffle.value) {
      if (shuffleOrder.value.length !== playlist.value.length) _buildShuffleOrder();
      const orderIndex = shuffleOrder.value.indexOf(currentIndex.value);
      if (orderIndex > 0) {
        playIndex(shuffleOrder.value[orderIndex - 1]);
      } else if (repeatMode.value === "all") {
        playIndex(shuffleOrder.value[shuffleOrder.value.length - 1]);
      } else {
        audio.value.pause();
      }
      return;
    }

    if (sequentialHasPrev.value) {
      playIndex(currentIndex.value - 1);
    } else if (repeatMode.value === "all") {
      playIndex(playlist.value.length - 1);
    } else {
      audio.value.pause();
    }
  }

  function seek(seconds: number) {
    audio.value.currentTime = Math.max(0, Math.min(seconds, duration.value || 0));
  }

  function setVolume(v: number) {
    volume.value = Math.max(0, Math.min(1, v));
  }

  function toggleMute() {
    muted.value = !muted.value;
  }

  function removeTrack(trackId: string) {
    const idx = playlist.value.findIndex((t) => t.id === trackId);
    if (idx < 0) return;

    playlist.value = playlist.value.filter((t) => t.id !== trackId);

    if (idx < currentIndex.value) {
      currentIndex.value--;
    } else if (idx === currentIndex.value) {
      if (playlist.value.length === 0) {
        currentTrack.value = null;
        currentIndex.value = -1;
        audio.value.pause();
      } else {
        const newIdx = Math.min(idx, playlist.value.length - 1);
        playIndex(newIdx);
      }
    }

    if (shuffle.value) _buildShuffleOrder();
  }

  function clearQueue() {
    playlist.value = [];
    currentTrack.value = null;
    currentIndex.value = -1;
    audio.value.pause();
    audio.value.src = "";
  }

  // ── 曲目结束自动播放下一首 ────────────────────────
  watch(
    () => playing.value === false && currentTime.value > 0 && duration.value > 0,
    () => {
      if (currentTime.value >= (duration.value || 1) - 0.5) {
        if (!shuffle.value && repeatMode.value === "off" && !sequentialHasNext.value) {
          audio.value.pause();
          return;
        }
        next();
      }
    },
  );

  return {
    audio, currentTrack, playlist, currentIndex,
    shuffle, repeatMode, playbackMode,
    playing, currentTime, progress, duration, volume, muted,
    hasNext, hasPrev, isPlaying,
    toggleShuffle, cycleRepeat, setPlaybackMode,
    addTracks, playIndex, playTrack, togglePlay, next, prev,
    seek, setVolume, toggleMute, removeTrack, clearQueue,
  };
});
