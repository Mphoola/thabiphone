export function formatServices(image) {
  if (image.playStore) return "Play Store";
  return image.googleServices ? "Google services" : "no Google services";
}
