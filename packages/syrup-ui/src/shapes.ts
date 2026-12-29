import { baseStyle } from "./param-element";
import type { Param } from "./syrup";

function made(tag: string, part: string, text = "") {
  const element = document.createElement(tag);
  element.setAttribute("part", part);
  element.textContent = text;
  return element;
}

const limit = (value: number) => Math.min(1, Math.max(0, value));

interface Handle {
  /** The parameter that moves from left to right. */
  x?: Param;
  /** The parameter that moves from bottom to top. */
  y?: Param;
  /** The distance in pixels that covers the whole range. */
  size: () => { width: number; height: number };
}

/** Makes `target` a control for one or two parameters, for the mouse, touch and keyboard. */
function makeHandle(target: Element & HTMLOrSVGElement, label: string, { x, y, size }: Handle) {
  const both = [x, y].filter((param) => param !== undefined);
  let at = { x: 0, y: 0 };
  let last = { x: 0, y: 0 };
  target.tabIndex = 0;
  target.setAttribute("role", "slider");
  target.setAttribute("aria-label", label);
  target.setAttribute("aria-valuemin", "0");
  target.setAttribute("aria-valuemax", "1");
  if (both.length === 2) target.setAttribute("aria-roledescription", "2D slider");
  (target as HTMLElement).style.touchAction = "none";

  const listen = <K extends keyof HTMLElementEventMap>(
    name: K,
    run: (event: HTMLElementEventMap[K]) => void,
  ) => target.addEventListener(name, run as EventListener);
  const move = (param: Param | undefined, value: number) =>
    param?.set(param.steps ? Math.round(value * param.steps) / param.steps : value);

  listen("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    target.focus({ preventScroll: true });
    target.setPointerCapture(event.pointerId);
    at = { x: x?.value ?? 0, y: y?.value ?? 0 };
    last = { x: event.clientX, y: event.clientY };
    both.forEach((param) => param.begin());
  });
  listen("pointermove", (event) => {
    if (!target.hasPointerCapture(event.pointerId)) return;
    const { width, height } = size();
    const speed = event.shiftKey ? 0.1 : 1;
    at.x = limit(at.x + ((event.clientX - last.x) / width) * speed);
    at.y = limit(at.y - ((event.clientY - last.y) / height) * speed);
    last = { x: event.clientX, y: event.clientY };
    move(x, at.x);
    move(y, at.y);
  });
  listen("lostpointercapture", () => both.forEach((param) => param.end()));
  listen("dblclick", () => both.forEach((param) => param.reset()));
  listen("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const nudge = (param: Param | undefined, direction: number) => {
      const step = param?.steps ? 1 / param.steps : event.shiftKey ? 0.001 : 0.01;
      param?.set(limit(param.value + direction * step));
    };
    const actions: Record<string, () => void> = {
      ArrowRight: () => nudge(x ?? y, 1),
      ArrowLeft: () => nudge(x ?? y, -1),
      ArrowUp: () => nudge(y ?? x, 1),
      ArrowDown: () => nudge(y ?? x, -1),
      Delete: () => both.forEach((param) => param.reset()),
      Backspace: () => both.forEach((param) => param.reset()),
    };
    const action = actions[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  });
  return () => {
    target.setAttribute("aria-valuenow", String(both[0]?.value ?? 0));
    target.setAttribute(
      "aria-valuetext",
      both.map((param) => `${param.name} ${param.text}`).join(", "),
    );
  };
}

/** An element that shows several parameters, each named by an attribute. */
abstract class ShapeElement extends HTMLElement {
  protected readonly root = this.attachShadow({ mode: "open" });
  private stops: (() => void)[] = [];

  protected abstract readonly names: readonly string[];

  connectedCallback() {
    this.bind();
  }

  disconnectedCallback() {
    this.stops.forEach((stop) => stop());
    this.stops = [];
  }

  attributeChangedCallback() {
    if (this.isConnected) this.bind();
  }

  private bind() {
    this.disconnectedCallback();
    this.root.replaceChildren();
    const params = this.names.map((name) => window.syrup?.param(this.getAttribute(name) ?? ""));
    if (!params.every((param) => param !== undefined)) return;
    const css = document.createElement("style");
    css.textContent = baseStyle;
    this.root.append(css);
    const update = this.build(params, this.getAttribute("label") ?? "");
    update();
    this.stops = params.map((param) => param.subscribe(update));
  }

  /** Fills the element and returns what brings it up to date. */
  protected abstract build(params: Param[], label: string): () => void;
}

/** Moves two parameters at once: `<syrup-xy-pad x="cutoff" y="resonance">`. */
export class SyrupXyPad extends ShapeElement {
  static observedAttributes = ["x", "y", "label"];
  protected readonly names = ["x", "y"];

