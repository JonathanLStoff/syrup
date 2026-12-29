import { baseStyle } from "./param-element";
import type { PresetEntry, Presets } from "./syrup";

const css = `${baseStyle}
  :host { position: relative; display: flex; flex-direction: row; gap: 4px; }
  button, input { box-sizing: border-box; height: 26px; padding: 0 8px; border: 1px solid var(--_track); border-radius: 4px; background: var(--_surface); color: inherit; font: inherit; }
  button:disabled { opacity: 0.4; }
  button:hover:enabled { border-color: var(--_muted); }
  [part="name"] { flex: 1; min-width: 0; overflow: hidden; text-align: left; text-overflow: ellipsis; white-space: nowrap; }
  [part="panel"] { position: absolute; z-index: 10; inset: 30px 0 auto; display: flex; flex-direction: column; gap: 6px; max-height: var(--syrup-preset-list-height, 180px); padding: 6px; border: 1px solid var(--_track); border-radius: 6px; background: var(--_surface); box-shadow: 0 8px 24px rgb(0 0 0 / 0.5); }
  [part="panel"][hidden] { display: none; }
  .row { display: flex; gap: 4px; }
  .row input { flex: 1; min-width: 0; background: transparent; }
  [part="list"] { overflow-y: auto; scrollbar-color: var(--_muted) transparent; scrollbar-width: thin; }
  .preset { display: flex; }
  .preset button { border: 0; background: none; }
  .preset:hover, .preset[data-current] { background: var(--_track); border-radius: 4px; }
  .preset .load { flex: 1; min-width: 0; overflow: hidden; text-align: left; text-overflow: ellipsis; white-space: nowrap; }
  .preset small, .category { color: var(--_muted); }
  .category { padding: 6px 8px 2px; }
  [aria-pressed="true"] { color: var(--_accent); }
  [part="undo"] svg { display: block; width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  [part="error"] { color: #f87171; }
  [part="error"]:empty { display: none; }
  @media (pointer: coarse) {
    :host { gap: 6px; font-size: 14px; }
    button, input { height: 40px; padding: 0 12px; border-radius: 8px; }
    [part="panel"] { inset: 46px 0 auto; border-radius: 10px; }
  }`;

function button(text: string, label: string, run: () => void) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = text;
  button.title = label;
  button.setAttribute("aria-label", label);
  button.addEventListener("click", run);
  return button;
}

function field(label: string) {
  const field = document.createElement("input");
  field.placeholder = label;
  field.setAttribute("aria-label", label);
  field.spellcheck = false;
  return field;
}

/** Shows the preset in use, with a searchable list, saving, favorites, undo and A/B comparison. */
export class SyrupPresetBar extends HTMLElement {
  private readonly root = this.attachShadow({ mode: "open" });
  private stop?: () => void;

