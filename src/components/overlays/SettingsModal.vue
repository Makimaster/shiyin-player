<script setup lang="ts">
import { ref, reactive, onMounted, watch } from "vue";
import { useSystemStore } from "@/stores/system";
import { useToastStore } from "@/stores/toast";
import { open } from "@tauri-apps/plugin-dialog";
import { checkHealth, loadApiConfig, saveApiConfig, type SaveApiConfig } from "@/services/api";

const systemStore = useSystemStore();
const toastStore = useToastStore();
const currentTab = ref<"general" | "ai">("general");

// ── 通用设置 ──────────────────────────────────────
const form = reactive({ musicDir: "", downloadDir: "", ffmpegPath: "ffmpeg", concurrency: 3, danmakuEnabled: true });
const STORAGE_KEY = "shiyin.settings";

function loadSettings() {
  try {
    const s = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}");
    form.musicDir = s.musicDir || ""; form.downloadDir = s.downloadDir || "";
    form.ffmpegPath = s.ffmpegPath || "ffmpeg"; form.concurrency = s.concurrency || 3;
    form.danmakuEnabled = s.danmakuEnabled ?? true;
  } catch {}
}

function saveLocal() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify({ ...form, concurrency: Math.max(1, Math.min(8, form.concurrency)) }));
  systemStore.danmakuEnabled = form.danmakuEnabled;
}

// ── AI API 配置 ───────────────────────────────────
const aiProvider = ref("anthropic"); const aiModel = ref("");
const anthropicKey = ref(""); const anthropicUrl = ref("");
const openaiKey = ref(""); const openaiUrl = ref(""); const openaiModel = ref("");
const geminiKey = ref(""); const geminiModel = ref("");
const apiSaving = ref(false); const apiConfigured = ref<Record<string, boolean>>({});
const healthRetrying = ref(false);
const healthStatus = ref<{aiConfigured:boolean; musicDir:string; ffmpegAvailable:boolean} | null>(null);
async function retryHealth() {
  healthRetrying.value = true;
  try { healthStatus.value = await checkHealth(); toastStore.success("健康检查成功"); }
  catch (err: any) { toastStore.error("健康检查失败：" + (err?.message || String(err))); }
  finally { healthRetrying.value = false; }
}

async function loadApiConfigFromBackend() {
  try { const c = await loadApiConfig();
    aiProvider.value = c.ai_provider || "anthropic"; aiModel.value = c.ai_model || "";
    anthropicUrl.value = c.anthropic_base_url || "";
    openaiUrl.value = c.openai_base_url || "";
    openaiModel.value = c.openai_model || "";
    geminiModel.value = c.gemini_model || "";
    apiConfigured.value = { anthropic: Boolean(c.anthropic_configured), openai: Boolean(c.openai_configured), gemini: Boolean(c.gemini_configured) };
    if (c.music_dir !== undefined) form.musicDir = c.music_dir;
    if (c.download_dir !== undefined) form.downloadDir = c.download_dir;
    if (c.ffmpeg_bin) form.ffmpegPath = c.ffmpeg_bin;
    if (c.download_concurrency) form.concurrency = c.download_concurrency;
  } catch {}
}

async function saveApi() {
  apiSaving.value = true;
  try {
    const body: SaveApiConfig = {
      ai_provider: aiProvider.value,
      ai_model: aiModel.value,
      music_dir: form.musicDir,
      download_dir: form.downloadDir,
      ffmpeg_bin: form.ffmpegPath,
      download_concurrency: Math.max(1, Math.min(8, form.concurrency)),
    };
    if (aiModel.value) body.ai_model = aiModel.value;
    if (anthropicUrl.value) body.anthropic_base_url = anthropicUrl.value;
    if (openaiModel.value) body.openai_model = openaiModel.value;
    if (openaiUrl.value) body.openai_base_url = openaiUrl.value;
    if (geminiModel.value) body.gemini_model = geminiModel.value;
    if (aiProvider.value === "anthropic" && anthropicKey.value) body.anthropic_api_key = anthropicKey.value;
    else if (aiProvider.value === "openai" && openaiKey.value) body.openai_api_key = openaiKey.value;
    else if (aiProvider.value === "gemini" && geminiKey.value) body.gemini_api_key = geminiKey.value;
    await saveApiConfig(body);
    anthropicKey.value = ""; openaiKey.value = ""; geminiKey.value = "";
    await loadApiConfigFromBackend(); toastStore.success("设置已保存，部分配置重启后端后完全生效");
  } catch (err: any) { toastStore.error("保存失败: " + err.message); throw err; }
  finally { apiSaving.value = false; }
}

