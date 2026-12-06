import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import "./style.css";

const app = createApp(App);
// 挂载 Pinia 状态管理
app.use(createPinia());
app.mount("#app");

// 字体非首屏结构依赖，延迟加载避免阻塞初始 UI。
window.setTimeout(() => {
  void import("./loadFonts").then(({ loadFonts }) => loadFonts());
}, 1500);
