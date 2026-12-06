import type { AppMode, Track } from "./track";
export type ChatRole = "operator" | "agent" | "tool" | "system";
export interface ChatMessage {
  id: string; role: ChatRole; content: string; timestamp: number; toolName?: string;
  mode?: AppMode; trackCandidates?: TrackCandidate[];
}
export interface TrackCandidate {
  title: string; author: string; trackId?: string | null; bvid?: string | null; duration?: number | null;
  cover?: string | null; reason?: string | null; track?: Track | null;
}
export type AgentEvent =
  | { type: "status"; status: string }
  | { type: "textDelta"; delta: string }
  | { type: "toolUse"; tool: string; args: unknown }
  | { type: "toolResult"; tool: string; result: unknown; isError: boolean }
  | { type: "tracks"; tracks: TrackCandidate[] }
  | { type: "done"; requestId: string }
  | { type: "error"; code: string; message: string };
export interface SendChatParams {
  requestId?: string; message: string; mode: AppMode;
  history?: { role: "user" | "assistant"; content: string }[];
}
