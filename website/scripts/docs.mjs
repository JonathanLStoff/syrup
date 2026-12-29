import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";

const isPublic = !process.env.PUBLIC_SOURCE_PENDING;
const root = join(import.meta.dirname, "../..");
const out = join(import.meta.dirname, "../src/content/docs/docs");
const source = "https://github.com/JonathanLStoff/syrup/blob/main/";

const pages = readdirSync(join(root, "docs"), { recursive: true })
  .map((name) => name.replaceAll("\\", "/"))
  .filter((name) => name.endsWith(".md") && (isPublic || !name.startsWith("adr/")));
const slug = (name) => name.replace(/(README)?\.md$/, "").replace(/\/$/, "");

function link(from, whole, text, target) {
  if (/^([a-z]+:|#)/.test(target)) return whole;
  const [path, anchor] = target.split("#");
  const file = posix.normalize(posix.join("docs", posix.dirname(from), path));
  const page = file.replace(/^docs\//, "");
  if (pages.includes(page)) return `[${text}](/syrup/docs/${slug(page)}/${anchor ? `#${anchor}` : ""})`;
  return isPublic ? `[${text}](${source}${file})` : text;
}

rmSync(out, { recursive: true, force: true });
const cards = [];
for (const name of pages) {
  const text = readFileSync(join(root, "docs", name), "utf8").replaceAll("\r\n", "\n");
  const [, title, body] = text.match(/^# (.+)\n([\s\S]*)$/) ?? [];
  if (!title) throw new Error(`docs/${name} must start with a "# Title" line`);
  const linked = body.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (whole, label, target) => link(name, whole, label, target));
  const plain = title.replaceAll("`", "").replace(/^SYRUP /, "").replace(/^\w/, (letter) => letter.toUpperCase());
  const file = join(out, name.replace(/README\.md$/, "index.md"));
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `---\ntitle: ${JSON.stringify(plain)}\n---\n${linked}`);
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

Run the first two commands from a copy of the Syrup repository.${isPublic ? "" : " The source is not on GitHub yet, so these commands will work once it is."}

## Every guide

${cards.join("\n")}
`,
);
