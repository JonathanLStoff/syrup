import type { Param } from "./syrup";

export const baseStyle = `
  :host {
    --_accent: var(--syrup-accent, #f59e0b);
    --_track: var(--syrup-track, #3f3f46);
    --_surface: var(--syrup-surface, #27272a);
    --_text: var(--syrup-text, #f4f4f5);
    --_muted: var(--syrup-muted, #a1a1aa);
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    font: 12px/1.3 system-ui, sans-serif;
    text-align: center;
    color: var(--_text);
    user-select: none;
    -webkit-user-select: none;
  }
  :host([hidden]) { display: none; }
  :focus { outline: none; }
  :focus-visible { outline: 2px solid var(--_accent); outline-offset: 2px; }
  [part="label"] { color: var(--_muted); }
`;

/** An element that shows and edits the parameter named by its `param` attribute. */
export abstract class ParamElement extends HTMLElement {
  static observedAttributes = ["param", "label"];

  protected readonly root = this.attachShadow({ mode: "open" });
  protected param?: Param;
  private stop?: () => void;

  constructor() {
    super();
    this.addEventListener("contextmenu", (event) => {
      if (!this.param || !window.syrup) return;
      event.preventDefault();
      window.syrup.menu(this.param.id, event.clientX, event.clientY);
    });
  }

  connectedCallback() {
    this.bind();
  }

  disconnectedCallback() {
    this.stop?.();
    this.stop = undefined;
  }

  attributeChangedCallback() {
    if (this.isConnected) this.bind();
  }

  private bind() {
    this.stop?.();
    this.param = window.syrup?.param(this.getAttribute("param") ?? "");
    this.root.replaceChildren();
    if (!this.param) return;
    this.build(this.param, this.getAttribute("label") ?? this.param.name);
    this.update(this.param);
    this.stop = this.param.subscribe((param) => this.update(param));
  }

  protected abstract build(param: Param, label: string): void;
  protected abstract update(param: Param): void;
}

/** Moves a parameter by a fraction of its range, or by whole steps when it has them. */
export function nudge(param: Param, direction: number, isFine: boolean, isLarge: boolean) {
  const step = param.steps ? 1 / param.steps : isFine ? 0.001 : 0.01;
  param.set(param.value + direction * step * (isLarge ? (param.steps ? 1 : 10) : 1));
}

/** Makes `target` a slider for the mouse, touch, wheel and keyboard. */
export function makeSlider(
  target: HTMLElement,
  param: Param,
  travel: (event: PointerEvent) => number,
) {
  let position = 0;
  let last = 0;

  target.tabIndex = 0;
  target.setAttribute("role", "slider");
  target.setAttribute("aria-valuemin", "0");
  target.setAttribute("aria-valuemax", "1");
  target.style.touchAction = "none";

  target.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    target.focus({ preventScroll: true });
    target.setPointerCapture(event.pointerId);
    position = param.value;
    last = travel(event);
    param.begin();
  });
  target.addEventListener("pointermove", (event) => {
    if (!target.hasPointerCapture(event.pointerId)) return;
    const now = travel(event);
    position = Math.min(1, Math.max(0, position + (now - last) * (event.shiftKey ? 0.1 : 1)));
    last = now;
    param.set(param.steps ? Math.round(position * param.steps) / param.steps : position);
  });
  target.addEventListener("lostpointercapture", () => param.end());
  target.addEventListener("dblclick", () => param.reset());
  target.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      const amount = event.deltaY || event.deltaX;
      if (amount) nudge(param, -Math.sign(amount), event.shiftKey, false);
    },
    { passive: false },
  );
  target.addEventListener("keydown", (event) => {
    const actions: Record<string, () => void> = {
      ArrowUp: () => nudge(param, 1, event.shiftKey, false),
      ArrowRight: () => nudge(param, 1, event.shiftKey, false),
      ArrowDown: () => nudge(param, -1, event.shiftKey, false),
      ArrowLeft: () => nudge(param, -1, event.shiftKey, false),
      PageUp: () => nudge(param, 1, false, true),
      PageDown: () => nudge(param, -1, false, true),
      Home: () => param.set(0),
      End: () => param.set(1),
      Delete: () => param.reset(),
      Backspace: () => param.reset(),
    };
    const action = actions[event.key];
    if (!action || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    action();
  });
}

export function describeSlider(target: HTMLElement, param: Param) {
  target.setAttribute("aria-valuenow", String(param.value));
  target.setAttribute("aria-valuetext", param.text);
}

/** A value that turns into a text field when clicked. */
export function editableValue(param: Param, label: string) {
  const field = document.createElement("input");
  field.setAttribute("part", "value");
  field.setAttribute("aria-label", `${label} value`);
  field.spellcheck = false;
  const show = () => {
    if (field !== (field.getRootNode() as ShadowRoot).activeElement) field.value = param.text;
  };
  field.addEventListener("focus", () => field.select());
  field.addEventListener("blur", show);
  field.addEventListener("keydown", (event) => {
    if (event.key === "Enter") param.setText(field.value);
    if (event.key === "Enter" || event.key === "Escape") field.blur();
  });
  return { field, show };
}

export const valueStyle = `
  [part="value"] {
    width: 11ch;
    padding: 1px 2px;
    border: 0;
    border-radius: 3px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: center;
    text-overflow: ellipsis;
  }
  [part="value"]:hover, [part="value"]:focus { background: var(--_surface); }
`;
