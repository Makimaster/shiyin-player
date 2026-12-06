<script setup lang="ts">
import { computed, ref, useTemplateRef, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { useSystemStore } from "@/stores/system";
import { useLibraryStore } from "@/stores/library";
import { useToastStore } from "@/stores/toast";
import { errorMessage, fetchProviderModels, restoreHiddenTracks } from "@/services/bridge";
import ProviderIcon from "@/components/atoms/ProviderIcon.vue";
import type { ModelOption, ProviderSettings, PublicSettingsDto, SaveSettingsInput, SecretUpdate, Settings } from "@/types";

const system = useSystemStore();
const library = useLibraryStore();
const toast = useToastStore();

const form = ref<Omit<Settings, "aiProvider">>();
const saving = ref(false);
const error = ref("");
const checking = ref(false);
const restoring = ref(false);
const content = useTemplateRef("content");

const sections = { providers: "AI 供应商", library: "曲库与播放", appearance: "B站与外观" } as const;
const section = ref<keyof typeof sections>("providers");
const settings = computed(() => system.settings);
const bili = ref({ value: "", clear: false });
const selected = ref<ProviderSettings>();
const provider = ref({ model: "", baseUrl: "", value: "", clear: false });
const showKey = ref(false);
const advanced = ref(false);
const fetching = ref(false);
const modelError = ref("");
const options = ref<ModelOption[]>([]);
const modelFilter = ref("");

const filteredModels = computed(() => {
  const query = modelFilter.value.trim().toLowerCase();
  return options.value.filter(
    ({ id, label }) => id.toLowerCase().includes(query) || label.toLowerCase().includes(query),
  );
});

let modelRequest = 0;

function resetModelResults() {
  modelRequest++;
  fetching.value = false;
  options.value = [];
  modelFilter.value = "";
  modelError.value = "";
}

function selectProvider(item?: ProviderSettings) {
  selected.value = item;
  provider.value = { model: item?.model ?? "", baseUrl: item?.baseUrl ?? "", value: "", clear: false };
  advanced.value = item?.id === "custom" || Boolean(item?.baseUrl);
  showKey.value = false;
  resetModelResults();
  if (content.value) content.value.scrollTop = 0;
}

function selectSection(next: keyof typeof sections) {
  section.value = next;
  if (content.value) content.value.scrollTop = 0;
}

function fill(value: PublicSettingsDto) {
  const { musicDir, downloadDir, ffmpegBin, downloadConcurrency, danmakuEnabled, lowPowerMode } = value;
  form.value = { musicDir, downloadDir, ffmpegBin, downloadConcurrency, danmakuEnabled, lowPowerMode };
}

watch(
  () => system.settingsOpen,
  async (isOpen, _, onCleanup) => {
    let current = true;
    onCleanup(() => { current = false; });
    section.value = "providers";
    selectProvider();
    bili.value = { value: "", clear: false };
    error.value = "";
    form.value = undefined;
    if (!isOpen) return;
    try {
      const value = settings.value ?? await system.loadSettings();
      if (current) fill(value);
    } catch {
      if (current) error.value = "无法读取设置，请在桌面应用中重试。";
    }
  },
  { immediate: true },
);

watch(() => [provider.value.value, provider.value.baseUrl, provider.value.clear], resetModelResults);

function secret(draft: { value: string; clear: boolean }): SecretUpdate {
  const value = draft.value.trim();
  return draft.clear ? { action: "clear" } : value ? { action: "set", value } : { action: "keep" };
}

async function loadModels() {
  if (!selected.value || fetching.value) return;
  resetModelResults();
  const request = modelRequest;
  fetching.value = true;
  try {
    const result = await fetchProviderModels({
      providerId: selected.value.id,
      apiKey: provider.value.value.trim() || undefined,
      baseUrl: provider.value.baseUrl.trim(),
    });
    if (request !== modelRequest) return;
    options.value = result;
    if (!result.length) modelError.value = "供应商未返回可用模型，请手动输入模型名称。";
  } catch (cause) {
    if (request === modelRequest) {
      const msg = errorMessage(cause, "无法获取模型");
      modelError.value = msg.includes("手动输入") ? msg : `${msg}。你也可以手动输入模型名称。`;
    }
  } finally {
    if (request === modelRequest) fetching.value = false;
  }
}

async function save() {
  if (!form.value || saving.value) return;
  saving.value = true;
  error.value = "";
  const patch: SaveSettingsInput = { ...form.value, biliSessdata: secret(bili.value) };
  if (selected.value) {
    patch.aiProvider = selected.value.id;
    patch.provider = {
      id: selected.value.id,
      model: provider.value.model.trim(),
      baseUrl: provider.value.baseUrl.trim(),
      apiKey: secret(provider.value),
    };
  }
  try {
    await system.applySettings(patch);
    system.closeSettings();
    void library.refresh();
    toast.success("设置已保存");
  } catch (cause) {
    error.value = errorMessage(cause, "无法保存设置");
  } finally {
    saving.value = false;
  }
}

async function choose(key: "musicDir" | "downloadDir") {
  try {
    const path = await open({ directory: true });
    if (typeof path === "string" && form.value) form.value[key] = path;
  } catch {
    error.value = "无法打开目录选择器";
  }
}

async function restore() {
  restoring.value = true;
  try {
    const count = await restoreHiddenTracks();
    void library.refresh();
    toast.success(`已恢复 ${count} 首曲目`);
  } catch (cause) {
    error.value = errorMessage(cause, "无法恢复已移出曲目");
  } finally {
    restoring.value = false;
  }
}

function hasUpdaterConfig() {
  return Boolean(import.meta.env.VITE_TAURI_UPDATER_PUBLIC_KEY && import.meta.env.VITE_TAURI_UPDATER_ENDPOINT);
}

async function checkUpdates() {
  if (!hasUpdaterConfig()) {
    toast.info("更新未配置");
    return;
  }
  checking.value = true;
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    if (update) {
      await update.downloadAndInstall();
      toast.success("更新已安装，请重启应用");
    } else {
      toast.info("已是最新版本");
    }
  } catch {
    toast.error("检查更新失败");
  } finally {
    checking.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <div v-if="system.settingsOpen" class="settings-backdrop" @click.self="!saving && system.closeSettings()">
      <section class="settings-dialog" role="dialog" aria-modal="true" aria-labelledby="settings-title">
        <form @submit.prevent="save">
          <!-- 固定标题栏 -->
          <header class="dialog-header">
            <div class="header-brand">
              <h2 id="settings-title">设置</h2>
              <span v-if="!system.onboardingHandled" class="onboarding-badge">首次配置</span>
            </div>
            <button
              class="close-button"
              type="button"
              aria-label="关闭设置"
              :disabled="saving"
              @click="system.closeSettings()"
            >
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
              </svg>
            </button>
          </header>

          <!-- 主体双栏 -->
          <div class="settings-main">
            <nav class="settings-nav" aria-label="设置分类">
              <button
                v-for="(name, key) in sections"
                :key="key"
                type="button"
                class="nav-item"
                :data-section="key"
                :aria-current="section === key ? 'page' : undefined"
                @click="selectSection(key)"
              >
                <svg v-if="key === 'providers'" class="nav-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M8 2.2c.5 2.8 2.1 4.4 4.8 4.8-2.7.5-4.3 2.1-4.8 4.8-.5-2.7-2.1-4.3-4.8-4.8 2.7-.4 4.3-2 4.8-4.8Z" />
                </svg>
                <svg v-else-if="key === 'library'" class="nav-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M6.5 11.8a1.7 1.7 0 1 1-3.4 0 1.7 1.7 0 0 1 3.4 0Zm0 0V4.4l6.5-1.3v7.2" />
                  <circle cx="11.3" cy="10.3" r="1.7" />
                </svg>
                <svg v-else class="nav-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M2.5 5h4.5M10 5h3.5M2.5 11h7.5M13 11h.5" />
                  <circle cx="8.5" cy="5" r="1.5" />
                  <circle cx="11.5" cy="11" r="1.5" />
                </svg>
                <span>{{ name }}</span>
              </button>
            </nav>

            <!-- 独立滚动内容区 -->
            <div ref="content" class="settings-content thin-scroll">
              <p v-if="error" role="alert" class="error-banner">{{ error }}</p>
              <p v-if="!form && !error" class="hint">正在读取设置…</p>

              <!-- 1. AI 供应商 -->
              <template v-if="form && section === 'providers'">
                <!-- 供应商网格 -->
                <template v-if="!selected">
                  <div class="section-head">
                    <h3>AI 供应商</h3>
                    <p class="hint">选择服务商，配置 API 密钥与默认模型。</p>
                  </div>

                  <div class="provider-grid">
                    <button
                      v-for="item in settings?.providers"
                      :key="item.id"
                      :data-provider="item.id"
                      class="provider-card"
                      :class="{ current: item.id === settings?.aiProvider }"
                      type="button"
                      @click="selectProvider(item)"
                    >
                      <span class="provider-icon-wrap">
                        <ProviderIcon :id="item.id" class="provider-svg" />
                      </span>
                      <span class="provider-info">
                        <span class="provider-name">{{ item.name }}</span>
                        <span class="provider-state">
                          <span class="state-dot" :class="{ configured: item.configured }" />
                          {{ item.configured ? '已配置' : '未配置' }}
                        </span>
                      </span>
                      <span v-if="item.id === settings?.aiProvider" class="current-pill">当前</span>
                      <svg v-else class="card-chevron" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="m6 4 4 4-4 4" />
                      </svg>
                    </button>
                  </div>
                </template>

                <!-- 单供应商详情 -->
                <template v-else>
                  <button
                    type="button"
                    class="back-button"
                    aria-label="返回供应商列表"
                    @click="selectProvider()"
                  >
                    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M10 4 6 8l4 4" />
                    </svg>
                    <span>AI 供应商</span>
                  </button>

                  <div class="provider-hero">
                    <span class="hero-icon">
                      <ProviderIcon :id="selected.id" class="hero-svg" />
                    </span>
                    <div class="hero-copy">
                      <h3>{{ selected.name }}</h3>
                      <p v-if="selected.keyUrl" class="hint">
                        获取密钥 · <span class="endpoint">{{ selected.keyUrl }}</span>
                      </p>
                      <p v-else class="hint">使用兼容 OpenAI 协议的本地或远程服务。</p>
                    </div>
                  </div>

                  <div class="fields">
                    <!-- API 密钥 -->
                    <div class="field-group">
                      <div class="field-label">
                        <label for="provider-key">API 密钥</label>
                        <small :class="{ configured: selected.configured && !provider.clear, clearing: provider.clear }">
                          {{
                            provider.clear
                              ? '保存后清除'
                              : selected.configured
                                ? `已配置 ${selected.keyPreview || '***'}`
                                : '未配置'
                          }}
                        </small>
                      </div>
                      <div class="control-row">
                        <input
                          id="provider-key"
                          v-model="provider.value"
                          name="apiKey"
                          :type="showKey ? 'text' : 'password'"
                          autocomplete="off"
                          :disabled="provider.clear"
                          placeholder="留空保留已存密钥"
                        />
                        <button
                          type="button"
                          class="ctrl-btn icon-only"
                          :disabled="provider.clear"
                          :title="showKey ? '隐藏密钥' : '显示密钥'"
                          :aria-label="showKey ? '隐藏密钥' : '显示密钥'"
                          @click="showKey = !showKey"
                        >
                          <svg v-if="showKey" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M2.5 2.5l11 11M6.6 6.6a2 2 0 0 0 2.8 2.8" />
                            <path d="M4.2 4.7C2.9 5.6 2 6.8 1.5 8c1.1 2.5 3.6 4.2 6.5 4.2 1.2 0 2.4-.3 3.4-.9M7.2 3.8c.3 0 .5-.1.8-.1 2.9 0 5.4 1.7 6.5 4.3-.4.9-1 1.7-1.7 2.4" />
                          </svg>
                          <svg v-else viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M1.5 8C2.6 5.4 5.1 3.7 8 3.7S13.4 5.4 14.5 8C13.4 10.6 10.9 12.3 8 12.3S2.6 10.6 1.5 8Z" />
                            <circle cx="8" cy="8" r="2" />
                          </svg>
                        </button>
                        <button
                          type="button"
                          class="ctrl-btn"
                          :class="{ danger: !provider.clear && selected.configured }"
                          :aria-label="provider.clear ? '撤销清除 API 密钥' : '清除 API 密钥'"
                          @click="provider.clear = !provider.clear; provider.value = ''; showKey = false"
                        >
                          {{ provider.clear ? '撤销' : '清除' }}
                        </button>
                      </div>
                    </div>

                    <!-- 模型 + 获取模型 -->
                    <div class="field-group">
                      <label for="provider-model">模型</label>
                      <div class="control-row">
                        <input id="provider-model" v-model="provider.model" name="model" required />
                        <button
                          type="button"
                          class="ctrl-btn accent"
                          data-fetch-models
                          :disabled="fetching || provider.clear"
                          @click="loadModels"
                        >
                          <svg v-if="fetching" class="btn-icon spinning" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                            <path d="M13 8a5 5 0 1 1-1.5-3.6" />
                          </svg>
                          <span>{{ fetching ? '获取中…' : '获取模型' }}</span>
                        </button>
                      </div>
                      <p v-if="modelError" class="hint model-message" role="status">{{ modelError }}</p>

                      <div v-if="options.length" class="model-results">
                        <div class="model-filter-wrap">
                          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true">
                            <circle cx="7.2" cy="7.2" r="4.2" />
                            <path d="m10.4 10.4 2.8 2.8" />
                          </svg>
                          <input v-model="modelFilter" aria-label="筛选模型" placeholder="筛选可用模型…" />
                        </div>
                        <p v-if="!filteredModels.length" class="hint model-message">没有匹配模型</p>
                        <ul v-else class="model-list thin-scroll" aria-label="可用模型">
                          <li v-for="option in filteredModels" :key="option.id">
                            <button
                              type="button"
                              class="model-option"
                              :aria-pressed="provider.model === option.id"
                              :data-model="option.id"
                              @click="provider.model = option.id; resetModelResults()"
                            >
                              <span>{{ option.label }}</span>
                              <svg
                                v-if="provider.model === option.id"
                                viewBox="0 0 16 16"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="1.8"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                aria-hidden="true"
                              >
                                <path d="M3.5 8.5 6.5 11.5 12.5 4.8" />
                              </svg>
                            </button>
                          </li>
                        </ul>
                      </div>
                    </div>

                    <!-- 默认端点 -->
                    <div class="field-group">
                      <p class="field-label-plain">{{ selected.id === 'custom' ? '默认端点' : '官方默认端点' }}</p>
                      <p class="endpoint default-endpoint">{{ selected.defaultBaseUrl }}</p>
                    </div>

                    <!-- 折叠高级 Base URL -->
                    <div class="field-group">
                      <button
                        type="button"
                        class="advanced-toggle"
                        :aria-expanded="advanced"
                        @click="advanced = !advanced"
                      >
                        <svg :class="{ open: advanced }" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                          <path d="m6 4 4 4-4 4" />
                        </svg>
                        <span>高级设置</span>
                      </button>
                      <label v-if="advanced" class="advanced-field">
                        自定义 Base URL
                        <input
                          v-model="provider.baseUrl"
                          name="baseUrl"
                          type="url"
                          :placeholder="selected.defaultBaseUrl"
                        />
                      </label>
                    </div>
                  </div>
                </template>
              </template>

              <!-- 2. 曲库与播放 -->
              <template v-if="form && section === 'library'">
                <div class="section-head">
                  <h3>曲库与播放</h3>
                  <p class="hint">配置本地扫描路径、下载目录与转码参数。</p>
                </div>

                <div class="fields">
                  <div class="field-group">
                    <label for="music-dir">音乐目录</label>
                    <div class="control-row">
                      <input id="music-dir" v-model="form.musicDir" placeholder="默认音乐目录" />
                      <button type="button" class="ctrl-btn" @click="choose('musicDir')">选择</button>
                    </div>
                  </div>

                  <div class="field-group">
                    <label for="download-dir">下载目录</label>
                    <div class="control-row">
                      <input id="download-dir" v-model="form.downloadDir" placeholder="默认音乐目录" />
                      <button type="button" class="ctrl-btn" @click="choose('downloadDir')">选择</button>
                    </div>
                  </div>

                  <div class="two-col-row">
                    <label class="field-group">
                      ffmpeg 路径
                      <input v-model="form.ffmpegBin" />
                    </label>
                    <label class="field-group compact-num">
                      并发下载
                      <input v-model.number="form.downloadConcurrency" type="number" min="1" max="8" required />
                    </label>
                  </div>

                  <div class="restore-card">
                    <div>
                      <p class="restore-title">已移出曲目</p>
                      <p class="hint">恢复此前仅从列表中隐藏但未删除文件的曲目。</p>
                    </div>
                    <button type="button" class="ctrl-btn" :disabled="restoring" @click="restore">
                      {{ restoring ? '恢复中…' : '恢复已移出曲目' }}
                    </button>
                  </div>
                </div>
              </template>

              <!-- 3. B站与外观 -->
              <template v-if="form && section === 'appearance'">
                <div class="section-head">
                  <h3>B站与外观</h3>
                  <p class="hint">管理 B 站凭据、弹幕叠加层与低功耗渲染选项。</p>
                </div>

                <div class="fields">
                  <div class="field-group">
                    <div class="field-label">
                      <label for="bili-cookie">B站 SESSDATA</label>
                      <small :class="{ configured: settings?.biliCookieConfigured && !bili.clear, clearing: bili.clear }">
                        {{
                          bili.clear
                            ? '保存后清除'
                            : settings?.biliCookieConfigured
                              ? `已配置 ${settings.biliCookiePreview || '***'}`
                              : '未配置'
                        }}
                      </small>
                    </div>
                    <div class="control-row">
                      <input
                        id="bili-cookie"
                        v-model="bili.value"
                        type="password"
                        autocomplete="off"
                        :disabled="bili.clear"
                        placeholder="留空保留已存凭据"
                      />
                      <button
                        type="button"
                        class="ctrl-btn"
                        @click="bili.clear = !bili.clear; bili.value = ''"
                      >
                        {{ bili.clear ? '撤销清除' : '清除' }}
                      </button>
                    </div>
                  </div>

                  <div class="toggle-group">
                    <label class="toggle-row">
                      <span class="toggle-copy">
                        <span class="toggle-title">显示弹幕</span>
                        <span class="hint">播放 B 站曲目时在舞台叠加弹幕</span>
                      </span>
                      <input v-model="form.danmakuEnabled" type="checkbox" class="toggle-input" />
                    </label>

                    <label class="toggle-row">
                      <span class="toggle-copy">
                        <span class="toggle-title">低功耗模式</span>
                        <span class="hint">关闭 Canvas 2D 极光音频可视化以节省电量</span>
                      </span>
                      <input v-model="form.lowPowerMode" type="checkbox" class="toggle-input" />
                    </label>
                  </div>
                </div>
              </template>
            </div>
          </div>

          <!-- 固定底部操作栏 -->
          <footer class="dialog-footer">
            <button type="button" class="ctrl-btn ghost" :disabled="checking" @click="checkUpdates">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M13 8a5 5 0 1 1-1.35-3.42M13 3.2v2.7h-2.7" />
              </svg>
              <span>{{ checking ? '检查中…' : '检查更新' }}</span>
            </button>

            <div class="footer-actions">
              <button type="button" class="ctrl-btn" :disabled="saving" @click="system.closeSettings()">
                {{ system.onboardingHandled ? '取消' : '跳过' }}
              </button>
              <button class="save-btn" type="submit" :disabled="saving || !form">
                {{ saving ? '保存中…' : selected ? '设为当前并保存' : '保存设置' }}
              </button>
            </div>
          </footer>
        </form>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.settings-backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: rgba(4, 6, 11, 0.74);
  backdrop-filter: blur(8px);
}

.settings-dialog {
  width: min(740px, calc(100vw - 48px));
  height: min(500px, calc(100vh - 96px));
  overflow: hidden;
  color: var(--fg-primary);
  background: #111520;
  border: 1px solid var(--border-default);
  border-radius: 14px;
  box-shadow:
    0 28px 80px rgba(0, 0, 0, 0.68),
    inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

form {
  height: 100%;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
}

.dialog-header,
.dialog-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 11px 16px;
  background: #151a27;
}

.dialog-header {
  border-bottom: 1px solid var(--border-subtle);
}

.dialog-footer {
  border-top: 1px solid var(--border-subtle);
}

.header-brand {
  display: flex;
  align-items: center;
  gap: 8px;
}

h2 {
  font-size: 15px;
  font-weight: 620;
  letter-spacing: 0.01em;
}

h3 {
  font-size: 15px;
  font-weight: 600;
  color: var(--fg-primary);
}

.onboarding-badge {
  padding: 2px 7px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 550;
  color: var(--accent-soft);
  background: var(--accent-dim);
  border: 1px solid rgba(74, 212, 180, 0.25);
}

.close-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 7px;
  border: 0;
  color: var(--fg-secondary);
  background: transparent;
  transition: background-color 0.14s, color 0.14s;
}