async function saveAll() {
  saveLocal();
  try {
    await saveApi();
    systemStore.requestLibraryRefresh();
    systemStore.finishOnboarding();
    systemStore.settingsOpen = false;
  } catch {}
}
function skipOnboarding() {
  systemStore.finishOnboarding();
  systemStore.settingsOpen = false;
}
function closeSettings() {
  if (!systemStore.onboardingHandled) systemStore.finishOnboarding();
  systemStore.settingsOpen = false;
}
function resetDefaults() { form.musicDir = ""; form.downloadDir = ""; form.ffmpegPath = "ffmpeg"; form.concurrency = 3; form.danmakuEnabled = true; localStorage.removeItem(STORAGE_KEY); toastStore.info("已恢复默认"); }

async function selectDir(field: "musicDir" | "downloadDir", label: string) {
  try {
    const selected = await open({ directory: true, title: `选择${label}` });
    if (selected) {
      form[field] = selected;
    }
  } catch (err: any) {
    if (err.message !== "Dialog cancelled") toastStore.error("选择目录失败: " + err.message);
  }
}

// ── 检查更新 ──────────────────────────────────────
const checkingUpdate = ref(false);
const updaterPublicKey = String(import.meta.env.VITE_TAURI_UPDATER_PUBLIC_KEY || "").trim();
const updaterEndpoint = String(import.meta.env.VITE_TAURI_UPDATER_ENDPOINT || "").trim();

function hasUpdaterConfig() {
  return updaterPublicKey.length > 0 && updaterEndpoint.length > 0;
}

async function checkForUpdates() {
  if (!hasUpdaterConfig()) {
    toastStore.info("更新未配置，当前版本不支持在线更新");
    return;
  }
  checkingUpdate.value = true;
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    if (update) {
      toastStore.info(`发现新版本 ${update.version}，正在下载...`);
      await update.downloadAndInstall();
      toastStore.success("更新完成，请重启应用");
    } else {
      toastStore.success("已是最新版本");
    }
  } catch {
    toastStore.info("检查更新失败（可能未配置更新端点）");
  } finally {
    checkingUpdate.value = false;
  }
}

function onKeydown(e: KeyboardEvent) { if (e.key === "Escape") closeSettings(); }
onMounted(() => { loadSettings(); loadApiConfigFromBackend(); });
watch(() => systemStore.settingsOpen, (open) => { if (open) { loadSettings(); void loadApiConfigFromBackend(); } });
</script>

