// How every display names what `getLoad` and `getUsage` have measured.

const percent = (value) => (Number.isFinite(value) ? `${Math.round(value)}%` : "–");
// Android's Settings count 1000 megabytes, and Activity Monitor 1024.
const inAndroid = (bytes) => (bytes / 1000 ** 3).toFixed(1);
const onMac = (bytes) => (bytes / 1024 ** 3).toFixed(1);

// While nothing can be compared yet, the next reading comes soon.
export const pauseAfter = (reading) => (Number.isFinite(reading?.phone?.cpuPercent) ? 2000 : 700);

export function describe(reading) {
  const { phone, computer } = reading ?? {};
  return {
    cpu: percent(phone?.cpuPercent),
    ram: percent((phone?.memoryUsedBytes / phone?.memoryTotalBytes) * 100),
    ramSize: phone
      ? `${inAndroid(phone.memoryUsedBytes)} of ${inAndroid(phone.memoryTotalBytes)} GB`
      : null,
    computerCpu: percent(computer?.cpuPercent),
    // Null until it is known.
    computerCores: computer?.cores ?? null,
    computerRam: computer ? `${onMac(computer.memoryBytes)} GB` : "–",
  };
}