.close-button svg {
  width: 14px;
  height: 14px;
}

.close-button:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.08);
}

/* Main two-column shell */
.settings-main {
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template-columns: 152px minmax(0, 1fr);
}

.settings-nav {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 12px 9px;
  background: #0d111a;
  border-right: 1px solid var(--border-subtle);
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border-radius: 8px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--fg-secondary);
  font-size: 12px;
  font-weight: 500;
  text-align: left;
  transition: background-color 0.15s, color 0.15s, border-color 0.15s;
}

.nav-icon {
  width: 14.5px;
  height: 14.5px;
  flex-shrink: 0;
  opacity: 0.78;
}

.nav-item:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.05);
}

.nav-item[aria-current="page"] {
  color: var(--accent-bright);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.24);
}

.nav-item[aria-current="page"] .nav-icon {
  opacity: 1;
  color: var(--accent);
}

/* Independent scroll area */
.settings-content {
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 16px 18px 18px;
}

.section-head {
  margin-bottom: 13px;
}

.section-head .hint {
  margin-top: 3px;
}

.error-banner {
  margin-bottom: 10px;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--color-danger-dim);
  border: 1px solid rgba(240, 113, 120, 0.28);
  color: #ffb8be;
  font-size: 12px;
}

/* Provider 2-column grid */
.provider-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.provider-card {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 9px 10px;
  border-radius: 10px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.032);
  text-align: left;
  transition: background-color 0.15s var(--ease-out), border-color 0.15s var(--ease-out), transform 0.14s var(--ease-out);
}

