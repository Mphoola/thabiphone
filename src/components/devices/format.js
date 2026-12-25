const STATUS = {
  stopped: "Stopped",
  starting: "Starting",
  restarting: "Restarting",
  running: "Running",
  paused: "Paused",
  stopping: "Shutting down",
  deleting: "Deleting",
  failed: "Failed",
};

export const formatStatus = (status) => STATUS[status];

const SCREENS = { "720p": "Phone, 720p", "1080p": "Phone, 1080p", desktop: "Desktop with windows" };

export const formatResolution = (resolution) => SCREENS[resolution];

// Memory and storage are powers of two here, unlike the sizes of files.
export const formatMegabytes = (megabytes) => `${megabytes / 1024} GB`;

export const formatCores = (cores) => `${cores} ${cores === 1 ? "core" : "cores"}`;
