<script setup lang="ts">
/**
 * AI 对话面板 — 固定右侧玻璃面板
 *
 * 包含消息列表（ChatMessage）、思考指示器（三点脉冲）、
 * 终端命令输入框（CommandInput）。
 * 连接到 agentStore 进行 SSE 对话。
 */
import { ref, watch, nextTick } from "vue";
import { useAgentStore } from "@/stores/agent";
import { useSystemStore } from "@/stores/system";
import { usePlayerStore } from "@/stores/player";
import ChatMessage from "@/components/molecules/ChatMessage.vue";
import CommandInput from "@/components/molecules/CommandInput.vue";
import GlowDot from "@/components/atoms/GlowDot.vue";

const agentStore = useAgentStore();
const systemStore = useSystemStore();
const playerStore = usePlayerStore();

// ── 消息列表 ──────────────────────────────────────────
const messageListRef = ref<HTMLElement | null>(null);

/** 滚动到底部 */
function scrollToBottom() {
  nextTick(() => {
    const el = messageListRef.value;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  });
}

// 有新消息或思考状态变化时自动滚动
watch(
  () => [agentStore.messages.length, agentStore.loading],
  () => scrollToBottom(),
);

// ── 发送/取消 ─────────────────────────────────────────
function onSend(text: string) {
  agentStore.send(text, systemStore.mode);
}

function onCancel() {
  agentStore.cancel();
}
</script>

<template>
  <div
    class="flex h-full flex-col glass-panel-strong overflow-hidden select-none"
  >
    <!-- 标题栏 -->
    <div
      class="flex items-center justify-between px-3 py-2 border-b border-white/10"
    >
      <div class="flex items-center gap-2">
        <GlowDot color="primary" :size="6" :class="agentStore.loading ? 'animate-[pulse-dot_2.4s_ease-in-out_infinite]' : ''" />
        <span class="text-[11px] font-display uppercase tracking-wider text-holo-mint">
          AI 控制台
        </span>
      </div>
      <div class="flex items-center gap-2 text-[9px] font-mono">
        <span
          class="uppercase tracking-wider"
          :class="agentStore.loading ? 'text-amber-400' : 'text-fg-muted/60'"
        >
          {{ agentStore.loading ? '思考中' : '就绪' }}
        </span>
        <span class="text-fg-muted/40">|</span>
        <span class="text-fg-muted/50">
          {{ systemStore.mode === 'cloud' ? '云端' : '本地' }}
        </span>
      </div>
    </div>

    <!-- 消息列表 -->
    <div
      ref="messageListRef"
      class="flex-1 overflow-y-auto thin-scroll px-3 py-2"
    >
      <!-- 空状态 -->
      <div
        v-if="agentStore.messages.length === 0 && !agentStore.loading"
        class="flex flex-col items-center justify-center h-full gap-3 text-center"
      >
        <svg class="w-10 h-10 text-fg-muted/20" fill="currentColor" viewBox="0 0 24 24">
          <path d="M20 2H4c-1.1 0-2 .9-2 2v18l4-4h14c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm0 14H5.17L4 17.17V4h16v12z"/>
        </svg>
        <div class="space-y-1">
          <p class="text-xs text-fg-muted">随便聊点什么</p>
          <p class="text-[10px] text-fg-muted/50">
            {{ systemStore.mode === 'cloud'
              ? '试试: "搜索林俊杰的现场"、"下载 BV1xx"'
              : '试试: "来点轻松的"、"搜一下夜的第七章"' }}
          </p>
        </div>
      </div>

      <!-- 消息列表 -->
      <ChatMessage
        v-for="msg in agentStore.messages"
        :key="msg.id"
        :message="msg"
      />

      <!-- 思考指示器（AI 正在思考，尚未产生文字时） -->
      <div
        v-if="agentStore.loading && agentStore.messages.length > 0
              && agentStore.messages[agentStore.messages.length - 1]?.role !== 'agent'"
        class="flex items-center gap-1.5 px-3 py-2"
      >
        <span class="w-1.5 h-1.5 rounded-full bg-holo-mint animate-[pulse-dot_2.4s_ease-in-out_infinite]" />
        <span class="w-1.5 h-1.5 rounded-full bg-holo-mint animate-[pulse-dot_2.4s_0.15s_ease-in-out_infinite]" />
        <span class="w-1.5 h-1.5 rounded-full bg-holo-mint animate-[pulse-dot_2.4s_0.3s_ease-in-out_infinite]" />
        <span class="text-[10px] text-fg-muted/60 ml-1">思考中...</span>
      </div>
    </div>

    <!-- 底部输入区 -->
    <div class="px-2 pb-2 pt-1 border-t border-white/10">
      <CommandInput
        :busy="agentStore.loading"
        :placeholder="systemStore.mode === 'cloud'
          ? '输入歌名、BV号或音乐描述...'
          : '输入歌名、歌手或音乐描述...'"
        @submit="onSend"
        @cancel="onCancel"
      />

      <!-- "正在播放" 提示条 -->
      <div
        v-if="playerStore.currentTrack"
        class="mt-1.5 px-2 py-1 text-[10px] text-fg-muted/50 font-mono truncate"
      >
        ▶ {{ playerStore.currentTrack.title }} — {{ playerStore.currentTrack.author }}
      </div>
    </div>
  </div>
</template>
