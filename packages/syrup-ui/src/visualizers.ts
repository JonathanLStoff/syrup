import { baseStyle } from "./param-element";

/** A canvas that draws the live numbers named by its `source` attribute. */
abstract class Visualizer extends HTMLElement {
  static observedAttributes = ["source"];

  private readonly canvas = document.createElement("canvas");
  private stop?: () => void;

  constructor() {
    super();
    const style = document.createElement("style");
    style.textContent = `${baseStyle}
      :host { display: block; width: 200px; height: 80px; border-radius: 4px; overflow: hidden; background: var(--_surface); }
      canvas { display: block; width: 100%; height: 100%; }`;
    this.attachShadow({ mode: "open" }).append(style, this.canvas);
  }

  connectedCallback() {
    if (!this.hasAttribute("role")) this.setAttribute("role", "img");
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
    this.stop = window.syrup?.telemetry(this.getAttribute("source") ?? "", (values) =>
      this.paint(values),
    );
  }

  private paint(values: Float32Array) {
    const scale = window.devicePixelRatio;
    const { clientWidth: width, clientHeight: height } = this.canvas;
    const [pixelsWide, pixelsHigh] = [Math.round(width * scale), Math.round(height * scale)];
    if (this.canvas.width !== pixelsWide || this.canvas.height !== pixelsHigh) {
      this.canvas.width = pixelsWide;
      this.canvas.height = pixelsHigh;
    }
    const context = this.canvas.getContext("2d");
    if (!context || !width || !height) return;
    context.setTransform(scale, 0, 0, scale, 0, 0);
    context.clearRect(0, 0, width, height);
    this.draw(context, values, width, height);
  }

  protected color(name: string) {
    return getComputedStyle(this.canvas).getPropertyValue(`--_${name}`);
  }

  protected number(name: string, fallback: number) {
    const value = Number.parseFloat(this.getAttribute(name) ?? "");
    return Number.isFinite(value) ? value : fallback;
  }

  protected abstract draw(
    context: CanvasRenderingContext2D,
    values: Float32Array,
    width: number,
    height: number,
  ): void;
}

function clamp(value: number) {
  return Math.min(1, Math.max(0, value));
}

const FALL_PER_SECOND = 24;
const HOLD_SECONDS = 1.5;

/**
 * Shows one level in decibels for each channel, from `min` (-60) to `max` (6).
 * With `reduction`, it fills from the top, for gain reduction from 0 down to `min`.
 */
export class SyrupMeter extends Visualizer {
  private levels: { shown: number; peak: number; peakTime: number }[] = [];
  private last = 0;

  protected draw(
    context: CanvasRenderingContext2D,
    values: Float32Array,
    width: number,
    height: number,
  ) {
    const min = this.number("min", -60);
    const isReduction = this.hasAttribute("reduction");
    const max = this.number("max", isReduction ? 0 : 6);
    const isWide = width > height;
    const [length, across] = isWide ? [width, height] : [height, width];
    const now = performance.now() / 1000;
    const fall = Math.min(1, now - this.last) * FALL_PER_SECOND;
    this.last = now;
    const place = (level: number) => clamp((level - min) / (max - min)) * length;
    const bar = (from: number, to: number, channel: number, color: string) => {
      const gap = 2;
      const size = (across - gap * (values.length - 1)) / values.length;
      const start = channel * (size + gap);
      context.fillStyle = color;
      if (isWide) context.fillRect(from, start, to - from, size);
      else context.fillRect(start, length - to, size, to - from);
    };
    const accent = this.color("accent");
    const text = this.color("text");
    values.forEach((level, channel) => {
      const state = (this.levels[channel] ??= { shown: min, peak: min, peakTime: 0 });
      if (isReduction) {
        state.shown = Math.min(level, state.shown + fall, max);
        bar(place(state.shown), length, channel, accent);
        return;
      }
      state.shown = Math.max(level, state.shown - fall);
      if (level >= state.peak || now - state.peakTime > HOLD_SECONDS) {
        state.peak = level >= state.peak ? level : state.shown;
        state.peakTime = now;
      }
      bar(0, place(Math.min(state.shown, 0)), channel, accent);
      if (state.shown > 0) bar(place(0), place(state.shown), channel, "#ef4444");
      const peak = place(state.peak);
      if (peak > 0) bar(peak - 1.5, peak, channel, state.peak > 0 ? "#ef4444" : text);
    });
    if (values.length) {
      const loudest = isReduction ? Math.min(...values) : Math.max(...values);
      this.setAttribute("aria-label", `${Math.round(loudest)} dB`);
    }
  }
}

/** Draws samples from -1 to 1, starting where the signal rises through zero so it stands still. */
export class SyrupScope extends Visualizer {
  protected draw(
    context: CanvasRenderingContext2D,
    values: Float32Array,
    width: number,
    height: number,
  ) {
    const length = Math.floor(values.length / 2);
    let start = 0;
    for (let index = 1; index < length; index++) {
      if (values[index - 1]! < 0 && values[index]! >= 0) {
        start = index;
        break;
      }
    }
    context.strokeStyle = this.color("track");
    context.beginPath();
    context.moveTo(0, height / 2);
    context.lineTo(width, height / 2);
    context.stroke();
    context.strokeStyle = this.color("accent");
    context.lineWidth = 1.5;
    context.beginPath();
    for (let column = 0; column <= width; column++) {
      const from = start + Math.floor((column * length) / (width + 1));
      const to = Math.max(from + 1, start + Math.floor(((column + 1) * length) / (width + 1)));
      let [low, high] = [Infinity, -Infinity];
      for (let index = from; index < to; index++) {
        low = Math.min(low, values[index]!);
        high = Math.max(high, values[index]!);
      }
      context.lineTo(column, (0.5 - 0.48 * high) * height);
      if (low !== high) context.lineTo(column, (0.5 - 0.48 * low) * height);
    }
    context.stroke();
  }
}

/** Draws levels in decibels, spread evenly from left to right, from `min` (-90) to `max` (6). */
export class SyrupSpectrum extends Visualizer {
  private shown = new Float32Array();

  protected draw(
    context: CanvasRenderingContext2D,
    values: Float32Array,
    width: number,
    height: number,
  ) {
    if (this.shown.length !== values.length) this.shown = new Float32Array(values);
    const min = this.number("min", -90);
    const max = this.number("max", 6);
    context.beginPath();
    context.moveTo(0, height);
    values.forEach((level, index) => {
      const old = this.shown[index]!;
      const shown = level > old ? level : old + (level - old) * 0.15;
      this.shown[index] = shown;
      const x = (index / (values.length - 1)) * width;
      context.lineTo(x, height * (1 - clamp((shown - min) / (max - min))));
    });
    context.lineTo(width, height);
    context.fillStyle = context.strokeStyle = this.color("accent");
    context.globalAlpha = 0.25;
    context.fill();
    context.globalAlpha = 1;
    context.stroke();
  }
}

for (const [name, type] of Object.entries({
  "syrup-meter": SyrupMeter,
  "syrup-scope": SyrupScope,
  "syrup-spectrum": SyrupSpectrum,
})) {
  if (!customElements.get(name)) customElements.define(name, type);
}
