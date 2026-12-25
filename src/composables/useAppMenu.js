// What opens the menu of an app: the right button, a click with Control, or
// the keys for it. The menu opens when the button is let go, because the
// browser would close it again otherwise.
export function useAppMenu(show) {
  return (app) => ({
    contextmenu: (event) => event.preventDefault(),
    pointerup: (event) => {
      if (event.button === 2 || (event.button === 0 && event.ctrlKey)) show(event, app);
    },
    keydown: (event) => {
      const asked =
        event.key === "ContextMenu" ||
        (event.key === "F10" && event.shiftKey) ||
        (event.key === "Enter" && event.ctrlKey);
      if (!asked) return;
      event.preventDefault();
      event.stopPropagation();
      show(event, app);
    },
  });
}
