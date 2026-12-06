<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { bridgeAvailable } from "@/services/bridge";
import { initMediaUrls } from "@/services/mediaUrl";
import { useKeyboard } from "@/composables/useKeyboard";
import { useSystemStore } from "@/stores/system";
import { usePlayerStore } from "@/stores/player";
import { useLibraryStore } from "@/stores/library";
import { useDownloadStore } from "@/stores/download";
import { useAgentStore } from "@/stores/agent";
import TopBar from "@/components/bars/TopBar.vue";
import PlayerBar from "@/components/bars/PlayerBar.vue";
import StatusBar from "@/components/organisms/StatusBar.vue";
import DanmakuLayer from "@/components/overlays/DanmakuLayer.vue";
import ClockPanel from "@/components/organisms/ClockPanel.vue";
import PlaylistPanel from "@/components/organisms/PlaylistPanel.vue";
import AgentChatPanel from "@/components/organisms/AgentChatPanel.vue";
import NowPlayingStage from "@/components/stage/NowPlayingStage.vue";
import AuroraCanvasStage from "@/components/stage/AuroraCanvasStage.vue";
import ToastContainer from "@/components/overlays/ToastContainer.vue";
import SettingsModal from "@/components/overlays/SettingsModal.vue";

const NARROW_BREAKPOINT = 980;

const system = useSystemStore(), player = usePlayerStore(), library = useLibraryStore();
const downloads = useDownloadStore(), agent = useAgentStore();
const narrow = ref(window.innerWidth < NARROW_BREAKPOINT);
const libraryOpen = ref(true);
const agentOpen = ref(!narrow.value);
const cleanup: (() => void)[] = [];
let disposed = false;

function resize() {
  const compact = window.innerWidth < NARROW_BREAKPOINT;
  if (compact && !narrow.value && libraryOpen.value && agentOpen.value) {
    agentOpen.value = false;
  }
  narrow.value = compact;
}
function toggleLibrary() {
  libraryOpen.value = !libraryOpen.value;
  if (narrow.value && libraryOpen.value) agentOpen.value = false;
}
function toggleAgent() {
  agentOpen.value = !agentOpen.value;
  if (narrow.value && agentOpen.value) libraryOpen.value = false;
}
async function bind(subscription: Promise<() => void>, load: () => Promise<void>) {
  try { const stop = await subscription; if (disposed) { stop(); return; } cleanup.push(stop); }
  finally { if (!disposed) await load(); }
}

useKeyboard();
onMounted(() => {
  cleanup.push(player.initMediaSession());
  window.addEventListener("resize", resize);
  if (!bridgeAvailable()) return;
  void Promise.allSettled([
    system.initialize(),
    initMediaUrls(),
    bind(library.subscribe(), library.refresh),
    bind(downloads.subscribe(), downloads.restore),
  ]);
});
onUnmounted(() => {
  disposed = true;
  window.removeEventListener("resize", resize);
  for (const stop of cleanup) stop();
  player.disposeAudio();
  void agent.cancel();
});
</script>

<template>
  <div class="app-root">
    <AuroraCanvasStage class="absolute inset-0 z-0" />
    <TopBar
      class="relative z-10"
      :library-open="libraryOpen"
      :agent-open="agentOpen"
      @library="toggleLibrary"
      @agent="toggleAgent"
    />
    <main class="workspace" :class="{ 'has-library': libraryOpen, 'has-agent': agentOpen }">
      <aside v-show="libraryOpen" class="library-column" aria-label="本地曲库">
        <ClockPanel />
        <PlaylistPanel class="grow min-h-0" />
      </aside>
      <section class="stage-column" aria-label="当前播放">
        <DanmakuLayer />
        <NowPlayingStage />
      </section>
      <aside v-show="agentOpen" class="agent-column" aria-label="AI 控制台">
        <AgentChatPanel class="h-full" />
      </aside>
    </main>
    <div class="player-dock">
      <PlayerBar />
    </div>
    <StatusBar class="relative z-10" />
    <SettingsModal />
    <ToastContainer />
  </div>
</template>

<style scoped>
.app-root {
  position: relative;
  isolation: isolate;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto auto;
  height: 100dvh;
  overflow: hidden;
  background: var(--surface-canvas);
}

.workspace {
  position: relative;
  z-index: 1;
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  gap: 10px;
  padding: 8px 12px 6px;
}

.workspace.has-library {
  grid-template-columns: clamp(220px, 22vw, 310px) minmax(0, 1fr);
}

.workspace.has-agent {
  grid-template-columns: minmax(0, 1fr) clamp(276px, 27vw, 396px);
}

.workspace.has-library.has-agent {
  grid-template-columns: clamp(216px, 21vw, 300px) minmax(0, 1fr) clamp(268px, 26vw, 380px);
}

.library-column {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.library-column,
.agent-column,
.stage-column {
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}

.stage-column {
  position: relative;
}

.player-dock {
  position: relative;
  z-index: 2;
  padding: 2px 12px 8px;
}
</style>
