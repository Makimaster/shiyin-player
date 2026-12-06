/** 单首音频曲目 */
export interface Track {
  id: string;
  title: string;
  author: string;
  duration: number;
  cover: string;
  ext: string;
  url: string;
  bvid: string;
  subdir: string;
  size: number;
  source: "local" | "bili";
  addedAt: string;
}

/** 应用模式 */
export type AppMode = "local" | "cloud";

/** B站搜索结果项 */
export interface BiliSearchItem {
  bvid: string;
  title: string;
  author: string;
  duration: number;
  play: number;
  cover: string;
}

/** B站弹幕条目 */
export interface DanmakuItem {
  time: number;
  text: string;
  color: string;
  size: "small" | "normal" | "large";
}

/** 下载作业状态 */
export interface DownloadJob {
  id: string;
  bvid: string;
  status: "queued" | "downloading" | "transcoding" | "completed" | "failed";
  progress: number;
  track: Track | null;
  error: string | null;
  createdAt: string;
  updatedAt: string;
}
