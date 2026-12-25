import { createRouter, createWebHashHistory } from "vue-router";

import AndroidImagesPage from "./pages/AndroidImagesPage.vue";
import ApplicationsPage from "./pages/ApplicationsPage.vue";
import DevicesPage from "./pages/DevicesPage.vue";
import FirstPhonePage from "./pages/FirstPhonePage.vue";
import ScreenPage from "./pages/ScreenPage.vue";
import SettingsPage from "./pages/SettingsPage.vue";

export const routes = [
  { path: "/", redirect: "/devices" },
  { path: "/devices", component: DevicesPage },
  // The screen of Android uses the whole window.
  { path: "/devices/:id", component: ScreenPage, meta: { wholeWindow: true } },
  // The same window, before there is a phone.
  { path: "/first-phone", component: FirstPhonePage, meta: { wholeWindow: true } },
  { path: "/applications", component: ApplicationsPage },
  { path: "/images", component: AndroidImagesPage },
  { path: "/settings", component: SettingsPage },
];

export const router = createRouter({ history: createWebHashHistory(), routes });