.provider-card:hover {
  background: rgba(255, 255, 255, 0.065);
  border-color: var(--border-default);
}

.provider-card.current {
  background: linear-gradient(135deg, rgba(74, 212, 180, 0.13) 0%, rgba(74, 212, 180, 0.05) 100%);
  border-color: var(--accent-border);
}

.provider-icon-wrap {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.055);
  border: 1px solid var(--border-subtle);
  color: var(--fg-secondary);
  flex-shrink: 0;
  transition: color 0.15s, border-color 0.15s, background-color 0.15s;
}

.provider-card.current .provider-icon-wrap {
  color: var(--accent-soft);
  background: rgba(74, 212, 180, 0.14);
  border-color: rgba(74, 212, 180, 0.28);
}

.provider-svg {
  width: 16px;
  height: 16px;
}

.provider-info {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.provider-name {
  font-size: 12.5px;
  font-weight: 560;
  color: var(--fg-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.provider-state {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 10.5px;
  color: var(--fg-muted);
}

.state-dot {
  width: 5.5px;
  height: 5.5px;
  border-radius: 50%;
  background: #535f73;
}

.state-dot.configured {
  background: var(--accent);
  box-shadow: 0 0 6px rgba(74, 212, 180, 0.55);
}

.current-pill {
  flex-shrink: 0;
  padding: 2px 7px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 600;
  color: var(--accent-bright);
  background: rgba(74, 212, 180, 0.18);
  border: 1px solid rgba(74, 212, 180, 0.3);
}

.card-chevron {
  width: 13px;
  height: 13px;
  flex-shrink: 0;
  color: var(--fg-muted);
  opacity: 0.65;
  transition: transform 0.15s, opacity 0.15s;
}

.provider-card:hover .card-chevron {
  opacity: 1;
  transform: translateX(2px);
}

/* Single provider detail view */
.back-button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-bottom: 10px;
  padding: 3px 6px 3px 2px;
  border-radius: 6px;
  border: 0;
  background: transparent;
  color: var(--accent-soft);
  font-size: 12px;
  font-weight: 500;
  transition: background-color 0.14s;
}

.back-button svg {
  width: 14px;
  height: 14px;
}

.back-button:hover {
  background: var(--accent-dim);
}

.provider-hero {
  display: flex;
  align-items: center;
  gap: 11px;
  margin-bottom: 14px;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid var(--border-subtle);
}

.hero-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 9px;
  background: var(--accent-dim);
  border: 1px solid rgba(74, 212, 180, 0.25);
  color: var(--accent-soft);
  flex-shrink: 0;
}

.hero-svg {
  width: 19px;
  height: 19px;
}

.hero-copy {
  min-width: 0;
}

.hero-copy .hint {
  margin-top: 2px;
}

/* Fields */
.fields {
  display: flex;
  flex-direction: column;
  gap: 13px;
}

.field-group {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.field-label {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.field-label small.configured {
  color: var(--accent-soft);
}

.field-label small.clearing {
  color: var(--color-danger);
}

label,
.field-label-plain {
  font-size: 12px;
  font-weight: 500;
  color: var(--fg-secondary);
}

.control-row {
  display: flex;
  align-items: center;
  gap: 7px;
}

input:not([type="checkbox"]) {
  width: 100%;
  min-width: 0;
  height: 32px;
  padding: 0 10px;
  border-radius: 8px;
  border: 1px solid var(--border-default);
  background: rgba(9, 12, 18, 0.78);
  color: var(--fg-primary);
  font-size: 12px;
  outline: none;
  transition: border-color 0.16s, box-shadow 0.16s;
}

input:not([type="checkbox"])::placeholder {
  color: var(--fg-muted);
}

input:not([type="checkbox"]):focus {
  border-color: var(--accent-border);
  box-shadow: 0 0 0 3px rgba(74, 212, 180, 0.10);
}

input:not([type="checkbox"]):disabled {
  opacity: 0.45;
}

.two-col-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 110px;
  gap: 10px;
}

.endpoint {
  font-family: var(--font-mono);
  overflow-wrap: anywhere;
  user-select: text;
}

.default-endpoint {
  padding: 7px 10px;
  border-radius: 8px;
  border: 1px solid var(--border-subtle);
  background: rgba(9, 12, 18, 0.56);
  color: var(--fg-secondary);
  font-size: 11px;
}

.hint,
small {
  color: var(--fg-muted);
  font-size: 11px;
}

/* Searchable model dropdown */
.model-message {
  margin-top: 2px;
}

.model-results {
  margin-top: 4px;
  padding: 7px;
  border-radius: 9px;
  border: 1px solid var(--border-default);
  background: #0c1018;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.model-filter-wrap {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  height: 28px;
  border-radius: 6px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
}

.model-filter-wrap svg {
  width: 12.5px;
  height: 12.5px;
  color: var(--fg-muted);
  flex-shrink: 0;
}

.model-filter-wrap input {
  height: 100%;
  padding: 0;
  border: 0;
  background: transparent;
  box-shadow: none !important;
}

.model-list {
  max-height: 136px;
  overflow-y: auto;
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.model-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 5px 8px;
  border-radius: 6px;
  border: 0;
  background: transparent;
  color: var(--fg-secondary);
  font-family: var(--font-mono);
  font-size: 11px;
  text-align: left;
  white-space: normal;
  overflow-wrap: anywhere;
  transition: background-color 0.13s, color 0.13s;
}

.model-option svg {
  width: 13px;
  height: 13px;
  color: var(--accent);
  flex-shrink: 0;
}

.model-option:hover {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.model-option[aria-pressed="true"] {
  color: var(--accent-soft);
  background: var(--accent-dim);
}

/* Collapsible advanced */
.advanced-toggle {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  align-self: flex-start;
  padding: 2px 0;
  border: 0;
  background: transparent;
  color: var(--fg-secondary);
  font-size: 11.5px;
  font-weight: 500;
}

.advanced-toggle svg {
  width: 13px;
  height: 13px;
  transition: transform 0.18s var(--ease-out);
}

.advanced-toggle svg.open {
  transform: rotate(90deg);
}

.advanced-toggle:hover {
  color: var(--fg-primary);
}

.advanced-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  margin-top: 2px;
}

/* Restore & toggles */
.restore-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.028);
}

