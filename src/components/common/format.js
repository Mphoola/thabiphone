const UNITS = ["MB", "GB"];

export function formatBytes(bytes) {
  const megabytes = bytes / 1e6;
  const large = megabytes >= 1000;
  return `${large ? (megabytes / 1000).toFixed(1) : Math.round(megabytes)} ${UNITS[Number(large)]}`;
}
