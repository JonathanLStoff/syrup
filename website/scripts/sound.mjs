import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const sound = join(import.meta.dirname, "../sound");
const target = "wasm32-unknown-unknown";
const hidden = [[homedir(), "home"], [join(sound, "../.."), "syrup"]].map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
execFileSync("cargo", ["build", "--release", "--locked", "--target", target], {
  cwd: sound,
  stdio: "inherit",
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: hidden.join("\x1f") },
});
const built = process.env.CARGO_TARGET_DIR ?? join(sound, "target");
copyFileSync(join(built, target, "release/syrup_website_sound.wasm"), join(import.meta.dirname, "../public/sound.wasm"));
