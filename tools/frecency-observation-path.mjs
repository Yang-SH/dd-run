import { homedir } from "node:os";
import { join } from "node:path";

const OBSERVATION_FILE = "frecency-observations.jsonl";

export function defaultObservationPath(platform, env, home = homedir()) {
  if (platform === "win32") {
    const appdata = env.APPDATA !== undefined ? env.APPDATA : join(home, "AppData", "Roaming");
    return join(appdata, "dd-run", OBSERVATION_FILE);
  }
  if (platform === "darwin") {
    return join(home, "Library", "Application Support", "dd-run", OBSERVATION_FILE);
  }
  const configHome = env.XDG_CONFIG_HOME !== undefined
    ? env.XDG_CONFIG_HOME
    : join(home, ".config");
  return join(configHome, "dd-run", OBSERVATION_FILE);
}