.restore-title {
  font-size: 12.5px;
  font-weight: 550;
  color: var(--fg-primary);
}

.toggle-group {
  display: flex;
  flex-direction: column;
  border-radius: 10px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.028);
  overflow: hidden;
}

.toggle-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 12px;
  cursor: pointer;
}

.toggle-row + .toggle-row {
  border-top: 1px solid var(--border-subtle);
}

.toggle-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.toggle-title {
  font-size: 12.5px;
  font-weight: 550;
  color: var(--fg-primary);
}

.toggle-input {
  appearance: none;
  position: relative;
  width: 34px;
  height: 19px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.14);
  border: 1px solid var(--border-default);
  flex-shrink: 0;
  cursor: pointer;
  transition: background-color 0.18s var(--ease-out), border-color 0.18s var(--ease-out);
}

.toggle-input::after {
  content: "";
  position: absolute;
  top: 2px;
  left: 2px;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: #edf1f7;
  transition: transform 0.18s var(--ease-out);
}

.toggle-input:checked {
  background: var(--accent);
  border-color: var(--accent);
}

.toggle-input:checked::after {
  transform: translateX(15px);
  background: var(--accent-fg);
}

/* Buttons */
.ctrl-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 32px;
  padding: 0 11px;
  border-radius: 8px;
  border: 1px solid var(--border-default);
  background: rgba(255, 255, 255, 0.045);
  color: var(--fg-primary);
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
  transition: background-color 0.14s, border-color 0.14s, color 0.14s;
}

