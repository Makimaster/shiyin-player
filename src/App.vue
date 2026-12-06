<script setup lang="ts">
import { useKeyboard } from "@/composables/useKeyboard";
import TopBar from "@/components/bars/TopBar.vue";
import PlayerBar from "@/components/bars/PlayerBar.vue";
import StatusBar from "@/components/organisms/StatusBar.vue";
import DanmakuLayer from "@/components/overlays/DanmakuLayer.vue";
import ClockPanel from "@/components/organisms/ClockPanel.vue";
import PlaylistPanel from "@/components/organisms/PlaylistPanel.vue";
import AgentChatPanel from "@/components/organisms/AgentChatPanel.vue";
import NowPlayingStage from "@/components/stage/NowPlayingStage.vue";
import ToastContainer from "@/components/overlays/ToastContainer.vue";
import SettingsModal from "@/components/overlays/SettingsModal.vue";

useKeyboard();
</script>

<template>
  <div class="app-root relative w-screen h-screen overflow-hidden bg-[#060a14]">
    <div class="absolute inset-0 z-0 pointer-events-none bg-[#060a14]" aria-hidden="true" />

    <!-- ═══════════ z-10: 弹幕覆盖层 ═══════════ -->
    <DanmakuLayer />

    <!-- ═══════════ z-20: 中央正在播放舞台 ═══════════ -->
    <NowPlayingStage />

    <!-- ═══════════ z-20: 固定栏 ═══════════ -->
    <TopBar class="absolute top-0 inset-x-0 z-40 h-12" />
    <div class="player-dock absolute inset-x-0 z-40 px-4" style="bottom: 32px">
      <PlayerBar />
    </div>
    <div class="status-dock absolute inset-x-0 z-40 h-7" style="bottom: 0">
      <StatusBar />
    </div>

    <!-- ═══════════ z-30: 悬浮面板区 ═══════════ -->
    <div class="floating-layer absolute inset-0 z-30 pointer-events-none" style="top: 48px; bottom: 136px">
      <!-- 左侧面板群 -->
      <div class="absolute left-3 top-3 bottom-3 w-[340px] flex flex-col gap-2 pointer-events-none">
        <ClockPanel class="pointer-events-auto flex-shrink-0" />
        <PlaylistPanel class="flex-1 pointer-events-auto overflow-hidden" />
      </div>

      <!-- 右侧 AI 对话面板（固定） -->
      <AgentChatPanel
        class="absolute right-4 top-4 bottom-4 w-[440px] pointer-events-auto"
      />
    </div>

    <!-- ═══════════ z-50: 设置面板 + 通知 ═══════════ -->
    <SettingsModal />
    <ToastContainer />
  </div>
</template>
