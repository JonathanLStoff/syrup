import {
  baseStyle,
  describeSlider,
  editableValue,
  makeSlider,
  ParamElement,
  valueStyle,
} from "./param-element";
import type { Param } from "./syrup";

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  part: string,
  text = "",
): HTMLElementTagNameMap[K] {
  const made = document.createElement(tag);
  made.setAttribute("part", part);
  made.textContent = text;
  return made;
}

function style(text: string) {
  return Object.assign(document.createElement("style"), { textContent: text });
}

const START = -135;
const SWEEP = 270;

function arc(from: number, to: number) {
  const point = (position: number) => {
    const angle = ((START + SWEEP * position - 90) * Math.PI) / 180;
    return `${24 + 19 * Math.cos(angle)} ${24 + 19 * Math.sin(angle)}`;
  };
  const [low, high] = from < to ? [from, to] : [to, from];
  const isLarge = (high - low) * SWEEP > 180 ? 1 : 0;
  return `M ${point(low)} A 19 19 0 ${isLarge} 1 ${point(high)}`;
}

export class SyrupKnob extends ParamElement {
  private dial?: HTMLElement;
  private fill?: Element | null;
  private pointer?: SVGElement | null;
  private show?: () => void;

  protected build(param: Param, label: string) {
    const dial = element("div", "dial");
    dial.innerHTML = `
      <svg viewBox="0 0 48 48" aria-hidden="true">
        <path class="track" d="${arc(0, 1)}" />
        <path class="fill" />
        <circle cx="24" cy="24" r="13" />
        <line class="pointer" x1="24" y1="14" x2="24" y2="19" />
      </svg>`;
    dial.setAttribute("aria-label", label);
    makeSlider(dial, param, (event) => (event.clientX - event.clientY) / 200);
    const { field, show } = editableValue(param, label);
    this.dial = dial;
    this.fill = dial.querySelector(".fill");
    this.pointer = dial.querySelector<SVGElement>(".pointer");
    this.show = show;
    this.root.append(
      style(`${baseStyle}${valueStyle}
        [part="dial"] { width: var(--syrup-knob-size, 52px); aspect-ratio: 1; border-radius: 50%; cursor: ns-resize; }
        svg { display: block; width: 100%; }
        path { fill: none; stroke: var(--_track); stroke-width: 4; stroke-linecap: round; }
        .fill { stroke: var(--_accent); }
        circle { fill: var(--_surface); }
        line { stroke: var(--_text); stroke-width: 2.5; stroke-linecap: round; }`),
      element("span", "label", label),
      dial,
      field,
    );
  }

  protected update(param: Param) {
    if (!this.dial) return;
    const isTwoSided = param.min < 0 && param.max > 0;
    this.fill?.setAttribute("d", arc(isTwoSided ? param.defaultValue : 0, param.value));
    this.pointer?.setAttribute("transform", `rotate(${START + SWEEP * param.value} 24 24)`);
    describeSlider(this.dial, param);
    this.show?.();
  }
}

export class SyrupSlider extends ParamElement {
  static observedAttributes = [...ParamElement.observedAttributes, "vertical"];

  private track?: HTMLElement;
  private show?: () => void;

  protected build(param: Param, label: string) {
    const isVertical = this.hasAttribute("vertical");
    const track = element("div", "track");
    track.append(element("div", "fill"), element("div", "thumb"));
    track.setAttribute("aria-label", label);
    track.setAttribute("aria-orientation", isVertical ? "vertical" : "horizontal");
    makeSlider(track, param, (event) => {
      const box = track.getBoundingClientRect();
      return isVertical ? -event.clientY / box.height : event.clientX / box.width;
    });
    const { field, show } = editableValue(param, label);
    this.track = track;
    this.show = show;
    const [length, across, from] = isVertical
      ? ["height", "width", "bottom"]
      : ["width", "height", "left"];
    this.root.append(
      style(`${baseStyle}${valueStyle}
        [part="track"] { position: relative; ${length}: var(--syrup-slider-length, 140px); ${across}: 18px; cursor: pointer; }
        [part="track"]::before, [part="fill"] {
          content: ""; position: absolute; border-radius: 2px; ${across}: 4px; ${from}: 0;
          ${isVertical ? "left" : "top"}: 7px;
        }
        [part="track"]::before { ${length}: 100%; background: var(--_track); }
        [part="fill"] { ${length}: calc(var(--_value) * 100%); background: var(--_accent); }
        [part="thumb"] {
          position: absolute; width: 14px; height: 14px; border-radius: 50%; background: var(--_text);
          ${isVertical ? "left" : "top"}: 2px; ${from}: calc(var(--_value) * (100% - 14px));
        }`),
      element("span", "label", label),
      track,
      field,
    );
  }

  protected update(param: Param) {
    if (!this.track) return;
    this.track.style.setProperty("--_value", String(param.value));
    describeSlider(this.track, param);
    this.show?.();
  }
}

export class SyrupToggle extends ParamElement {
  private button?: HTMLButtonElement;

  protected build(param: Param, label: string) {
    const button = element("button", "button");
    button.type = "button";
    button.setAttribute("role", "switch");
    button.setAttribute("aria-label", label);
    button.append(element("span", "thumb"));
    button.addEventListener("click", () => param.set(param.value >= 0.5 ? 0 : 1));
    this.button = button;
    this.root.append(
      style(`${baseStyle}
        button { width: 36px; height: 20px; padding: 2px; border: 0; border-radius: 10px; background: var(--_track); cursor: pointer; }
        [part="thumb"] { display: block; width: 16px; height: 16px; border-radius: 50%; background: var(--_text); }
        @media (pointer: coarse) {
          button { width: 50px; height: 30px; border-radius: 15px; }
          [part="thumb"] { width: 26px; height: 26px; }
        }
        button[aria-checked="true"] { background: var(--_accent); }
        button[aria-checked="true"] [part="thumb"] { margin-left: auto; }`),
      element("span", "label", label),
      button,
    );
  }

  protected update(param: Param) {
    this.button?.setAttribute("aria-checked", String(param.value >= 0.5));
  }
}

export class SyrupSelect extends ParamElement {
  private select?: HTMLSelectElement;

  protected build(param: Param, label: string) {
    const select = element("select", "select");
    select.setAttribute("aria-label", label);
    param.choices.forEach((choice, index) => select.add(new Option(choice, String(index))));
    select.addEventListener("change", () =>
      param.set(param.steps ? select.selectedIndex / param.steps : 0),
    );
    this.select = select;
    this.root.append(
      style(`${baseStyle}
        select { padding: 4px 6px; border: 1px solid var(--_track); border-radius: 4px; background: var(--_surface); color: inherit; font: inherit; }
        @media (pointer: coarse) {
          select { box-sizing: border-box; width: 100%; min-height: 40px; padding: 4px 10px; border-radius: 8px; font-size: 14px; }
        }`),
      element("span", "label", label),
      select,
    );
  }

  protected update(param: Param) {
    if (this.select) this.select.selectedIndex = Math.round(param.value * param.steps);
  }
}

for (const [name, type] of Object.entries({
  "syrup-knob": SyrupKnob,
  "syrup-slider": SyrupSlider,
  "syrup-toggle": SyrupToggle,
  "syrup-select": SyrupSelect,
})) {
  if (!customElements.get(name)) customElements.define(name, type);
}
