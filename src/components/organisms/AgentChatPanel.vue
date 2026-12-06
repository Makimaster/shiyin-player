<script setup lang="ts">
import { computed, ref, watch, nextTick } from "vue";
import { useAgentStore } from "@/stores/agent";
import { useSystemStore } from "@/stores/system";
import { usePlayerStore } from "@/stores/player";
import ChatMessage from "@/components/molecules/ChatMessage.vue";
import CommandInput from "@/components/molecules/CommandInput.vue";
import GlowDot from "@/components/atoms/GlowDot.vue";

const agentStore = useAgentStore();
const systemStore = useSystemStore();
const playerStore = usePlayerStore();

const messageListRef = ref<HTMLElement | null>(null);

const activeModel = computed(
  () => systemStore.settings?.effectiveModel || systemStore.health?.aiModel || "",
);

const suggestions = computed(() =>
  systemStore.mode === "cloud"
    ? [
        "搜索适合深夜听的纯音乐",
        "找几首林俊杰的现场版本",
        "推荐一些日系 City Pop",
      ]
    : [
        "来点适合专注工作的轻音乐",
        "看看曲库里偏舒缓的歌",
        "推荐三首适合夜晚循环的曲目",
      ],
);

function scrollToBottom() {
  nextTick(() => {
    const el = messageListRef.value;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  });
}

watch(
  () => [
    agentStore.messages.length,
    agentStore.messages.at(-1)?.content,
    agentStore.messages.at(-1)?.trackCandidates?.length,
    agentStore.loading,
  ],
  () => scrollToBottom(),
);

function onSend(text: string) {
  agentStore.send(text, systemStore.mode);
}

function onCancel() {
  agentStore.cancel();
}
</script>

<template>
  <div class="agent-panel glass-panel-strong flex h-full flex-col overflow-hidden select-none">
    <!-- 顶部栏 -->
    <header class="agent-header">
      <div class="header-left">
        <span class="ai-badge" aria-hidden="true">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 2.2c.5 2.8 2.1 4.4 4.8 4.8-2.7.5-4.3 2.1-4.8 4.8-.5-2.7-2.1-4.3-4.8-4.8 2.7-.4 4.3-2 4.8-4.8Z" />
          </svg>
        </span>
        <div class="title-stack">
          <div class="title-row">
            <h2>AI 控制台</h2>
            <span class="mode-chip" :class="{ cloud: systemStore.mode === 'cloud' }">
              {{ systemStore.mode === 'cloud' ? '云端' : '本地' }}
            </span>
          </div>
          <div class="sub-meta">
            <GlowDot :color="agentStore.loading ? 'amber' : 'primary'" :size="5" :pulse="agentStore.loading" />
            <span class="status-text" :title="agentStore.status || activeModel">
              {{ agentStore.loading ? (agentStore.status || '思考中') : (activeModel || '就绪') }}
            </span>
          </div>
        </div>
      </div>

      <button
        type="button"
        class="clear-chat-btn"
        data-clear-chat
        title="清空对话"
        aria-label="清空对话"
        :disabled="agentStore.loading || agentStore.messages.length === 0"
        @click="agentStore.clear()"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 4.5h10M6.2 4.5V3.3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.2M4.4 4.5l.6 8.2a1 1 0 0 0 1 .9h4a1 1 0 0 0 1-.9l.6-8.2" />
        </svg>
        <span>清空对话</span>
      </button>
    </header>

    <!-- 消息列表 -->
    <div ref="messageListRef" class="message-list thin-scroll">
      <!-- 空状态与精选提示词 -->
      <div
        v-if="agentStore.messages.length === 0 && !agentStore.loading"
        class="empty-state"
      >
        <div class="empty-emblem" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 3.5c.7 4.1 3.4 6.8 7.5 7.5-4.1.7-6.8 3.4-7.5 7.5-.7-4.1-3.4-6.8-7.5-7.5 4.1-.7 6.8-3.4 7.5-7.5Z" />
            <path d="M18.5 16.5v3M17 18h3" />
          </svg>
        </div>
        <h3>拾音 AI 音乐助手</h3>
        <p>
          {{
            systemStore.mode === 'cloud'
              ? '云端模式支持 B 站检索、试听推荐与音频下载'
              : '本地模式可检索你的曲库并按氛围推荐曲目'
          }}
        </p>

        <div class="prompt-chips">
          <button
            v-for="prompt in suggestions"
            :key="prompt"
            type="button"
            class="prompt-chip"
            @click="onSend(prompt)"
          >
            <span>{{ prompt }}</span>
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M4.5 11.5 11.5 4.5M6 4.5h5.5V10" />
            </svg>
          </button>
        </div>
      </div>

      <!-- 消息记录 -->
      <ChatMessage
        v-for="msg in agentStore.messages"
        :key="msg.id"
        :message="msg"
      />

      <!-- 思考指示器 -->
      <div
        v-if="
          agentStore.loading &&
          agentStore.messages.length > 0 &&
          agentStore.messages[agentStore.messages.length - 1]?.role !== 'agent'
        "
        class="thinking-pill"
      >
        <span class="dots" aria-hidden="true">
          <i /><i /><i />
        </span>
        <span>{{ agentStore.status || '思考中' }}…</span>
      </div>
    </div>

    <!-- 底部输入区 -->
    <div class="agent-footer">
      <CommandInput
        :busy="agentStore.loading"
        :placeholder="
          systemStore.mode === 'cloud'
            ? '输入歌名、BV号或想听的氛围…'
            : '在曲库中搜索或描述想听的风格…'
        "
        @submit="onSend"
        @cancel="onCancel"
      />

      <div v-if="playerStore.currentTrack" class="now-playing-strip">
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true">
          <path d="M3 9.5v-3M6 12V4M9 10.5v-5M12 9v-2" />
        </svg>
        <span class="strip-text">
          {{ playerStore.currentTrack.title }} · {{ playerStore.currentTrack.author }}
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.agent-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.ai-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: var(--accent-dim);
  border: 1px solid rgba(74, 212, 180, 0.24);
  color: var(--accent-soft);
  flex-shrink: 0;
}

