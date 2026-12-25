import { createPinia } from "pinia";
import { createApp } from "vue";

import App from "./App.vue";
import { router } from "./router.js";
import "./styles/theme.css";
import "./styles/base.css";

// The browser's own menu is of use only where text can be edited.
document.addEventListener("contextmenu", (event) => {
  if (!event.target.closest?.("input, textarea")) event.preventDefault();
});

createApp(App).use(createPinia()).use(router).mount("#app");
