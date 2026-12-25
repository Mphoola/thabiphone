import { ref } from "vue";

// What the menu of an app offers, in the dock, on its icon and among all apps.
export function useAppActions({ apps, docked, isOpen, open, close, keep, arrange, onMac }) {
  // What a drag in the dock did, for a screen reader.
  const moved = ref("");
  function place(names, name) {
    arrange(names);
    const app = apps.value.find((one) => one.package === name);
    moved.value = `${app.name}, place ${names.indexOf(name) + 1} of ${names.length}`;
  }

  // The same as a drag, for the keyboard.
  function movesOf(app) {
    const names = docked.value.filter((one) => one.dock !== null).map((one) => one.package);
    const index = names.indexOf(app.package);
    const to = (next) => () => place(names.toSpliced(index, 1).toSpliced(next, 0, app.package), app.package);
    return [
      index > 0 && { label: "Move left", run: to(index - 1) },
      index >= 0 && index < names.length - 1 && { label: "Move right", run: to(index + 1) },
    ].filter(Boolean);
  }

  // `before` runs before an app opens. Only the list of all apps has it, which closes then.
  function actionsFor(app, before) {
    const inDock = app.dock !== null;
    const places = [
      { label: inDock ? "Remove from dock" : "Keep in dock", run: () => keep(app, "dock", !inDock) },
      {
        label: app.desktop ? "Remove from desktop" : "Add to desktop",
        run: () => keep(app, "desktop", !app.desktop),
      },
      ...onMac(app),
    ];
    const start = {
      label: "Open",
      run: () => {
        before?.();
        open(app);
      },
    };
    return [[start], places, before ? [] : movesOf(app), isOpen(app) ? [{ label: "Close", run: () => close(app) }] : []];
  }

  return { moved, place, actionsFor };
}
