import { defineStore } from "pinia";
import { ref } from "vue";

import * as backend from "../services/backend.js";

export const useImagesStore = defineStore("images", () => {
  // Null until Rust has answered.
  const overview = ref(null);
  const error = ref(null);
  // While downloading: { id, stage, receivedBytes, totalBytes }.
  const download = ref(null);

  async function run(request) {
    try {
      overview.value = await request();
      error.value = null;
    } catch (caught) {
      error.value = caught;
    }
  }

  const load = () => run(backend.getImages);
  const select = (id) => run(() => backend.selectImage(id));
  const remove = (id) => run(() => backend.removeImage(id));

  const discard = (id) => run(() => backend.discardImageDownload(id));

  async function start(id) {
    download.value = { id, stage: "starting" };
    await run(() =>
      backend.downloadImage(id, {
        licenseAccepted: true,
        onProgress: (progress) => {
          // A late message must not bring a finished download back.
          if (download.value) download.value = { id, ...progress };
        },
      }),
    );
    download.value = null;
    const failure = error.value;
    if (!failure) return;
    // Shows how much has arrived, and keeps the reason for stopping.
    await load();
    error.value = failure.code === "download_cancelled" ? error.value : failure;
  }

  const cancel = () => backend.cancelImageDownload();

  return { overview, error, download, load, select, remove, discard, start, cancel };
});
