import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";

const isPublic = !process.env.PUBLIC_SOURCE_PENDING;
const root = join(import.meta.dirname, "../..");
const out = join(import.meta.dirname, "../src/content/docs/docs");
const source = "https://github.com/JonathanLStoff/syrup/blob/main/";

const pages = readdirSync(join(root, "docs"), { recursive: true })
  .map((name) => name.replaceAll("\\", "/"))
  .filter((name) => name.endsWith(".md") && (isPublic || !name.startsWith("adr/")));
const site = join(import.meta.dirname, "../src/site");
const assets = join(root, "crates/syrup-gui-extra/assets");
const slug = (name) => name.replace(/(README)?\.md$/, "").replace(/\/$/, "");

function link(from, whole, text, target) {
  if (/^([a-z]+:|#)/.test(target)) return whole;
  const [path, anchor] = target.split("#");
  const file = posix.normalize(posix.join("docs", posix.dirname(from), path));
  const page = file.replace(/^docs\//, "");
  if (pages.includes(page)) return `[${text}](/syrup/docs/${slug(page)}/${anchor ? `#${anchor}` : ""})`;
  return isPublic ? `[${text}](${source}${file})` : text;
}

/** Puts the real controls into the page that describes them. */
function withPreview(text) {
  const place = "\n## Using them\n";
  if (text.split(place).length !== 2) throw new Error('docs/web-controls.md must have one "## Using them"');
  const preview = readFileSync(join(site, "preview.html"), "utf8").trim();
  return text.replace(place, () => `\n### Try them\n\n${preview}\n${place}`);
}

const bridge = readFileSync(join(assets, "bridge.js"), "utf8")
  .replace("__SYRUP_START__", "window.syrupPreview.start")
  .replace("__SYRUP_POST__", "(text) => window.syrupPreviewHost(text)");
writeFileSync(
  join(import.meta.dirname, "../public/controls.js"),
  [
    readFileSync(join(site, "preview-host.js"), "utf8"),
    bridge,
    "window.syrup.telemetry = window.syrupPreview.telemetry;",
    readFileSync(join(assets, "syrup-ui.js"), "utf8"),
  ].join("\n"),
);

rmSync(out, { recursive: true, force: true });
const cards = [];
for (const name of pages) {
  const text = readFileSync(join(root, "docs", name), "utf8").replaceAll("\r\n", "\n");
  const [, title, body] = text.match(/^# (.+)\n([\s\S]*)$/) ?? [];
  if (!title) throw new Error(`docs/${name} must start with a "# Title" line`);
  const linked = body.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (whole, label, target) => link(name, whole, label, target));
  const shown = name === "web-controls.md" ? withPreview(linked) : linked;
  const plain = title.replaceAll("`", "").replace(/^SYRUP /, "").replace(/^\w/, (letter) => letter.toUpperCase());
  const file = join(out, name.replace(/README\.md$/, "index.md"));
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `---\ntitle: ${JSON.stringify(plain)}\n---\n${shown}`);
  if (!name.includes("/")) cards.push(`- [${plain}](/syrup/docs/${slug(name)}/)`);
}
writeFileSync(
  join(out, "index.md"),
  `---
title: Start here
---
Syrup is a Rust framework for audio plugins. You write the sound in Rust, draw the window with web tools, and build for CLAP and VST3.

## The shortest path to a plugin

\`\`\`bash
cargo install --path crates/syrup-cli
cargo syrup new my-gain --vendor "My Company" --syrup-path .
cd my-gain
cargo syrup bundle --install
\`\`\`

Add \`--kind instrument\` to the second command to start from a synth instead.

Run the first two commands from a copy of the Syrup repository.${isPublic ? "" : " The source is not on GitHub yet, so these commands will work once it is."}

## Every guide

${cards.join("\n")}
`,
);
