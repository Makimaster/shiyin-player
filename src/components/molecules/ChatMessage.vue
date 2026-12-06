<script setup lang="ts">
/**
 * 聊天消息气泡
 *
 * 根据角色渲染不同样式：
 *   - operator (用户): 右对齐，渐变背景
 *   - agent (AI): 左对齐，玻璃面板，支持内联代码块和 TrackCard
 *   - tool: 左对齐，小字弱化，前缀 +
 *   - system: 居中，药丸形，浅色背景
 */
import { computed } from "vue";
import TrackCard from "./TrackCard.vue";
import type { ChatMessage as ChatMessageType } from "@/types";

const props = defineProps<{
  message: ChatMessageType;
}>();

/** 格式化时间戳 */
const timeLabel = computed(() => {
  const d = new Date(props.message.timestamp);
  return d.toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit" });
});

/** 解析消息内容中的 ``` 代码块 */
const contentParts = computed(() => {
  const text = props.message.content;
  const parts: { type: "text" | "code"; content: string }[] = [];

  // 解析围栏代码块 ```...```
  let remaining = text;
  const fenceRegex = /```(\w*)\n([\s\S]*?)```/g;
  let lastIdx = 0;
  let match;

  while ((match = fenceRegex.exec(text)) !== null) {
    // 匹配之前的文本
    if (match.index > lastIdx) {
      parts.push({ type: "text", content: text.slice(lastIdx, match.index) });
    }
    parts.push({ type: "code", content: match[2] });
    lastIdx = match.index + match[0].length;
  }

  // 剩余文本
  if (lastIdx < text.length) {
    parts.push({ type: "text", content: text.slice(lastIdx) });
  }

  return parts.length > 0 ? parts : [{ type: "text", content: text }];
});
</script>

<template>
  <div
    class="flex mb-3"
    :class="{
      'justify-end': message.role === 'operator',
      'justify-start': message.role === 'agent' || message.role === 'tool',
      'justify-center': message.role === 'system',
    }"
  >
    <!-- 用户消息 -->
    <div
      v-if="message.role === 'operator'"
      class="max-w-[80%] px-3.5 py-2 rounded-2xl rounded-br-md
             bg-gradient-to-r from-aurora-indigo to-aurora-violet text-white text-sm
             shadow-md shadow-aurora-violet/20"
    >
      <div class="whitespace-pre-wrap break-words">{{ message.content }}</div>
      <div class="text-right mt-1 text-[9px] text-white/50 font-mono">
        {{ timeLabel }}
      </div>
    </div>

    <!-- AI 消息 -->
    <div
      v-else-if="message.role === 'agent'"
      class="max-w-[85%] w-full space-y-2"
    >
      <!-- 文本内容（简洁 Markdown） -->
      <div
        v-if="message.content"
        class="glass-panel px-3.5 py-2.5 text-sm text-fg-primary"
      >
        <template v-for="(part, i) in contentParts" :key="i">
          <pre
            v-if="part.type === 'code'"
            class="my-2 p-3 rounded-lg bg-bg-deep border border-white/10
                   text-xs font-mono text-fg-secondary overflow-x-auto"
          ><code>{{ part.content }}</code></pre>
          <div v-else class="whitespace-pre-wrap break-words">{{ part.content }}</div>
        </template>
        <div class="text-left mt-1.5 text-[9px] text-fg-muted/60 font-mono">
          {{ timeLabel }}
        </div>
      </div>

      <!-- 曲目推荐卡片 -->
      <div v-if="message.trackCandidates && message.trackCandidates.length > 0" class="space-y-1.5">
        <TrackCard
          v-for="(tc, idx) in message.trackCandidates"
          :key="idx"
          :track="tc"
          :mode="message.mode"
        />
      </div>
    </div>

    <!-- 工具调用消息 -->
    <div
      v-else-if="message.role === 'tool'"
      class="max-w-[75%] px-3 py-1.5 text-xs text-fg-muted/70 font-mono"
    >
      <span class="text-holo-mint/60 mr-1">+</span>
      {{ message.content }}
    </div>

    <!-- 系统消息 -->
    <div
      v-else-if="message.role === 'system'"
      class="px-3 py-1 rounded-full text-[11px] text-fg-muted bg-white/5
             border border-white/5 font-mono text-center"
    >
      {{ message.content }}
    </div>
  </div>
</template>
