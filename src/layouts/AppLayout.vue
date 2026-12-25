<script setup>
import DropInstaller from "../components/applications/DropInstaller.vue";
import AppIcon from "../components/common/AppIcon.vue";
import ErrorNotice from "../components/common/ErrorNotice.vue";
import QuitNotice from "../components/devices/QuitNotice.vue";
import PhoneLogo from "../components/screen/PhoneLogo.vue";
import { useSettingsStore } from "../stores/settings.js";

const settings = useSettingsStore();

const links = [
  { to: "/devices", icon: "device", label: "Devices" },
  { to: "/applications", icon: "apps", label: "Applications" },
  { to: "/images", icon: "image", label: "Android Images" },
  { to: "/settings", icon: "settings", label: "Settings" },
];
</script>

<template>
  <template v-if="$route.meta.wholeWindow">
    <!-- Another device begins with a new page. -->
    <RouterView :key="$route.params.id" />
    <DropInstaller />
  </template>
  <div v-else class="layout">
    <aside class="sidebar">
      <p class="brand"><PhoneLogo class="logo" />ThabiPhone</p>
      <nav aria-label="Main">
        <RouterLink v-for="link in links" :key="link.to" :to="link.to" class="link">
          <AppIcon :name="link.icon" />
          {{ link.label }}
        </RouterLink>
      </nav>
    </aside>
    <main class="content">
      <ErrorNotice v-if="settings.error" title="Settings problem" :error="settings.error" />
      <RouterView />
    </main>
    <!-- The Applications page shows how the installation goes. -->
    <DropInstaller @install="$router.push('/applications')" />
  </div>
  <QuitNotice />
</template>

<style scoped>
.layout {
  display: grid;
  grid-template-columns: 104px 1fr;
  height: 100vh;
}

.sidebar {
  padding: 16px 8px;
  overflow-y: auto;
  background: var(--surface-sidebar);
  text-align: center;
}

.brand {
  display: grid;
  justify-items: center;
  gap: 6px;
  margin: 0 0 18px;
  font-size: 12px;
  font-weight: 650;
}

.logo {
  width: 40px;
  border-radius: 25%;
  box-shadow: var(--shadow);
}

nav {
  display: grid;
  gap: 4px;
}

.link {
  position: relative;
  display: grid;
  justify-items: center;
  gap: 4px;
  padding: 10px 4px 8px;
  border-radius: 8px;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.25;
  text-decoration: none;

  &:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  &[aria-current="page"] {
    background: var(--raised);
    box-shadow: var(--shadow);
    color: var(--accent);
    font-weight: 600;

    &::before {
      position: absolute;
      inset: 25% auto 25% 0;
      width: 3px;
      border-radius: 2px;
      background: currentColor;
      content: "";
    }
  }
}

.content {
  overflow-y: auto;
  padding: 28px 32px;
}
</style>
