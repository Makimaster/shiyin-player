import type { Track } from "./track";

/** AI 对话消息角色 */
export type ChatRole = "operator" | "agent" | "tool" | "system";

/** 对话消息 */
export interface ChatMessage {
  id: string;
  role: ChatRole;
  content: string;
  timestamp: number;
  toolName?: string;
  /** 当前对话模式（以便 TrackCard 区分云端/本地） */
  mode?: "local" | "cloud";
  /** 从 AI 回复中提取的曲目候选，以卡片形式展示 */
  trackCandidates?: TrackCandidate[];
}

/** AI 推荐的曲目候选 */
export interface TrackCandidate {
  title: string;
  author: string;
  bvid?: string;
  duration?: number;
  cover?: string;
  reason?: string;
  /** 本地曲目时附带的完整曲目数据 */
  track?: Track;
}

/** AI 工具调用 */
export interface ToolCall {
  id: string;
  name: string;
  args: Record<string, unknown>;
  result?: unknown;
  status: "pending" | "running" | "done" | "error";
}

/** /api/chat SSE 事件类型 */
export type SseEventType =
  | "status"
  | "text_delta"
  | "tool_use"
  | "tool_result"
  | "tracks"
  | "done"
  | "error";