  connectedCallback() {
    const presets = window.syrup?.presets;
    this.root.replaceChildren();
    if (!presets) return;
    const style = document.createElement("style");
    style.textContent = css;

    const name = button("", "Presets", () => open(panel.hidden));
    name.setAttribute("part", "name");
    name.setAttribute("aria-expanded", "false");
    const undo = button("", "Undo preset load", () => presets.undo());
    undo.setAttribute("part", "undo");
    undo.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3 2.5 6.5 6 10M2.5 6.5h7a4 4 0 0 1 0 8H7" /></svg>`;
    const slot = button("A", "", () => presets.switchSlot());

    const panel = document.createElement("div");
    panel.setAttribute("part", "panel");
    panel.hidden = true;
    const search = field("Search");
    search.type = "search";
    const favorites = button("★", "Only favorites", () => {
      favorites.setAttribute("aria-pressed", String(!isPressed(favorites)));
      list();
    });
    const isPressed = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
    favorites.setAttribute("aria-pressed", "false");
    const rows = document.createElement("div");
    rows.setAttribute("part", "list");
    const newName = field("Preset name");
    const category = field("Category");
    const save = button("Save", "Save as a preset", () => {
      const existing = replaceable();
      const info = { name: newName.value, category: category.value };
      presets.save(existing ? { ...existing, ...info } : info, !!existing);
    });
    const error = document.createElement("div");
    error.setAttribute("part", "error");
    error.setAttribute("role", "alert");
    const row = (...items: HTMLElement[]) => {
      const row = document.createElement("div");
      row.className = "row";
      row.append(...items);
      return row;
    };
    panel.append(row(search, favorites), rows, row(newName, category, save), error);

    const replaceable = () => {
      const wanted = newName.value.trim().toLowerCase();
      return presets.list.find((entry) => !entry.factory && entry.name.toLowerCase() === wanted);
    };
    const offerSave = () => {
      save.textContent = replaceable() ? "Replace" : "Save";
      save.disabled = !newName.value.trim();
    };
    const open = (isOpen: boolean) => {
      panel.hidden = !isOpen;
      name.setAttribute("aria-expanded", String(isOpen));
      if (!isOpen) return;
      const current = presets.list.find((entry) => entry.id === presets.current);
      newName.value = current?.name ?? "";
      category.value = current?.category ?? "";
      offerSave();
      list();
      rows.querySelector("[data-current]")?.scrollIntoView({ block: "center" });
      if (matchMedia("(pointer: fine)").matches) search.focus();
    };
    const list = () => {
      const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
      const groups = new Map<string, PresetEntry[]>();
      for (const entry of presets.list) {
        const text = [entry.name, entry.author, entry.category, ...entry.tags].join("\n");
        if (isPressed(favorites) && !entry.favorite) continue;
        if (!words.every((word) => text.toLowerCase().includes(word))) continue;
        groups.set(entry.category, [...(groups.get(entry.category) ?? []), entry]);
      }
      const items: (HTMLElement | string)[] = [];
      for (const [group, entries] of groups) {
        const title = document.createElement("div");
        title.className = "category";
        title.textContent = group || "Other";
        items.push(title, ...entries.map(preset));
      }
      if (!items.length) items.push("No presets");
      rows.replaceChildren(...items);
    };
    const preset = (entry: PresetEntry) => {
      const item = document.createElement("div");
      item.className = "preset";
      item.toggleAttribute("data-current", entry.id === presets.current);
      const load = button(entry.name, `Load ${entry.name}`, () => presets.load(entry.id));
      load.className = "load";
      if (entry.author) {
        const author = document.createElement("small");
        author.textContent = ` ${entry.author}`;
        load.append(author);
      }
      const star = button(entry.favorite ? "★" : "☆", `Favorite ${entry.name}`, () =>
        presets.setFavorite(entry.id, !entry.favorite),
      );
      star.setAttribute("aria-pressed", String(entry.favorite));
      item.append(load, star);
      if (!entry.factory) {
        const remove = button("✕", `Delete ${entry.name}`, () => {
          if (remove.textContent === "Delete?") presets.delete(entry.id);
          remove.textContent = "Delete?";
        });
        remove.addEventListener("blur", () => (remove.textContent = "✕"));
        item.append(remove);
      }
      return item;
    };
    const show = ({ current, changed, canUndo, slot: side, error: problem }: Presets) => {
      const entry = presets.list.find((entry) => entry.id === current);
      name.textContent = `${entry?.name ?? "No preset"}${changed ? " *" : ""}`;
      name.setAttribute("aria-label", `Presets: ${entry?.name ?? "none"}${changed ? ", changed" : ""}`);
      undo.disabled = !canUndo;
      slot.textContent = side;
      const other = side === "A" ? "B" : "A";
      slot.title = `Compare with ${other}`;
      slot.setAttribute("aria-label", `Side ${side}. Compare with ${other}`);
      error.textContent = problem;
      if (!panel.hidden) {
        list();
        offerSave();
      }
    };

    search.addEventListener("input", list);
    newName.addEventListener("input", offerSave);
    for (const input of [newName, category]) {
      input.addEventListener("keydown", (event) => event.key === "Enter" && save.click());
    }
    this.root.append(
      style,
      button("‹", "Previous preset", () => presets.step(-1)),
      name,
      button("›", "Next preset", () => presets.step(1)),
      undo,
      slot,
      panel,
    );

    const end = new AbortController();
    const { signal } = end;
    const outside = (event: Event) => event.composedPath().includes(this) || open(false);
    window.addEventListener("pointerdown", outside, { signal });
    this.addEventListener(
      "keydown",
      (event) => {
        if (event.key !== "Escape" || panel.hidden) return;
        open(false);
        name.focus();
      },
      { signal },
    );
    show(presets);
    const stop = presets.subscribe(show);
    this.stop = () => {
      stop();
      end.abort();
    };
  }

  disconnectedCallback() {
    this.stop?.();
    this.stop = undefined;
  }
}

if (!customElements.get("syrup-preset-bar")) {
  customElements.define("syrup-preset-bar", SyrupPresetBar);
}
