import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";

const isPublic = !process.env.PUBLIC_SOURCE_PENDING;

export default defineConfig({
  site: "https://jonathanlstoff.github.io",
  base: "/syrup",
  trailingSlash: "always",
  integrations: [
    starlight({
      title: "Syrup",
      disable404Route: true,
      customCss: ["./src/styles/fonts.css", "./src/styles/docs.css"],
      social: [{ icon: "github", label: "GitHub", href: "https://github.com/JonathanLStoff/syrup" }],
      sidebar: [
        { label: "Start here", link: "/docs/" },
        { label: "Make a plugin", items: ["docs/parameters-and-notes", "docs/web-controls", "docs/audio-thread-checks"] },
        { label: "Formats and systems", items: ["docs/plugin-formats", "docs/platforms", "docs/linux-dependencies", "docs/aax-eden-guide"] },
        { label: "How it fits together", items: ["docs/architecture", "docs/modules", "docs/hosting"] },
        ...(isPublic ? [{ label: "Decisions", collapsed: true, items: [{ autogenerate: { directory: "docs/adr" } }] }] : []),
      ],
    }),
  ],
});
