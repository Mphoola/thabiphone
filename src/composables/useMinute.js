import { onUnmounted, ref } from "vue";

const MINUTE = 60_000;

// The time, read once a minute, when the minute begins.
export function useMinute() {
  const now = ref(new Date());
  let timer;
  function tick() {
    now.value = new Date();
    timer = setTimeout(tick, MINUTE - (Date.now() % MINUTE));
  }
  tick();
  onUnmounted(() => clearTimeout(timer));
  return now;
}