.ai-badge svg {
  width: 14px;
  height: 14px;
}

.title-stack {
  min-width: 0;
}

.title-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.title-row h2 {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--fg-primary);
  line-height: 1.2;
}

.mode-chip {
  display: inline-flex;
  align-items: center;
  height: 17px;
  padding: 0 6px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 500;
  color: var(--fg-secondary);
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-subtle);
}

.mode-chip.cloud {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.24);
}

.sub-meta {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 2px;
  min-width: 0;
}

.status-text {
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--fg-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.clear-chat-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  height: 24px;
  padding: 0 8px;
  border-radius: 6px;
  border: 1px solid transparent;
  font-size: 11px;
  font-weight: 500;
  color: var(--fg-muted);
  background: transparent;
  flex-shrink: 0;
  white-space: nowrap;
  transition: color 0.15s, background-color 0.15s, border-color 0.15s;
}

.clear-chat-btn svg {
  width: 12.5px;
  height: 12.5px;
}

.clear-chat-btn:hover:not(:disabled) {
  color: var(--color-danger);
  background: var(--color-danger-dim);
  border-color: rgba(240, 113, 120, 0.24);
}

.clear-chat-btn:disabled {
  opacity: 0.35;
}

/* Messages */
.message-list {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
  padding: 12px 11px 8px;
  user-select: text;
}

.empty-state {
  min-height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 14px 8px;
}

.empty-emblem {
  width: 42px;
  height: 42px;
  border-radius: 12px;
  display: grid;
  place-items: center;
  color: var(--accent-soft);
  background: radial-gradient(circle at 30% 30%, rgba(74, 212, 180, 0.2), rgba(74, 212, 180, 0.05));
  border: 1px solid rgba(74, 212, 180, 0.22);
  margin-bottom: 10px;
}

.empty-emblem svg {
  width: 20px;
  height: 20px;
}

.empty-state h3 {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--fg-primary);
}

.empty-state p {
  margin-top: 4px;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--fg-muted);
  max-width: 240px;
}

.prompt-chips {
  margin-top: 14px;
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.prompt-chip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 8px 10px;
  border-radius: 9px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--fg-secondary);
  font-size: 11.5px;
  text-align: left;
  transition: background-color 0.16s var(--ease-out), border-color 0.16s var(--ease-out), color 0.16s var(--ease-out);
}

.prompt-chip svg {
  width: 12.5px;
  height: 12.5px;
  flex-shrink: 0;
  opacity: 0.45;
  transition: opacity 0.16s, transform 0.16s;
}

.prompt-chip:hover {
  color: var(--fg-primary);
  background: rgba(74, 212, 180, 0.09);
  border-color: rgba(74, 212, 180, 0.26);
}

.prompt-chip:hover svg {
  opacity: 1;
  color: var(--accent-soft);
  transform: translate(1px, -1px);
}

/* Thinking indicator */
.thinking-pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin-top: 2px;
  padding: 6px 10px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.045);
  border: 1px solid var(--border-subtle);
  font-size: 11px;
  color: var(--fg-secondary);
}

.dots {
  display: inline-flex;
  gap: 3px;
}

.dots i {
  width: 4.5px;
  height: 4.5px;
  border-radius: 50%;
  background: var(--accent);
  animation: pulse-dot 1.3s ease-in-out infinite;
}

.dots i:nth-child(2) {
  animation-delay: 0.18s;
}

.dots i:nth-child(3) {
  animation-delay: 0.36s;
}

/* Footer */
.agent-footer {
  padding: 8px 10px 9px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(9, 12, 18, 0.45);
  flex-shrink: 0;
}

.now-playing-strip {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
  padding: 3px 6px 0;
  color: var(--fg-muted);
  font-size: 10.5px;
}

.now-playing-strip svg {
  width: 12px;
  height: 12px;
  color: var(--accent);
  flex-shrink: 0;
}

.strip-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
