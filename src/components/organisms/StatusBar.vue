<script setup lang="ts">
import { computed, ref } from "vue";
import { useSystemStore } from "@/stores/system";
import { useLibraryStore } from "@/stores/library";
import { useDownloadStore } from "@/stores/download";
import { useToastStore } from "@/stores/toast";

const system = useSystemStore();
const library = useLibraryStore();
const downloads = useDownloadStore();
const toast = useToastStore();

const queueOpen = ref(false);
const jobs = computed(() =>
  [...downloads.jobs.values()].sort((a, b) => b.createdAt.localeCompare(a.createdAt)),
);
const labels = {
  queued: "排队中",
  downloading: "下载中",
  transcoding: "转码中",
  completed: "已完成",
  failed: "失败",
  cancelled: "已取消",
};

async function togglePower() {
  try {
    await system.applySettings({ lowPowerMode: !system.lowPowerMode });
  } catch {
    toast.error("无法保存低功耗设置");
  }
}

async function changeJob(action: () => Promise<unknown>) {
  try {
    await action();
  } catch {
    toast.error("无法更新下载任务");
  }
}
</script>

<template>
  <footer class="status-bar glass-bar select-none">
    <span class="status-item" :class="{ ready: system.health?.mediaServerReady }">
      <span class="engine-dot" :class="{ ready: system.health?.mediaServerReady }" aria-hidden="true" />
      <span>{{ system.health?.mediaServerReady ? '媒体引擎就绪' : '媒体引擎未就绪' }}</span>
    </span>

    <span class="sep" aria-hidden="true" />

    <span class="status-item tabular-nums">
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M6.5 11.8a1.7 1.7 0 1 1-3.4 0 1.7 1.7 0 0 1 3.4 0Zm0 0V4.4l6.5-1.3v7.2" />
        <circle cx="11.3" cy="10.3" r="1.7" />
      </svg>
      <span>曲库 {{ library.total }} 首</span>
    </span>

    <button
      class="status-btn"
      :class="{ active: queueOpen || downloads.activeCount > 0 }"
      :aria-expanded="queueOpen"
      aria-controls="download-queue"
      @click="queueOpen = !queueOpen"
    >
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M8 3v6.8M5.2 7.2 8 10l2.8-2.8M3.2 12.6h9.6" />
      </svg>
      <span class="tabular-nums">下载 {{ downloads.activeCount }}</span>
    </button>

    <div class="right-group">
      <button
        class="status-btn"
        :class="{ active: system.lowPowerMode }"
        :disabled="!system.settings"
        :aria-pressed="system.lowPowerMode"
        @click="togglePower"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M9 2.2 4.2 8.8H8L7 13.8l4.8-6.6H8L9 2.2Z" />
        </svg>
        <span>低功耗 {{ system.lowPowerMode ? '开' : '关' }}</span>
      </button>

      <span v-if="system.appInfo" class="version-tag tabular-nums">v{{ system.appInfo.version }}</span>
    </div>

    <!-- 下载任务抽屉 -->
    <section
      v-if="queueOpen"
      id="download-queue"
      class="download-queue glass-panel-strong thin-scroll"
      aria-label="下载任务"
    >
      <header class="queue-header">
        <div class="queue-title">
          <h2>下载任务</h2>
          <span class="queue-count tabular-nums">{{ jobs.length }}</span>
        </div>
        <button class="queue-close" aria-label="关闭下载列表" @click="queueOpen = false">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
            <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
          </svg>
        </button>
      </header>

      <p v-if="!jobs.length" class="queue-empty">暂无下载任务</p>

      <ul v-else class="queue-list">
        <li v-for="job in jobs" :key="job.id" class="queue-job">
          <div class="job-top">
            <span class="job-name" :title="job.track?.title ?? job.bvid">{{ job.track?.title ?? job.bvid }}</span>
            <span class="job-status tabular-nums" :class="job.status">
              {{ labels[job.status] }} {{ Math.round(job.progress) }}%
            </span>
            <button
              v-if="job.status === 'failed' || job.status === 'cancelled'"
              class="job-btn danger"
              @click="changeJob(() => downloads.retry(job.id))"
            >重试</button>
            <button
              v-else-if="job.status !== 'completed'"
              class="job-btn"
              @click="changeJob(() => downloads.cancel(job.id))"
            >取消</button>
          </div>

          <div class="job-bar" aria-hidden="true">
            <span
              class="job-fill"
              :class="job.status"
              :style="{ width: `${Math.min(100, Math.max(0, job.progress))}%` }"
            />
          </div>

          <p v-if="job.error" class="job-error">{{ job.error }}</p>
        </li>
      </ul>
    </section>
  </footer>
