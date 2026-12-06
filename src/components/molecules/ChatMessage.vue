<script setup lang="ts">
import { computed } from "vue";
import TrackCard from "./TrackCard.vue";
import { cloudTrack, type ChatMessage as ChatMessageType, type Track } from "@/types";
import { usePlayerStore } from "@/stores/player";
import { useDownloadStore } from "@/stores/download";
import { useToastStore } from "@/stores/toast";

const props = defineProps<{
  message: ChatMessageType;
}>();

const player = usePlayerStore();
const downloads = useDownloadStore();
const toast = useToastStore();

const timeLabel = computed(() => {
  const d = new Date(props.message.timestamp);
  return d.toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit" });
});

const contentParts = computed(() => {
  const text = props.message.content;
  const parts: { type: "text" | "code"; content: string }[] = [];

  const fenceRegex = /```(\w*)\n([\s\S]*?)```/g;
  let lastIdx = 0;
  let match;

  while ((match = fenceRegex.exec(text)) !== null) {
    if (match.index > lastIdx) {
      parts.push({ type: "text", content: text.slice(lastIdx, match.index) });
    }
    parts.push({ type: "code", content: match[2] });
    lastIdx = match.index + match[0].length;
  }

  if (lastIdx < text.length) {
    parts.push({ type: "text", content: text.slice(lastIdx) });
  }

  return parts.length > 0 ? parts : [{ type: "text", content: text }];
});

const playableCandidates = computed<Track[]>(() => {
  const list = props.message.trackCandidates ?? [];
  const out: Track[] = [];
  for (const tc of list) {
    const bvid = tc.bvid || tc.track?.bvid || "";
    const job = bvid
      ? [...downloads.jobs.values()]
          .filter((item) => item.bvid === bvid)
          .sort((a, b) => b.createdAt.localeCompare(a.createdAt))[0]
      : undefined;
    const local = tc.track ?? job?.track;
    const playable =
      local ??
      (props.message.mode === "cloud" && bvid
        ? cloudTrack({ ...tc, bvid })
        : undefined);
    if (playable) out.push(playable);
  }
  return out;
});

const allInQueue = computed(
  () => playableCandidates.value.length > 0 && playableCandidates.value.every((t) => player.isInQueue(t)),
);

function enqueueAll() {
  if (!playableCandidates.value.length) return;
  const added = player.addTracks(playableCandidates.value, false);
  if (added > 0) {
    toast.success(`已加入 ${added} 首到播放队列（队列共 ${player.playlist.length} 首）`);
  } else {
    toast.info("推荐曲目均已在播放队列中");
  }
}
</script>

<template>
  <div
    class="msg-row"
    :class="{
      'is-user': message.role === 'operator',
      'is-agent': message.role === 'agent',
      'is-tool': message.role === 'tool',
      'is-system': message.role === 'system',
    }"
  >
    <!-- 用户消息 -->
    <div v-if="message.role === 'operator'" class="user-bubble">
      <div class="bubble-body">{{ message.content }}</div>
      <div class="bubble-time">{{ timeLabel }}</div>
    </div>

    <!-- AI 消息 -->
    <div v-else-if="message.role === 'agent'" class="agent-block">
      <div v-if="message.content" class="agent-bubble">
        <div class="agent-meta">
          <span class="agent-tag">拾音 AI</span>
          <span class="bubble-time">{{ timeLabel }}</span>
        </div>
        <template v-for="(part, i) in contentParts" :key="i">
          <pre v-if="part.type === 'code'" class="code-block"><code>{{ part.content }}</code></pre>
          <div v-else class="bubble-body">{{ part.content }}</div>
        </template>
      </div>

      <div v-if="message.trackCandidates && message.trackCandidates.length > 0" class="cards-section">
        <div class="cards-toolbar">
          <span class="cards-summary tabular-nums">推荐曲目 · {{ message.trackCandidates.length }} 首</span>
          <button
            v-if="playableCandidates.length > 0"
            type="button"
            class="enqueue-all-btn"
            :class="{ done: allInQueue }"
            data-enqueue-all
            @click="enqueueAll"
          >
            <svg v-if="allInQueue" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
            </svg>
            <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M2.5 4.5h7.5M2.5 8h5.5M2.5 11.5h5.5M12 8.5v4.5M9.75 10.75h4.5" />
            </svg>
            <span>{{ allInQueue ? '已全部加入' : '全部加入队列' }}</span>
          </button>
        </div>

        <div class="cards-stack">
          <TrackCard
            v-for="(tc, idx) in message.trackCandidates"
            :key="idx"
            :track="tc"
            :mode="message.mode"
          />
        </div>
      </div>
    </div>

    <!-- 工具状态条 -->
    <div v-else-if="message.role === 'tool'" class="tool-pill">
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m4.5 5.5 2.5 2.5-2.5 2.5M8.5 10.5h3" />
      </svg>
      <span>{{ message.content }}</span>
    </div>

    <!-- 系统消息 -->
    <div v-else-if="message.role === 'system'" class="system-pill">
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="8" cy="8" r="5.8" />
        <path d="M8 5.4v3.1M8 10.7h.01" />
      </svg>
      <span>{{ message.content }}</span>
    </div>
  </div>
