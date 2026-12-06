import { defineStore } from "pinia";
import { ref, shallowRef, computed, watch, onScopeDispose } from "vue";

import type { Track } from "@/types";
import { biliVideoUrl, coverImageUrl, initMediaUrls, trackStreamUrl } from "@/services/mediaUrl";
import { useHistoryStore } from "./historyStore";
import { useToastStore } from "./toast";
import { useAudioVisualizer } from "@/components/stage/useAudioVisualizer";

export type RepeatMode = "off" | "all" | "one";
export type PlaybackMode = "sequence" | "shuffle" | "one" | "all";
export type StageMode = "disc" | "video";

const QUEUE_STORAGE_KEY = "shiyin.queue";
const MAX_STORED_QUEUE = 200;

function loadPersistedQueue(): { playlist: Track[]; currentIndex: number } {
  try {
    const raw = localStorage.getItem(QUEUE_STORAGE_KEY);
    if (!raw) return { playlist: [], currentIndex: -1 };
    const parsed = JSON.parse(raw) as { playlist?: unknown; currentIndex?: unknown };
    if (!Array.isArray(parsed.playlist)) return { playlist: [], currentIndex: -1 };
    const validTracks = parsed.playlist
      .filter((item): item is Track => Boolean(item && typeof item === "object" && typeof (item as Track).id === "string" && typeof (item as Track).title === "string"))
      .slice(0, MAX_STORED_QUEUE);
    if (!validTracks.length) return { playlist: [], currentIndex: -1 };
    const idx = typeof parsed.currentIndex === "number" && Number.isInteger(parsed.currentIndex) && parsed.currentIndex >= 0 && parsed.currentIndex < validTracks.length
      ? parsed.currentIndex
      : -1;
    return { playlist: validTracks, currentIndex: idx };
  } catch {
    return { playlist: [], currentIndex: -1 };
  }
}

function savePersistedQueue(list: Track[], index: number) {
  try {
    if (!list.length) {
      localStorage.removeItem(QUEUE_STORAGE_KEY);
      return;
    }
    const trimmed = list.slice(0, MAX_STORED_QUEUE);
    const clampedIndex = index >= 0 && index < trimmed.length ? index : -1;
    localStorage.setItem(QUEUE_STORAGE_KEY, JSON.stringify({ playlist: trimmed, currentIndex: clampedIndex }));
  } catch { /* Ignore storage quota errors. */ }
}