<template>
  <Teleport to="body">
    <div v-if="systemStore.settingsOpen" class="fixed inset-0 z-50 flex items-center justify-center p-4" @click.self="closeSettings" @keydown="onKeydown">
      <div class="absolute inset-0 bg-black/60 backdrop-blur-sm" />

      <div class="relative glass-panel-strong w-full max-w-[560px] max-h-[88vh] flex flex-col overflow-hidden">
        <!-- 标题 -->
        <div class="flex items-center justify-between px-5 py-3 border-b border-white/10">
          <h2 class="text-sm font-display uppercase tracking-wider text-holo-mint">设置</h2>
          <button class="text-fg-muted hover:text-white text-lg leading-none" @click="closeSettings">✕</button>
        </div>

        <!-- Tabs -->
        <div class="flex border-b border-white/10 px-5 text-[10px] font-display uppercase tracking-wider">
          <button class="px-3 py-2 transition-colors -mb-px"
            :class="currentTab === 'general' ? 'text-holo-mint border-b border-holo-mint' : 'text-fg-muted hover:text-fg-secondary'"
            @click="currentTab = 'general'">通用</button>
          <button class="px-3 py-2 transition-colors -mb-px"
            :class="currentTab === 'ai' ? 'text-holo-mint border-b border-holo-mint' : 'text-fg-muted hover:text-fg-secondary'"
            @click="currentTab = 'ai'">AI API</button>
        </div>

        <!-- 内容区 -->
        <div class="flex-1 overflow-y-auto thin-scroll px-5 py-4 space-y-5">

          <div class="rounded-lg border border-holo-mint/30 bg-holo-mint/5 px-3 py-2 text-[10px] text-fg-secondary">
            <p class="text-holo-mint mb-1">首次使用设置</p>
            <p v-if="!systemStore.onboardingHandled">请配置音乐目录、AI API 和 ffmpeg。缺少配置的功能稍后仍可在设置中完成；跳过后也可以直接播放本地音乐。</p>
            <p class="mt-1 text-fg-muted/70">关于：配置将保存在本地；对话与工具结果会发送到你配置的 AI 服务商。联网访问 B 站；请仅下载你有权使用的内容。</p>
            <button v-if="!systemStore.onboardingHandled" class="mt-2 text-holo-mint" @click="skipOnboarding">跳过并开始播放</button>
          </div>
          <div v-if="healthStatus" class="text-[10px] text-fg-muted">状态：音乐目录 {{ healthStatus.musicDir ? '✓' : '缺失' }} · AI {{ healthStatus.aiConfigured ? '✓' : '缺失' }} · ffmpeg {{ healthStatus.ffmpegAvailable ? '✓' : '缺失' }}</div>
          <button v-if="healthRetrying || !systemStore.onboardingHandled" class="text-[10px] text-fg-muted hover:text-holo-mint" :disabled="healthRetrying" @click="retryHealth">{{ healthRetrying ? '检查中...' : '重试健康检查' }}</button>

          <!-- ═══════ 通用 ═══════ -->
          <template v-if="currentTab === 'general'">
            <div class="space-y-1.5">
              <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">音乐目录</label>
              <div class="flex gap-2">
                <input v-model="form.musicDir" class="flex-1 glass-input text-sm" placeholder="留空使用默认: ~/Music/shiyin" />
                <button class="px-3 py-1 rounded-md text-[9px] font-display uppercase border border-white/10 text-fg-muted hover:text-white hover:border-white/20 transition-all whitespace-nowrap" @click="selectDir('musicDir', '音乐目录')">选择目录</button>
              </div>
              <p class="text-[9px] text-fg-muted/50">本地音乐库的根目录，支持子目录分类</p>
            </div>
            <div class="space-y-1.5">
              <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">下载目录</label>
              <div class="flex gap-2">
                <input v-model="form.downloadDir" class="flex-1 glass-input text-sm" placeholder="留空使用默认: ~/Music/shiyin" />
                <button class="px-3 py-1 rounded-md text-[9px] font-display uppercase border border-white/10 text-fg-muted hover:text-white hover:border-white/20 transition-all whitespace-nowrap" @click="selectDir('downloadDir', '下载目录')">选择目录</button>
              </div>
              <p class="text-[9px] text-fg-muted/50">下载的音乐文件保存在此目录，下载完成后会出现在播放队列中</p>
            </div>
            <div class="space-y-1.5">
              <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">ffmpeg 路径</label>
              <input v-model="form.ffmpegPath" class="w-full glass-input text-sm" placeholder="ffmpeg" />
              <p class="text-[9px] text-fg-muted/50">ffmpeg 可执行文件路径</p>
            </div>
            <div class="space-y-1.5">
              <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">下载并发数</label>
              <div class="flex items-center gap-2">
                <input v-model.number="form.concurrency" type="range" min="1" max="8" step="1" class="flex-1 h-1 accent-holo-mint" />
                <span class="text-xs font-mono text-holo-mint w-5 text-right">{{ form.concurrency }}</span>
              </div>
              <p class="text-[9px] text-fg-muted/50">同时下载的最大任务数（1-8）</p>
            </div>
            <div class="flex items-center justify-between">
              <div>
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">弹幕显示</label>
                <p class="text-[9px] text-fg-muted/50">播放B站曲目时显示弹幕覆盖层</p>
              </div>
              <button class="relative w-10 h-5 rounded-full transition-colors"
                :class="form.danmakuEnabled ? 'bg-holo-mint/40' : 'bg-white/10'"
                @click="form.danmakuEnabled = !form.danmakuEnabled">
                <span class="absolute top-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform" :class="form.danmakuEnabled ? 'left-5' : 'left-0.5'" />
              </button>
            </div>
          </template>

          <!-- ═══════ AI API ═══════ -->
          <template v-if="currentTab === 'ai'">
            <div class="flex items-center gap-2">
              <span class="text-[11px] font-display uppercase tracking-wider text-holo-mint">AI 大模型 API</span>
              <span class="text-[9px] text-amber-400/70">保存后需重启后端</span>
            </div>

            <!-- 提供商 -->
            <div class="space-y-1.5">
              <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">提供商</label>
              <div class="flex gap-2">
                <button v-for="p in [{k:'anthropic',l:'Anthropic'},{k:'openai',l:'OpenAI 兼容'},{k:'gemini',l:'Gemini'}]" :key="p.k"
                  class="flex-1 py-1.5 rounded-md text-[10px] font-display uppercase tracking-wider border transition-all"
                  :class="aiProvider === p.k ? 'bg-aurora-indigo/20 border-aurora-indigo/40 text-white' : 'border-white/10 text-fg-muted hover:border-white/20'"
                  @click="aiProvider = p.k">{{ p.l }}</button>
              </div>
            </div>

            <!-- Anthropic -->
            <template v-if="aiProvider === 'anthropic'">
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">API Key <span v-if="apiConfigured.anthropic" class="text-holo-mint ml-1">●</span></label>
                <input v-model="anthropicKey" type="password" class="w-full glass-input text-sm" placeholder="sk-ant-..." />
              </div>
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">Base URL</label>
                <input v-model="anthropicUrl" class="w-full glass-input text-sm" placeholder="https://api.anthropic.com" />
              </div>
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">模型</label>
                <input v-model="aiModel" class="w-full glass-input text-sm" placeholder="claude-sonnet-4-20250514" />
                <p class="text-[9px] text-fg-muted/50">claude-sonnet-4-20250514 / claude-opus-4-20250514</p>
              </div>
            </template>

            <!-- OpenAI -->
            <template v-if="aiProvider === 'openai'">
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">API Key <span v-if="apiConfigured.openai" class="text-holo-mint ml-1">●</span></label>
                <input v-model="openaiKey" type="password" class="w-full glass-input text-sm" placeholder="sk-..." />
              </div>
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">Base URL</label>
                <input v-model="openaiUrl" class="w-full glass-input text-sm" placeholder="https://api.openai.com/v1" />
                <p class="text-[9px] text-fg-muted/50">DeepSeek: https://api.deepseek.com/v1 | Groq: https://api.groq.com/openai/v1 | Ollama: http://localhost:11434/v1</p>
              </div>
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">模型</label>
                <input v-model="openaiModel" class="w-full glass-input text-sm" placeholder="gpt-4o" />
                <p class="text-[9px] text-fg-muted/50">gpt-4o / deepseek-chat / qwen2.5:7b / llama-3.1-70b</p>
              </div>
            </template>

            <!-- Gemini -->
            <template v-if="aiProvider === 'gemini'">
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">API Key <span v-if="apiConfigured.gemini" class="text-holo-mint ml-1">●</span></label>
                <input v-model="geminiKey" type="password" class="w-full glass-input text-sm" placeholder="AIza..." />
                <p class="text-[9px] text-fg-muted/50">获取: https://aistudio.google.com/apikey</p>
              </div>
              <div class="space-y-1.5">
                <label class="text-[10px] font-display uppercase tracking-wider text-fg-secondary">模型</label>
                <input v-model="geminiModel" class="w-full glass-input text-sm" placeholder="gemini-2.5-flash" />
                <p class="text-[9px] text-fg-muted/50">gemini-2.5-flash / gemini-2.5-pro</p>
              </div>
            </template>
          </template>
        </div>

        <!-- 底部 -->
        <div class="flex items-center justify-between px-5 py-3 border-t border-white/10">
          <div class="flex items-center gap-3">
            <button class="text-[10px] font-display uppercase tracking-wider text-fg-muted hover:text-holo-error transition-colors" @click="resetDefaults">恢复默认</button>
            <button class="text-[10px] font-display uppercase tracking-wider text-fg-muted hover:text-holo-mint transition-colors" :disabled="checkingUpdate" @click="checkForUpdates">{{ checkingUpdate ? '检查中...' : '检查更新' }}</button>
          </div>
          <div class="flex items-center gap-2">
            <button class="px-4 py-1.5 rounded-lg text-[10px] font-display uppercase tracking-wider border border-white/10 text-fg-muted hover:text-white transition-colors" @click="closeSettings">取消</button>
            <button class="px-4 py-1.5 rounded-lg text-[10px] font-display uppercase tracking-wider bg-gradient-to-r from-aurora-indigo to-aurora-violet text-white shadow-md shadow-aurora-violet/30 hover:from-aurora-violet hover:to-aurora-pink transition-all" :disabled="apiSaving" @click="saveAll">{{ apiSaving ? '保存中...' : '保存全部' }}</button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
