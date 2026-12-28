// What Rust calls the reasons why Windows does not let Android run yet.
const OBSTACLES = ["windows_feature_off", "restart_needed", "virtualization_off"];

export const isObstacle = (error) => OBSTACLES.includes(error?.code);