/** 音频/MV 统一播放器状态管理（保证全应用唯一发声源） */
export const usePlayerStore = defineStore("player", () => {
  const historyStore = useHistoryStore();
  const toastStore = useToastStore();

  // ── 音频与视频元素 ──────────────────────────────────
  const audio = ref(new Audio());
  audio.value.crossOrigin = "anonymous";
  const element = audio.value;
  const videoElement = shallowRef<HTMLVideoElement | null>(null);
  const visualizer = useAudioVisualizer(element);

  let playbackRequest = 0;
  let pendingVideoSync: { time: number; play: boolean } | null = null;
  let pendingSeek: number | null = null;
  let videoShouldPlay = false;

  const restored = loadPersistedQueue();
  const initialTrack = restored.currentIndex >= 0 ? restored.playlist[restored.currentIndex] ?? null : null;

  const stageMode = ref<StageMode>("disc");
  const videoLoading = ref(false);
  const playing = ref(false);
  const currentTime = ref(0);
  const duration = ref(initialTrack?.duration ?? 0);
  const volume = ref(1);
  const muted = ref(false);

  const currentTrack = ref<Track | null>(initialTrack);
  const playlist = ref<Track[]>(restored.playlist);
  const currentIndex = ref(restored.currentIndex);
  const shuffle = ref(false);
  const repeatMode = ref<RepeatMode>("off");
  const shuffleOrder = ref<number[]>([]);

  watch([playlist, currentIndex], ([list, idx]) => {
    savePersistedQueue(list, idx);
  });

  function activeMedia(): HTMLMediaElement {
    return stageMode.value === "video" && videoElement.value ? videoElement.value : element;
  }

  function playAudioElement() {
    element.volume = volume.value;
    element.muted = muted.value;
    void visualizer.resume();
    void element.play().catch(() => {});
  }

  function resetMediaElement(mediaEl: HTMLMediaElement | null) {
    if (!mediaEl) return;
    if (!mediaEl.paused) mediaEl.pause();
    if (mediaEl.hasAttribute("src")) {
      mediaEl.removeAttribute("src");
      mediaEl.load();
    }
  }

  function resetSource() {
    pendingVideoSync = null;
    pendingSeek = null;
    videoLoading.value = false;
    resetMediaElement(element);
    resetMediaElement(videoElement.value);
    playing.value = false;
    currentTime.value = 0;
    duration.value = 0;
  }

  function syncFromMedia(target: HTMLMediaElement) {
    playing.value = !target.paused && !target.ended;
    currentTime.value = Number.isFinite(target.currentTime) ? target.currentTime : 0;
    duration.value = Number.isFinite(target.duration) && target.duration > 0
      ? target.duration
      : currentTrack.value?.duration ?? 0;
    volume.value = target.volume;
    muted.value = target.muted;
  }

  function onAudioEvent() {
    if (stageMode.value !== "disc") return;
    syncFromMedia(element);
  }

  function onVideoEvent(event: Event) {
    const video = videoElement.value;
    if (!video || stageMode.value !== "video") return;
    if (event.type === "waiting") {
      videoLoading.value = true;
    } else if (event.type === "canplay" || event.type === "playing" || event.type === "loadeddata") {
      videoLoading.value = false;
      if (pendingSeek !== null) {
        const target = pendingSeek;
        pendingSeek = null;
        try {
          video.currentTime = Math.max(0, Math.min(target, Number.isFinite(video.duration) && video.duration > 0 ? video.duration : target));
        } catch { /* Seek may retry once buffered. */ }
      }
    }
    syncFromMedia(video);
  }

  function onAudioEnded() {
    if (stageMode.value === "disc") next();
  }

  function onVideoEnded() {
    if (stageMode.value === "video") next();
  }

  function onVideoError() {
    const video = videoElement.value;
    if (stageMode.value !== "video" || !video || !video.getAttribute("src")) return;
    const resumeTime = Number.isFinite(video.currentTime) && video.currentTime > 0
      ? video.currentTime
      : currentTime.value;
    const shouldResume = videoShouldPlay || playing.value || !video.paused;
    fallbackToDisc(resumeTime, shouldResume);
    toastStore.warning("暂无法加载该视频流，已切回音频模式");
  }

  function loadVideoForCurrentTrack(resumeTime: number, shouldPlay: boolean) {
    const track = currentTrack.value;
    const video = videoElement.value;
    if (!track?.bvid || !video) return;

    // 严禁双音轨叠加：始终暂停并静音内部 audio
    if (!element.paused) element.pause();
    element.muted = true;

    const request = ++playbackRequest;
    videoShouldPlay = shouldPlay;
    videoLoading.value = true;

    function startVideo() {
      const targetVideo = videoElement.value;
      if (request !== playbackRequest || stageMode.value !== "video" || !targetVideo || !track?.bvid) return;
      const url = biliVideoUrl(track.bvid, track.cid);
      if (!url) {
        fallbackToDisc(resumeTime, shouldPlay);
        toastStore.warning("暂无法加载该视频流，已切回音频模式");
        return;
      }
      targetVideo.crossOrigin = "anonymous";
      targetVideo.volume = volume.value;
      targetVideo.muted = muted.value;
      pendingSeek = resumeTime > 0 ? resumeTime : null;
      if (targetVideo.src !== url) {
        targetVideo.src = url;
      }
      if (resumeTime > 0) {
        try { targetVideo.currentTime = resumeTime; } catch { /* Applied on loadeddata/canplay. */ }
      }
      if (shouldPlay) {
        void targetVideo.play().catch(() => {});
      } else {
        targetVideo.pause();
        videoLoading.value = false;
      }
    }

    if (biliVideoUrl(track.bvid, track.cid)) startVideo();
    else void initMediaUrls().then(startVideo).catch(() => {
      if (request === playbackRequest && stageMode.value === "video") {
        fallbackToDisc(resumeTime, shouldPlay);
        toastStore.warning("暂无法加载该视频流，已切回音频模式");
      }
    });
  }

  function fallbackToDisc(resumeTime: number, shouldPlay: boolean) {
    pendingVideoSync = null;
    pendingSeek = null;
    videoLoading.value = false;
    videoShouldPlay = false;
    resetMediaElement(videoElement.value);
    stageMode.value = "disc";

    const track = currentTrack.value;
    element.volume = volume.value;
    element.muted = muted.value;
    if (!track) {
      playing.value = false;
      return;
    }

    const request = ++playbackRequest;
    function startAudio() {
      if (request !== playbackRequest || stageMode.value !== "disc") return;
      const url = trackStreamUrl(track!);
      if (!url) return;
      if (element.src !== url) {
        element.src = url;
      }
      const maxDur = Number.isFinite(element.duration) && element.duration > 0
        ? element.duration
        : track!.duration || resumeTime;
      const targetTime = Math.max(0, Math.min(resumeTime, maxDur || resumeTime));
      try { element.currentTime = targetTime; } catch { /* Ignored if metadata pending. */ }
      currentTime.value = targetTime;
      if (shouldPlay) {
        playAudioElement();
      } else {
        element.pause();
        playing.value = false;
      }
    }

    if (trackStreamUrl(track)) startAudio();
    else void initMediaUrls().then(startAudio).catch(() => {});
  }

  function setStageMode(mode: StageMode) {
    if (mode === "video" && !currentTrack.value?.bvid) {
      if (stageMode.value !== "disc") fallbackToDisc(currentTime.value, playing.value);
      return;
    }
    if (mode === stageMode.value) return;

    if (mode === "video") {
      const resumeTime = Number.isFinite(element.currentTime) && element.currentTime > 0
        ? element.currentTime
        : currentTime.value;
      const shouldPlay = playing.value || !element.paused;
      if (!element.paused) element.pause();
      element.muted = true;
      stageMode.value = "video";
      if (videoElement.value) {
        loadVideoForCurrentTrack(resumeTime, shouldPlay);
      } else {
        pendingVideoSync = { time: resumeTime, play: shouldPlay };
      }
    } else {
      const video = videoElement.value;
      const resumeTime = video && Number.isFinite(video.currentTime) && video.currentTime > 0
        ? video.currentTime
        : currentTime.value;
      const shouldPlay = playing.value || Boolean(video && !video.paused);
      fallbackToDisc(resumeTime, shouldPlay);
    }
  }

  const audioEvents = ["play", "pause", "ended", "timeupdate", "seeked", "durationchange", "volumechange", "emptied", "error"];
  const videoEvents = ["play", "pause", "ended", "timeupdate", "seeked", "durationchange", "volumechange", "emptied", "waiting", "canplay", "playing", "loadeddata"];

  function detachVideoListeners(video: HTMLVideoElement) {
    for (const ev of videoEvents) video.removeEventListener(ev, onVideoEvent);
    video.removeEventListener("ended", onVideoEnded);
    video.removeEventListener("error", onVideoError);
  }

  function attachVideoElement(el: HTMLVideoElement | null) {
    if (videoElement.value === el) return;
    if (videoElement.value) {
      detachVideoListeners(videoElement.value);
      resetMediaElement(videoElement.value);
    }
    videoElement.value = el;
    if (!el) return;

    el.crossOrigin = "anonymous";
    el.volume = volume.value;
    el.muted = muted.value;
    for (const ev of videoEvents) el.addEventListener(ev, onVideoEvent);
    el.addEventListener("ended", onVideoEnded);
    el.addEventListener("error", onVideoError);

    if (stageMode.value === "video" && currentTrack.value?.bvid) {
      const sync = pendingVideoSync ?? { time: currentTime.value, play: playing.value };
      pendingVideoSync = null;
      loadVideoForCurrentTrack(sync.time, sync.play);
    }
  }

  for (const event of audioEvents) element.addEventListener(event, onAudioEvent);
  element.addEventListener("ended", onAudioEnded);

  // ── 媒体会话 (Media Session API) ──────────────────
  function initMediaSession() {
    const session = navigator.mediaSession;
    if (!session) return () => {};
    const actions: [MediaSessionAction, MediaSessionActionHandler][] = [
      ["play", togglePlay],
      ["pause", () => activeMedia().pause()],
      ["previoustrack", prev],
      ["nexttrack", next],
    ];
    for (const [action, handler] of actions) {
      try { session.setActionHandler(action, handler); } catch { /* Unsupported action. */ }
    }
    const stop = watch(
      () => [currentTrack.value, coverImageUrl(currentTrack.value)] as const,
      ([track, cover]) => {
        if (typeof MediaMetadata === "undefined") return;
        session.metadata = track
          ? new MediaMetadata({
              title: track.title,
              artist: track.author,
              album: track.album,
              artwork: cover ? [{ src: cover }] : [],
            })
          : null;
      },
      { immediate: true },
    );
    return () => {
      stop();
      session.metadata = null;
      for (const [action] of actions) {
        try { session.setActionHandler(action, null); } catch { /* Unsupported action. */ }
      }
    };
  }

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

  // 当曲目切换为无 bvid 曲目时自动回退唱片模式
  watch(
    () => currentTrack.value?.bvid,
    (nextBvid) => {
      if (!nextBvid && stageMode.value === "video") {
        resetMediaElement(videoElement.value);
        pendingVideoSync = null;
        pendingSeek = null;
        videoLoading.value = false;
        stageMode.value = "disc";
        element.muted = muted.value;
      }
    },
  );

  // ── 队列与播控操作 ─────────────────────────────────
  function _buildShuffleOrder() {
    const indices = playlist.value.map((_, i) => i);
    const current = currentIndex.value;
    const rest = indices.filter((i) => i !== current);

    for (let i = rest.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [rest[i], rest[j]] = [rest[j], rest[i]];
    }

    shuffleOrder.value =
      current >= 0 && current < playlist.value.length ? [current, ...rest] : rest;
  }

  function toggleShuffle() {
    shuffle.value = !shuffle.value;
    if (shuffle.value) _buildShuffleOrder();
    else shuffleOrder.value = [];
  }

  function cycleRepeat() {
    if (repeatMode.value === "off") repeatMode.value = "all";
    else if (repeatMode.value === "all") repeatMode.value = "one";
    else repeatMode.value = "off";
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
    repeatMode.value = mode === "sequence" ? "off" : mode;
  }

  /** 批量添加曲目到播放队列，返回实际新增数量 */
  function addTracks(tracks: Track[], autoPlay = true): number {
    const existingIds = new Set(playlist.value.map((t) => t.id));
    const newTracks = tracks.filter((track) => {
      if (existingIds.has(track.id)) return false;
      existingIds.add(track.id);
      return true;
    });
    if (newTracks.length === 0) return 0;

    playlist.value = [...playlist.value, ...newTracks];

    if (autoPlay && !currentTrack.value) {
      currentIndex.value = playlist.value.length - newTracks.length;
      playIndex(currentIndex.value);
    }

    if (shuffle.value) _buildShuffleOrder();
    return newTracks.length;
  }

  /** 播放指定索引的曲目 */
  function playIndex(idx: number) {
    if (idx < 0 || idx >= playlist.value.length) return;
    currentIndex.value = idx;
    const track = playlist.value[idx];
    currentTrack.value = track;

    // 若新曲目无 bvid，强制切回唱片模式
    if (!track.bvid && stageMode.value === "video") {
      resetMediaElement(videoElement.value);
      pendingVideoSync = null;
      pendingSeek = null;
      videoLoading.value = false;
      stageMode.value = "disc";
    }

    playing.value = false;
    currentTime.value = 0;
    duration.value = track.duration;

    if (stageMode.value === "video" && track.bvid) {
      if (!element.paused) element.pause();
      element.muted = true;
      historyStore.addTrack(track);
      if (videoElement.value) {
        loadVideoForCurrentTrack(0, true);
      } else {
        pendingVideoSync = { time: 0, play: true };
      }
      return;
    }

    const request = ++playbackRequest;
    function playSource() {
      if (request !== playbackRequest || stageMode.value !== "disc") return;
      const url = trackStreamUrl(track);
      if (!url) return;
      element.src = url;
      playAudioElement();
      historyStore.addTrack(track);
    }
    if (!element.paused) element.pause();
    if (trackStreamUrl(track)) playSource();
    else {
      resetSource();
      void initMediaUrls().then(playSource).catch(() => {});
    }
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
    const mediaEl = activeMedia();
    if (playing.value) {
      videoShouldPlay = false;
      mediaEl.pause();
    } else if (currentTrack.value) {
      if (stageMode.value === "video") {
        if (videoElement.value?.getAttribute("src")) {
          videoShouldPlay = true;
          void videoElement.value.play().catch(() => {});
        } else {
          loadVideoForCurrentTrack(currentTime.value, true);
        }
      } else if (element.getAttribute("src")) {
        playAudioElement();
      } else {
        playIndex(currentIndex.value);
      }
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
        activeMedia().pause();
      }
      return;
    }

    if (sequentialHasNext.value) {
      playIndex(currentIndex.value + 1);
    } else if (repeatMode.value === "all") {
      playIndex(0);
    } else {
      activeMedia().pause();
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
        activeMedia().pause();
      }
      return;
    }

    if (sequentialHasPrev.value) {
      playIndex(currentIndex.value - 1);
    } else if (repeatMode.value === "all") {
      playIndex(playlist.value.length - 1);
    } else {
      activeMedia().pause();
    }
  }

  function seek(seconds: number) {
    const target = Math.max(0, Math.min(seconds, duration.value || 0));
    activeMedia().currentTime = target;
  }

  function setVolume(v: number) {
    const clamped = Math.max(0, Math.min(1, v));
    volume.value = clamped;
    element.volume = clamped;
    if (videoElement.value) videoElement.value.volume = clamped;
  }

  function toggleMute() {
    const nextMuted = !muted.value;
    muted.value = nextMuted;
    if (stageMode.value === "video") {
      element.muted = true;
      if (videoElement.value) videoElement.value.muted = nextMuted;
    } else {
      element.muted = nextMuted;
      if (videoElement.value) videoElement.value.muted = nextMuted;
    }
  }

  function removeTrack(trackId: string) {
    const idx = playlist.value.findIndex((t) => t.id === trackId);
    if (idx < 0) return;

    playlist.value = playlist.value.filter((t) => t.id !== trackId);

    if (idx < currentIndex.value) {
      currentIndex.value--;
    } else if (idx === currentIndex.value) {
      if (playlist.value.length === 0) {
        playbackRequest++;
        currentTrack.value = null;
        currentIndex.value = -1;
        stageMode.value = "disc";
        resetSource();
      } else {
        const newIdx = Math.min(idx, playlist.value.length - 1);
        playIndex(newIdx);
      }
    }

    if (shuffle.value) _buildShuffleOrder();
  }

  function isInQueue(target: { id?: string; bvid?: string; cid?: number } | null | undefined): boolean {
    if (!target) return false;
    return playlist.value.some((item) => {
      if (target.id && item.id === target.id) return true;
      if (!target.bvid || item.bvid !== target.bvid) return false;
      if (target.cid && target.cid > 0) return item.cid === target.cid;
      return !item.cid;
    });
  }

  function clearQueue() {
    playbackRequest++;
    playlist.value = [];
    currentTrack.value = null;
    currentIndex.value = -1;
    stageMode.value = "disc";
    resetSource();
  }

  /** 仅停止播放并释放媒体资源，保留已持久化的播放队列 */
  function disposeAudio() {
    playbackRequest++;
    stageMode.value = "disc";
    resetSource();
  }

  onScopeDispose(() => {
    playbackRequest++;
    element.removeEventListener("ended", onAudioEnded);
    for (const event of audioEvents) element.removeEventListener(event, onAudioEvent);
    if (videoElement.value) detachVideoListeners(videoElement.value);
    resetSource();
    visualizer.dispose();
  });

  return {
    initMediaSession,
    audio,
    stageMode,
    videoLoading,
    setStageMode,
    attachVideoElement,
    currentTrack,
    playlist,
    currentIndex,
    shuffle,
    repeatMode,
    playbackMode,
    playing,
    currentTime,
    progress,
    duration,
    volume,
    muted,
    hasNext,
    hasPrev,
    isPlaying,
    isInQueue,
    toggleShuffle,
    cycleRepeat,
    setPlaybackMode,
    addTracks,
    playIndex,
    playTrack,
    togglePlay,
    next,
    prev,
    seek,
    setVolume,
    toggleMute,
    removeTrack,
    clearQueue,
    disposeAudio,
  };
});