  protected build([x, y]: Param[], label: string) {
    const name = label || `${x!.name} and ${y!.name}`;
    const css = document.createElement("style");
    css.textContent = `
      [part="pad"] { position: relative; box-sizing: border-box; width: var(--syrup-pad-width, 160px); height: var(--syrup-pad-height, 120px); border: 1px solid var(--_track); border-radius: 6px; background: var(--_surface); cursor: crosshair; }
      [part="thumb"] { position: absolute; width: 16px; height: 16px; margin: -8px; border-radius: 50%; background: var(--_accent); }
      .across, .up { position: absolute; background: var(--_track); pointer-events: none; }
      .across { inset-inline: 0; height: 1px; }
      .up { inset-block: 0; width: 1px; }
      [part="value"] { color: var(--_text); }`;
    const pad = made("div", "pad");
    const thumb = made("div", "thumb");
    const across = made("div", "line");
    const up = made("div", "line");
    across.className = "across";
    up.className = "up";
    const value = made("span", "value");
    const size = () => pad.getBoundingClientRect();
    const describe = makeHandle(thumb, name, { x, y, size });
    pad.append(across, up, thumb);
    pad.addEventListener("mousedown", (event) => event.preventDefault());
    pad.addEventListener("pointerdown", (event) => {
      if (event.button !== 0 || event.target === thumb) return;
      const box = size();
      x!.begin();
      y!.begin();
      x!.set(limit((event.clientX - box.left) / box.width));
      y!.set(limit((box.bottom - event.clientY) / box.height));
      thumb.dispatchEvent(new PointerEvent("pointerdown", event));
    });
    this.root.append(css, made("span", "label", name), pad, value);
    return () => {
      const [left, top] = [`${x!.value * 100}%`, `${(1 - y!.value) * 100}%`];
      Object.assign(thumb.style, { left, top });
      across.style.top = top;
      up.style.left = left;
      value.textContent = `${x!.text} · ${y!.text}`;
      describe();
    };
  }
}

const SVG = "http://www.w3.org/2000/svg";
const WIDTH = 240;
const HEIGHT = 100;
const EDGE = 7;
/** The widest that attack, decay and release can each be. */
const STAGE = (WIDTH - EDGE * 2) / 4;

/** Edits an envelope: `<syrup-adsr attack="a" decay="d" sustain="s" release="r">`. */
export class SyrupAdsr extends ShapeElement {
  static observedAttributes = ["attack", "decay", "sustain", "release", "label"];
  protected readonly names = ["attack", "decay", "sustain", "release"];

  protected build([attack, decay, sustain, release]: Param[], label: string) {
    const css = document.createElement("style");
    css.textContent = `
      svg { width: var(--syrup-adsr-width, 240px); overflow: visible; border-radius: 6px; background: var(--_surface); }
      polyline { fill: color-mix(in srgb, var(--_accent) 20%, transparent); stroke: var(--_accent); stroke-width: 2; stroke-linejoin: round; }
      circle { fill: var(--_text); cursor: move; }
      circle:focus-visible { outline: none; stroke: var(--_accent); stroke-width: 3; }`;
    const svg = document.createElementNS(SVG, "svg");
    svg.setAttribute("part", "shape");
    svg.setAttribute("viewBox", `0 0 ${WIDTH} ${HEIGHT}`);
    svg.setAttribute("role", "group");
    svg.setAttribute("aria-label", label || "Envelope");
    const line = document.createElementNS(SVG, "polyline");
    svg.append(line);
    const size = () => {
      const scale = svg.getBoundingClientRect().width / WIDTH;
      return { width: STAGE * scale, height: (HEIGHT - EDGE * 2) * scale };
    };
    const handle = (name: string, x: Param, y?: Param) => {
      const dot = document.createElementNS(SVG, "circle");
      dot.setAttribute("part", "handle");
      dot.setAttribute("r", "6");
      svg.append(dot);
      return { dot, describe: makeHandle(dot, name, { x, y, size }) };
    };
    const handles = [
      handle(attack!.name, attack!),
      handle(`${decay!.name} and ${sustain!.name}`, decay!, sustain),
      handle(release!.name, release!),
    ];
    this.root.append(css, svg);
    if (label) svg.before(made("span", "label", label));
    return () => {
      const bottom = HEIGHT - EDGE;
      const level = bottom - sustain!.value * (HEIGHT - EDGE * 2);
      const peak = EDGE + attack!.value * STAGE;
      const settled = peak + decay!.value * STAGE;
      const held = settled + STAGE;
      const points: [number, number][] = [
        [peak, EDGE],
        [settled, level],
        [held + release!.value * STAGE, bottom],
      ];
      const all = [[EDGE, bottom], points[0], points[1], [held, level], points[2]];
      line.setAttribute("points", all.map((point) => point!.join(",")).join(" "));
      handles.forEach(({ dot, describe }, index) => {
        dot.setAttribute("cx", String(points[index]![0]));
        dot.setAttribute("cy", String(points[index]![1]));
        describe();
      });
    };
  }
}

for (const [name, type] of Object.entries({ "syrup-xy-pad": SyrupXyPad, "syrup-adsr": SyrupAdsr })) {
  if (!customElements.get(name)) customElements.define(name, type);
}
