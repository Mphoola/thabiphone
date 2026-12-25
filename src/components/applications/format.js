// The Android version of each API level, from the oldest that apps still use.
const VERSIONS = {
  21: "5.0", 22: "5.1", 23: "6", 24: "7.0", 25: "7.1", 26: "8.0", 27: "8.1", 28: "9", 29: "10",
  30: "11", 31: "12", 32: "12L", 33: "13", 34: "14", 35: "15", 36: "16", 37: "17",
};

export const formatAndroid = (api) => (VERSIONS[api] ? `Android ${VERSIONS[api]}` : `API level ${api}`);

export const formatVersion = (app) => (app.version ? `version ${app.version}` : `version code ${app.versionCode}`);
