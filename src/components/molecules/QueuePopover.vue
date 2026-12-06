<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { usePlayerStore } from "@/stores/player";

const player = usePlayerStore();
const open = ref(false);
const host = ref<HTMLElement | null>(null);

function formatDuration(seconds: number) {
  if (!seconds || !Number.isFinite(seconds) || seconds < 0) return "0:00";
  return `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
}

function onOutsidePointerDown(event: MouseEvent) {
  if (!open.value) return;
  if (host.value && !host.value.contains(event.target as Node)) {
    open.value = false;
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && open.value) {
    open.value = false;
  }
}

onMounted(() => {
  document.addEventListener("pointerdown", onOutsidePointerDown);
  window.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  document.removeEventListener("pointerdown", onOutsidePointerDown);
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div ref="host" class="queue-wrap">
    <button
      type="button"
      class="queue-trigger"
      data-testid="queue-button"
      title="播放队列"
      aria-label="播放队列"
      :aria-expanded="open"
      aria-controls="playback-queue"
      :class="{ active: open }"
      @click="open = !open"
    >
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M2.5 4.2h8M2.5 8h6M2.5 11.8h6" />
        <path d="M11.5 7.2v4.3a1.25 1.25 0 1 1-1.25-1.25" />
        <path d="M11.5 7.2 14 6.5" />
      </svg>
      <span>队列</span>
      <span v-if="player.playlist.length" class="queue-badge tabular-nums">{{ player.playlist.length }}</span>
    </button>

    <section
      v-if="open"
      id="playback-queue"
      class="queue-drawer glass-panel-strong"
      role="region"
      aria-label="播放队列"
    >
      <header class="drawer-header">
        <div class="header-left">
          <h3>播放队列</h3>
          <span class="total-pill tabular-nums">{{ player.playlist.length }}</span>
        </div>
        <div class="header-right">
          <button
            type="button"
            class="clear-btn"
            data-testid="clear-queue"
            :disabled="!player.playlist.length"
            @click="player.clearQueue()"
          >
            清空队列
          </button>
          <button
            type="button"
            class="close-btn"
            aria-label="关闭播放队列"
            @click="open = false"
          >
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
              <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
            </svg>
          </button>
        </div>
      </header>

      <div v-if="!player.playlist.length" class="queue-empty">
        <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3.5 5.5h9M3.5 10h6.5M3.5 14.5h6.5" />
          <path d="M14.5 8.5v5.5a1.5 1.5 0 1 1-1.5-1.5" />
        </svg>
        <span>播放队列为空</span>
      </div>

      <ul v-else class="queue-list thin-scroll" aria-label="队列曲目">
        <li
          v-for="(track, index) in player.playlist"
          :key="track.id"
          class="queue-item"
          :class="{ current: index === player.currentIndex }"
        >
          <button
            type="button"
            class="item-main"
            :data-queue-index="index"
            @click="player.playIndex(index)"
          >
            <span
              v-if="index === player.currentIndex"
              class="eq-bars"
              :class="{ paused: !player.isPlaying }"
              aria-hidden="true"
            >
              <i /><i /><i />
            </span>
            <span v-else class="item-idx tabular-nums">{{ index + 1 }}</span>

            <span class="item-copy">
              <span class="item-title">{{ track.title }}</span>
              <small class="item-author">{{ track.author || '未知艺术家' }}</small>
            </span>
          </button>

          <span class="item-dur tabular-nums">{{ formatDuration(track.duration) }}</span>

          <button
            type="button"
            class="remove-btn"
            data-remove-queue
            :aria-label="`从队列移出 ${track.title}`"
            title="从队列移出"
            @click="player.removeTrack(track.id)"
          >
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
              <path d="M5 5l6 6M11 5l-6 6" />
            </svg>
          </button>
        </li>
      </ul>
    </section>
  </div>
</template>

<style scoped>
.queue-wrap {
  position: relative;
  display: inline-flex;
  align-items: center;
}

.queue-trigger {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 26px;
  padding: 0 8px;
  border-radius: 7px;
  border: 1px solid transparent;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-secondary);
  background: transparent;
  white-space: nowrap;
  transition: color 0.16s var(--ease-out), background-color 0.16s var(--ease-out), border-color 0.16s var(--ease-out);
}

.queue-trigger svg {
  width: 13px;
  height: 13px;
  flex-shrink: 0;
}

.queue-trigger:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.queue-trigger.active {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.24);
}

.queue-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  height: 15px;
  padding: 0 4px;
  border-radius: 999px;
  background: rgba(74, 212, 180, 0.18);
  color: var(--accent-bright);
  font-family: var(--font-mono);
  font-size: 9.5px;
  font-weight: 600;
}

/* Popover drawer */
.queue-drawer {
  position: absolute;
  bottom: calc(100% + 12px);
  right: 0;
  z-index: 40;
  width: min(340px, calc(100vw - 32px));
  max-height: min(360px, 52vh);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: 12px;
  background: rgba(16, 20, 30, 0.96);
  border: 1px solid var(--border-default);
}

.drawer-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.header-left,
.header-right {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.header-left h3 {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--fg-primary);
}

.total-pill {
  padding: 1px 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-subtle);
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-secondary);
}

.clear-btn {
  height: 22px;
  padding: 0 7px;
  border-radius: 5px;
  border: 1px solid transparent;
  font-size: 11px;
  color: var(--fg-muted);
  background: transparent;
  transition: color 0.14s, background-color 0.14s;
}

.clear-btn:hover:not(:disabled) {
  color: var(--color-danger);
  background: var(--color-danger-dim);
}

.clear-btn:disabled {
  opacity: 0.35;
}

.close-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 5px;
  color: var(--fg-muted);
}

.close-btn svg {
  width: 12.5px;
  height: 12.5px;
}

.close-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.queue-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 28px 16px;
  color: var(--fg-muted);
  font-size: 12px;
}

.queue-empty svg {
  width: 22px;
  height: 22px;
  opacity: 0.45;
}

.queue-list {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
  list-style: none;
  margin: 0;
  padding: 5px 6px 6px;
}

.queue-item {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 4px;
  border-radius: 8px;
  transition: background-color 0.14s;
}

.queue-item:hover {
  background: rgba(255, 255, 255, 0.05);
}

.queue-item.current {
  background: linear-gradient(90deg, rgba(74, 212, 180, 0.14) 0%, rgba(74, 212, 180, 0.05) 100%);
}

.item-main {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1;
  min-width: 0;
  padding: 6px 2px;
  text-align: left;
  background: transparent;
  border: 0;
}

.item-idx {
  width: 16px;
  text-align: center;
  font-family: var(--font-mono);
  font-size: 10.5px;
  color: var(--fg-muted);
  flex-shrink: 0;
}

.eq-bars {
  display: inline-flex;
  align-items: flex-end;
  justify-content: center;
  gap: 2px;
  width: 16px;
  height: 11px;
  flex-shrink: 0;
}

.eq-bars i {
  display: block;
  width: 2.2px;
  height: 100%;
  border-radius: 2px;
  background: var(--accent);
  transform-origin: bottom;
  animation: eq-bar 0.85s ease-in-out infinite;
}

.eq-bars i:nth-child(2) {
  animation-delay: 0.22s;
  animation-duration: 0.72s;
}

.eq-bars i:nth-child(3) {
  animation-delay: 0.42s;
  animation-duration: 0.94s;
}

.eq-bars.paused i {
  animation: none;
  transform: scaleY(0.45);
  opacity: 0.75;
}

.item-copy {
  display: block;
  min-width: 0;
  flex: 1;
}

.item-title {
  display: block;
  font-size: 12px;
  font-weight: 500;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.queue-item.current .item-title {
  color: var(--accent-soft);
}

.item-author {
  display: block;
  margin-top: 1px;
  font-size: 10.5px;
  color: var(--fg-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-dur {
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
}

.remove-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 5px;
  color: var(--fg-muted);
  background: transparent;
  flex-shrink: 0;
  transition: color 0.14s, background-color 0.14s;
}

.remove-btn svg {
  width: 12px;
  height: 12px;
}

.remove-btn:hover {
  color: var(--color-danger);
  background: var(--color-danger-dim);
}
</style>