</template>

<style scoped>
.msg-row {
  display: flex;
  margin-bottom: 10px;
}

.msg-row.is-user {
  justify-content: flex-end;
}

.msg-row.is-agent,
.msg-row.is-tool {
  justify-content: flex-start;
}

.msg-row.is-system {
  justify-content: center;
}

.user-bubble {
  max-width: 86%;
  padding: 8px 11px 6px;
  border-radius: 12px 12px 4px 12px;
  background: linear-gradient(180deg, rgba(74, 212, 180, 0.2) 0%, rgba(74, 212, 180, 0.12) 100%);
  border: 1px solid rgba(74, 212, 180, 0.28);
  color: var(--fg-primary);
  font-size: 12.5px;
  line-height: 1.5;
}

.user-bubble .bubble-time {
  text-align: right;
  margin-top: 3px;
}

.agent-block {
  width: 100%;
  max-width: 96%;
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.agent-bubble {
  padding: 9px 11px;
  border-radius: 12px 12px 12px 4px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-subtle);
  color: var(--fg-primary);
  font-size: 12.5px;
  line-height: 1.55;
}

.agent-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 4px;
}

.agent-tag {
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.03em;
  color: var(--accent-soft);
}

.bubble-body {
  white-space: pre-wrap;
  word-break: break-word;
}

.bubble-time {
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--fg-muted);
}

.code-block {
  margin: 6px 0;
  padding: 8px 10px;
  border-radius: 8px;
  background: rgba(7, 9, 14, 0.85);
  border: 1px solid var(--border-subtle);
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1.5;
  color: var(--fg-secondary);
  overflow-x: auto;
}

.cards-section {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.cards-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 2px 2px 0;
}

.cards-summary {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--fg-muted);
}

.enqueue-all-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 22px;
  padding: 0 8px;
  border-radius: 6px;
  border: 1px solid rgba(74, 212, 180, 0.24);
  background: var(--accent-dim);
  color: var(--accent-soft);
  font-size: 10.5px;
  font-weight: 550;
  transition: background-color 0.14s, border-color 0.14s, color 0.14s;
}

.enqueue-all-btn svg {
  width: 11.5px;
  height: 11.5px;
}

.enqueue-all-btn:hover {
  background: var(--accent-dim-hover);
  color: var(--accent-bright);
}

.enqueue-all-btn.done {
  color: var(--accent);
  background: rgba(74, 212, 180, 0.1);
  border-color: rgba(74, 212, 180, 0.2);
}

.cards-stack {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.tool-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 92%;
  padding: 4px 9px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.035);
  border: 1px solid var(--border-subtle);
  font-family: var(--font-mono);
  font-size: 10.5px;
  color: var(--fg-muted);
}

.tool-pill svg {
  width: 12px;
  height: 12px;
  color: var(--accent);
  flex-shrink: 0;
}

.system-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 95%;
  padding: 5px 11px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.045);
  border: 1px solid var(--border-subtle);
  font-size: 11px;
  color: var(--fg-secondary);
}

.system-pill svg {
  width: 12.5px;
  height: 12.5px;
  color: var(--color-info);
  flex-shrink: 0;
}
</style>