</template>

<style scoped>
.status-bar {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  height: 28px;
  padding: 0 14px;
  border: 0;
  border-top: 1px solid var(--border-subtle);
  font-size: 11px;
  color: var(--fg-muted);
}

.status-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  white-space: nowrap;
}

.status-item svg,
.status-btn svg {
  width: 12px;
  height: 12px;
  flex-shrink: 0;
}

.status-item.ready {
  color: var(--fg-secondary);
}

.engine-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #556175;
}

.engine-dot.ready {
  background: var(--accent);
  box-shadow: 0 0 6px rgba(74, 212, 180, 0.55);
}

.sep {
  width: 1px;
  height: 11px;
  background: var(--border-subtle);
}

.status-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 20px;
  padding: 0 7px;
  border-radius: 5px;
  color: var(--fg-muted);
  background: transparent;
  transition: color 0.14s, background-color 0.14s;
  white-space: nowrap;
}

.status-btn:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.status-btn.active {
  color: var(--accent-soft);
  background: var(--accent-dim);
}

.status-btn:disabled {
  opacity: 0.45;
}

.right-group {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.version-tag {
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
}

/* Download queue popover */
.download-queue {
  position: absolute;
  bottom: calc(100% + 8px);
  left: 12px;
  z-index: 40;
  width: min(410px, calc(100vw - 24px));
  max-height: 50vh;
  overflow-y: auto;
  padding: 12px;
  background: rgba(16, 20, 30, 0.96);
  border: 1px solid var(--border-default);
}

.queue-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}

.queue-title {
  display: flex;
  align-items: center;
  gap: 6px;
}

.queue-title h2 {
  font-size: 13px;
  font-weight: 600;
  color: var(--fg-primary);
}

.queue-count {
  padding: 1px 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-secondary);
}

.queue-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  color: var(--fg-muted);
}

.queue-close svg {
  width: 13px;
  height: 13px;
}

.queue-close:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

.queue-empty {
  padding: 16px 0 8px;
  text-align: center;
  color: var(--fg-muted);
  font-size: 12px;
}

.queue-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.queue-job {
  padding: 8px 0;
  border-top: 1px solid var(--border-subtle);
}

.job-top {
  display: flex;
  align-items: center;
  gap: 8px;
}

.job-name {
  flex: 1;
  min-width: 0;
  font-size: 12px;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.job-status {
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 10.5px;
  color: var(--fg-secondary);
}

.job-status.completed {
  color: var(--accent-soft);
}

.job-status.failed {
  color: var(--color-danger);
}

.job-btn {
  flex-shrink: 0;
  padding: 2px 7px;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.04);
  font-size: 10.5px;
  color: var(--fg-secondary);
}

.job-btn:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.09);
}

.job-btn.danger {
  color: var(--color-danger);
  border-color: rgba(240, 113, 120, 0.28);
  background: var(--color-danger-dim);
}

.job-bar {
  margin-top: 6px;
  height: 3px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.08);
  overflow: hidden;
}

.job-fill {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--accent);
  transition: width 0.25s var(--ease-out);
}

.job-fill.failed,
.job-fill.cancelled {
  background: var(--color-danger);
}

.job-error {
  margin-top: 4px;
  font-size: 11px;
  color: var(--color-danger);
  word-break: break-word;
}
</style>