.ctrl-btn svg {
  width: 13.5px;
  height: 13.5px;
}

.ctrl-btn.icon-only {
  width: 32px;
  padding: 0;
  flex-shrink: 0;
}

.ctrl-btn:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.09);
  border-color: var(--border-strong);
}

.ctrl-btn.accent {
  color: var(--accent-soft);
  background: var(--accent-dim);
  border-color: rgba(74, 212, 180, 0.28);
}

.ctrl-btn.accent:hover:not(:disabled) {
  background: var(--accent-dim-hover);
}

.ctrl-btn.danger:hover:not(:disabled) {
  color: var(--color-danger);
  border-color: rgba(240, 113, 120, 0.35);
  background: var(--color-danger-dim);
}

.ctrl-btn.ghost {
  border-color: transparent;
  background: transparent;
  color: var(--fg-secondary);
}

.ctrl-btn.ghost:hover:not(:disabled) {
  color: var(--fg-primary);
  background: rgba(255, 255, 255, 0.06);
}

.ctrl-btn:disabled {
  opacity: 0.45;
}

.btn-icon.spinning {
  animation: spin-slow 0.9s linear infinite;
}

.footer-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.save-btn {
  height: 32px;
  padding: 0 14px;
  border-radius: 8px;
  border: 1px solid transparent;
  background: var(--accent);
  color: var(--accent-fg);
  font-size: 12px;
  font-weight: 620;
  white-space: nowrap;
  box-shadow: 0 2px 12px rgba(74, 212, 180, 0.24);
  transition: background-color 0.15s, box-shadow 0.15s;
}

.save-btn:hover:not(:disabled) {
  background: var(--accent-soft);
  box-shadow: 0 4px 16px rgba(74, 212, 180, 0.32);
}

.save-btn:disabled {
  opacity: 0.45;
}

button:focus-visible,
input:focus-visible {
  outline: 2px solid var(--accent-soft);
  outline-offset: 1px;
}

@media (max-width: 620px) {
  .settings-main {
    grid-template-columns: 118px minmax(0, 1fr);
  }
  .settings-nav {
    padding-inline: 6px;
  }
  .settings-content {
    padding-inline: 12px;
  }
  .provider-grid {
    grid-template-columns: 1fr;
  }
}
</style>
