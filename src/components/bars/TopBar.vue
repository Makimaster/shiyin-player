<script setup lang="ts">
/**
 * 顶部栏 — 自定义标题栏 + 窗口控制
 *
 * data-tauri-drag-region: 使整个顶部栏成为窗口拖拽区域（Tauri 无边框模式）。
 * 窗口控制按钮（最小化/最大化/关闭）在 Tauri 环境生效。
 */
import { useSystemStore } from "@/stores/system";
import logoSvg from "@/assets/logo.svg?raw";

const systemStore = useSystemStore();

/** 是否在 Tauri 桌面环境 */
const isTauri = typeof window !== "undefined" && typeof (window as any).__TAURI__ !== "undefined";

/** 窗口最小化 */
function minimize() {
  // @ts-ignore
  window.__TAURI__?.window?.getCurrent()?.minimize();
}

/** 窗口最大化/还原 */
function toggleMaximize() {
  // @ts-ignore
  window.__TAURI__?.window?.getCurrent()?.toggleMaximize();
}

/** 关闭窗口 */
function close() {
  // @ts-ignore
  window.__TAURI__?.window?.getCurrent()?.close();
}
</script>

<template>
  <header
    class="glass-bar flex items-center justify-between select-none"
    data-tauri-drag-region
  >
    <!-- 左侧: Logo -->
    <div class="flex items-center gap-3 pl-3">
      <div
        class="shiyin-logo-animated w-8 h-8 shadow-lg shadow-aurora-violet/30 overflow-hidden"
        aria-hidden="true"
        v-html="logoSvg"
      />
      <span class="font-display font-bold text-lg tracking-wider">
        <span class="bg-gradient-to-r from-aurora-indigo to-aurora-violet bg-clip-text text-transparent">SHI</span><!--
     --><span class="bg-gradient-to-r from-aurora-violet to-aurora-pink bg-clip-text text-transparent">YIN</span>
      </span>
      <span class="text-fg-muted text-[10px] uppercase tracking-[0.3em] hidden sm:inline">
        拾音
      </span>

      <!-- 快捷键提示 -->
      <span class="hidden lg:flex items-center gap-2 ml-2 text-[9px] text-fg-muted/30 font-mono">
        <span title="空格 播放/暂停">␣</span>
        <span title="左右箭头 切歌">←→</span>
        <span title="上下箭头 音量">↑↓</span>
        <span title="M 静音">M</span>
      </span>
    </div>

    <!-- 中间: 模式切换 -->
    <div class="flex items-center gap-1.5 p-0.5 rounded-lg bg-white/5 border border-white/10" data-tauri-drag-region>
      <button
        :class="[
          'px-3 py-1 text-[11px] font-display uppercase tracking-wider rounded-md transition-all',
          systemStore.mode === 'local'
            ? 'bg-aurora-indigo/30 text-white shadow-sm'
            : 'text-fg-muted hover:text-fg-secondary'
        ]"
        @click="systemStore.setMode('local')"
      >
        本地
      </button>
      <button
        :class="[
          'px-3 py-1 text-[11px] font-display uppercase tracking-wider rounded-md transition-all',
          systemStore.mode === 'cloud'
            ? 'bg-aurora-violet/30 text-white shadow-sm'
            : 'text-fg-muted hover:text-fg-secondary'
        ]"
        @click="systemStore.setMode('cloud')"
      >
        云端
      </button>
    </div>

    <!-- 右侧: 窗口控制 + 设置 -->
    <div class="flex items-center gap-1 pr-1">
      <!-- 设置按钮 -->
      <button
        class="w-7 h-7 flex items-center justify-center rounded-lg
               text-fg-muted hover:text-white hover:bg-white/10 transition-colors"
        title="设置"
        @click="systemStore.settingsOpen = true"
      >
        <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
          <path d="M19.14 12.94a7 7 0 0 0 .06-.94c0-.32-.02-.64-.07-.94l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.5.5 0 0 0-.59-.22l-2.39.96a7 7 0 0 0-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84a.48.48 0 0 0-.47.41l-.36 2.54a7 7 0 0 0-1.62.94l-2.39-.96a.5.5 0 0 0-.59.22L2.74 8.87a.49.49 0 0 0 .12.61l2.03 1.58a7 7 0 0 0-.07.94c0 .32.02.64.07.94l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54a7 7 0 0 0 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61L19.14 12.94zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z"/>
        </svg>
      </button>

      <!-- Tauri 窗口控制按钮 -->
      <div v-if="isTauri" class="flex items-center ml-2" data-tauri-drag-region="false">
        <!-- 最小化 -->
        <button
          class="w-8 h-8 flex items-center justify-center text-fg-muted
                 hover:text-white hover:bg-white/10 transition-colors rounded-lg"
          title="最小化"
          @click="minimize"
        >
          <svg class="w-3 h-3" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
            <line x1="5" y1="12" x2="19" y2="12"/>
          </svg>
        </button>
        <!-- 最大化 -->
        <button
          class="w-8 h-8 flex items-center justify-center text-fg-muted
                 hover:text-white hover:bg-white/10 transition-colors rounded-lg"
          title="最大化"
          @click="toggleMaximize"
        >
          <svg class="w-3 h-3" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
            <rect x="5" y="5" width="14" height="14"/>
          </svg>
        </button>
        <!-- 关闭 -->
        <button
          class="w-8 h-8 flex items-center justify-center text-fg-muted
                 hover:text-white hover:bg-holo-error/60 transition-colors rounded-lg"
          title="关闭"
          @click="close"
        >
          <svg class="w-3 h-3" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
            <line x1="6" y1="6" x2="18" y2="18"/>
            <line x1="18" y1="6" x2="6" y2="18"/>
          </svg>
        </button>
      </div>
    </div>
  </header>
</template>

<style scoped>
.shiyin-logo-animated :deep(svg) {
  width: 100%;
  height: 100%;
  display: block;
}
</style>
