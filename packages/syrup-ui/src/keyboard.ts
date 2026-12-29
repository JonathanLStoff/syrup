import { baseStyle } from "./param-element";

const NAMES = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
/** The computer keys that play, from C up, by their place on the keyboard. */
const CODES = "KeyA KeyW KeyS KeyE KeyD KeyF KeyT KeyG KeyY KeyH KeyU KeyJ KeyK KeyO KeyL KeyP Semicolon".split(" ");
const isBlack = (key: number) => NAMES[key % 12]!.length > 1;
const nameOf = (key: number) => `${NAMES[key % 12]}${Math.floor(key / 12) - 1}`;

/**
 * Plays the plugin with the mouse, touch or computer keys: `<syrup-keyboard low="48" high="72">`.
 *
 * The keys A to `;` play while it has the focus, and Z and X change the octave. Presses near the
 * front edge of a key are louder.
 */
export class SyrupKeyboard extends HTMLElement {
  static observedAttributes = ["low", "high", "channel"];

  private readonly root = this.attachShadow({ mode: "open" });
  /** The key that each pointer or computer key holds. */
  private readonly held = new Map<string, number>();
  private end?: AbortController;

  connectedCallback() {
    this.build();
  }

  disconnectedCallback() {
    this.releaseAll();
    this.end?.abort();
  }

  attributeChangedCallback() {
    if (this.isConnected) this.build();
  }

  private number(name: string, fallback: number, most: number) {
    const value = Number.parseInt(this.getAttribute(name) ?? "", 10);
    return Number.isNaN(value) ? fallback : Math.min(most, Math.max(0, value));
  }

  private key(key: number) {
    return this.root.querySelector<HTMLElement>(`[data-key="${key}"]`);
  }

  private press(by: string, key: number, velocity: number) {
    if (this.held.get(by) === key || key > 127) return;
    this.release(by);
    this.held.set(by, key);
    window.syrup?.note(key, velocity, this.number("channel", 1, 16) - 1);
    this.key(key)?.setAttribute("aria-pressed", "true");
  }

  private release(by: string) {
    const key = this.held.get(by);
    if (key === undefined) return;
    this.held.delete(by);
    if ([...this.held.values()].includes(key)) return;
    window.syrup?.note(key, 0, this.number("channel", 1, 16) - 1);
    this.key(key)?.setAttribute("aria-pressed", "false");
  }

  private releaseAll() {
    [...this.held.keys()].forEach((by) => this.release(by));
  }

  private build() {
    this.disconnectedCallback();
    this.end = new AbortController();
    const { signal } = this.end;
    const low = this.number("low", 48, 126);
    const high = Math.max(low + 1, this.number("high", 72, 127));
    let octave = Math.ceil(low / 12) * 12;
    let current = low;

    const css = document.createElement("style");
    css.textContent = `${baseStyle}
      :host { display: block; height: 80px; }
      [part="keys"] { display: flex; height: 100%; touch-action: none; }
      button { box-sizing: border-box; margin: 0; padding: 0; border: 1px solid #18181b; border-radius: 0 0 4px 4px; cursor: pointer; }
      [part="white"] { flex: 1; min-width: 0; background: #f4f4f5; }
      [part="black"] { z-index: 1; flex: 0 0 var(--_black); height: 62%; margin: 0 calc(var(--_black) / -2); background: #27272a; }
      button[aria-pressed="true"] { background: var(--_accent); }`;
    const keys = document.createElement("div");
    keys.setAttribute("part", "keys");
    keys.setAttribute("role", "group");
    keys.setAttribute("aria-label", this.getAttribute("label") ?? "Keyboard");
    let whites = 0;
    for (let key = low; key <= high; key += 1) {
      const button = document.createElement("button");
      button.type = "button";
      button.tabIndex = key === low ? 0 : -1;
      button.dataset.key = String(key);
      button.setAttribute("part", isBlack(key) ? "black" : "white");
      button.setAttribute("aria-label", nameOf(key));
      button.setAttribute("aria-pressed", "false");
      keys.append(button);
      if (!isBlack(key)) whites += 1;
    }
    keys.style.setProperty("--_black", `${(60 / whites).toFixed(3)}%`);
    this.root.replaceChildren(css, keys);

    const focus = (key: number) => {
      this.key(current)?.setAttribute("tabindex", "-1");
      current = Math.min(high, Math.max(low, key));
      this.key(current)?.setAttribute("tabindex", "0");
      this.key(current)?.focus({ preventScroll: true });
    };
    const under = (event: PointerEvent) => {
      const found = this.root.elementFromPoint(event.clientX, event.clientY);
      const key = (found as HTMLElement | null)?.dataset?.key;
      if (key === undefined) return undefined;
      const box = found!.getBoundingClientRect();
      const depth = (event.clientY - box.top) / box.height;
      return { key: Number(key), velocity: Math.min(1, 0.3 + depth * 0.7) };
    };
    const slide = (event: PointerEvent) => {
      const place = under(event);
      if (place) this.press(`p${event.pointerId}`, place.key, place.velocity);
    };
    const lift = (event: PointerEvent) => this.release(`p${event.pointerId}`);
    keys.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      keys.setPointerCapture(event.pointerId);
      const place = under(event);
      if (place) focus(place.key);
      slide(event);
    });
    keys.addEventListener("pointermove", (event) => {
      if (keys.hasPointerCapture(event.pointerId)) slide(event);
    });
    keys.addEventListener("lostpointercapture", lift);
    keys.addEventListener("keydown", (event) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[event.key];
      const note = CODES.indexOf(event.code);
      if (step) focus(current + step);
      else if (event.key === " " || event.key === "Enter") {
        if (!event.repeat) this.press("focus", current, 0.8);
      } else if (event.code === "KeyZ") octave = Math.max(0, octave - 12);
      else if (event.code === "KeyX") octave = Math.min(108, octave + 12);
      else if (note >= 0) {
        if (!event.repeat) this.press(event.code, octave + note, 0.8);
      } else return;
      event.preventDefault();
    });
    keys.addEventListener("keyup", (event) => {
      this.release(event.key === " " || event.key === "Enter" ? "focus" : event.code);
    });
    keys.addEventListener("focusout", (event) => {
      if (!keys.contains(event.relatedTarget as Node | null)) this.releaseAll();
    });
    window.addEventListener("blur", () => this.releaseAll(), { signal });
  }
}

if (!customElements.get("syrup-keyboard")) customElements.define("syrup-keyboard", SyrupKeyboard);
