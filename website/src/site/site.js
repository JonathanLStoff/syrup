import { createDevice, CURVES, KNOBS } from "./device.js";

const base = import.meta.env.BASE_URL.replace(/\/?$/, "/");
const bytes = await (await fetch(`${base}sound.wasm`)).arrayBuffer();
const $ = (selector) => document.querySelector(selector);
const all = (selector) => [...document.querySelectorAll(selector)];
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
const state = { curve: 0, drive: 16, bias: 0, tone: 3, mix: 100, playing: false };
const NAMES = ["Tape", "Triode", "Pentode"];
const UNITS = { drive: " dB", bias: "%", tone: " dB", mix: "%" };
const PRESETS = {
  "Warm Mix": [0, 5, 0, 1, 100], "Hot Tape": [0, 16, 0, 3, 100], "Tube Vocal": [1, 10, 20, 0, 100],
  "Pushed Bass": [2, 14, 15, -3, 70], "Broken Amp": [2, 32, 60, -6, 100],
};
$(".presets").innerHTML = Object.keys(PRESETS).map((name) => `<button type="button">${name}</button>`).join("");
$(".sliders").innerHTML = Object.entries(KNOBS).map(([id, { min, max, label }]) =>
  `<label>${label}<input type="range" id="${id}" min="${min}" max="${max}" step="0.1"><output for="${id}"></output></label>`).join("");

$(".keys").innerHTML = [..."AWSEDFTGYHUJK"].map((key, i) =>
  `<button type="button" data-note="${48 + i}" class="${[1, 3, 6, 8, 10].includes(i) ? "black" : ""}" aria-label="Note ${["C", "C sharp", "D", "D sharp", "E", "F", "F sharp", "G", "G sharp", "A", "A sharp", "B", "High C"][i]}"><span>${key}</span></button>`).join("");
for (const code of all(".start li code")) {
  const copy = Object.assign(document.createElement("button"), { type: "button", textContent: "Copy" });
  copy.setAttribute("aria-label", `Copy ${code.textContent}`);
  copy.onclick = async () => {
    try { await navigator.clipboard.writeText(code.textContent); copy.textContent = "Copied"; }
    catch { getSelection().selectAllChildren(code); copy.textContent = "Selected"; }
    setTimeout(() => { copy.textContent = "Copy"; }, 1500);
  };
  code.after(copy);
}
$(".big").innerHTML = [..."Syrup"].map((letter) => `<span aria-hidden="true">${letter}</span>`).join("");

const settings = () => [state.curve, state.drive, state.bias, state.tone, state.mix];
const quiet = (await WebAssembly.instantiate(bytes)).instance.exports;
const heard = new Float32Array(1024);
quiet.start(48000);

/** Fills the scope from the same Rust code when nothing is playing. */
function preview() {
  quiet.start(48000);
  quiet.set(...settings());
  quiet.note(57, 0.9);
  for (let block = 0; block < 60; block++) {
    const at = quiet.process();
    if (block >= 52) heard.set(new Float32Array(quiet.memory.buffer, at, 128), (block - 52) * 128);
  }
  device?.show(heard);
}

let device = null;
try {
  device = createDevice($("#device"), state, {
    still,
    onTurn: (id, value) => change({ [id]: value }),
    layout: ({ width, height }, open) => width > 800
      ? { x: 0.695, y: 0.53, span: 6.4 + open * 0.5, height: Math.min(height * 0.86, width * 0.485), turn: 0.55 }
      : { x: 0.5, y: 0.53, span: 6.4, height: Math.min(height * 0.9, width * 0.74), turn: 0.55 },
  });
} catch (error) {
  console.error("The 3D plugin needs WebGL.", error);
}

function chart() {
  const svg = $("#curve"), { clientWidth: width, clientHeight: height } = svg;
  if (!width) return;
  const gain = 10 ** (state.drive / 20), offset = (state.bias / 100) * 0.6, curve = CURVES[state.curve];
  const y = (value) => height / 2 - (value / 1.75) * height * 0.44;
  let path = "";
  for (let i = 0; i <= 160; i++) {
    const x = i / 80 - 1;
    path += `${i ? "L" : "M"}${((i / 160) * width).toFixed(1)} ${y(curve(x * gain + offset) - curve(offset)).toFixed(1)}`;
  }
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svg.innerHTML = `<path d="M0 ${height / 2}H${width}M${width / 2} 0V${height}" stroke="#2b111055"/><path d="${path}" fill="none" stroke="#c8102e" stroke-width="6" stroke-linejoin="round"/>`;
}

function code() {
  const number = (id) => `<mark>${state[id].toFixed(1)}</mark>`;
  $("#code").innerHTML = `#[derive(<b>Params</b>)]
pub struct <b>Controls</b> {
    #[param(id = "curve", default = Curve::<mark>${NAMES[state.curve]}</mark>)]
    curve: Param&lt;Curve&gt;,

    #[param(id = "drive", range = 0.0..=36.0,
            default = ${number("drive")}, unit = "dB")]
    drive: Param&lt;f64&gt;,

    #[param(id = "bias", range = -100.0..=100.0,
            default = ${number("bias")}, unit = "%")]
    bias: Param&lt;f64&gt;,

    #[param(id = "tone", range = -12.0..=12.0,
            default = ${number("tone")}, unit = "dB")]
    tone: Param&lt;f64&gt;,

    #[param(id = "mix", range = 0.0..=100.0,
            default = ${number("mix")}, unit = "%")]
    mix: Param&lt;f64&gt;,
}

syrup::<b>export_plugin!</b>(TapeSaturator);`;
}

let sound = null;
function change(values) {
  Object.assign(state, values);
  for (const id of Object.keys(KNOBS)) {
    const input = $(`#${id}`);
    input.value = state[id];
    input.nextElementSibling.value = state[id].toFixed(id === "drive" || id === "tone" ? 1 : 0) + UNITS[id];
    input.setAttribute("aria-valuetext", input.nextElementSibling.value);
  }
  const now = settings().join();
  for (const button of all(".presets button")) button.setAttribute("aria-pressed", PRESETS[button.textContent].join() === now);
  document.documentElement.style.setProperty("--wide", `${100 + state.drive * 0.9}%`);
  code();
  chart();
  sound?.port.postMessage({ set: settings() });
  if (!state.playing) preview();
}

async function openSound() {
  const context = new AudioContext();
  await context.audioWorklet.addModule(`${base}worklet.js`);
  const node = new AudioWorkletNode(context, "syrup-demo", { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { bytes } });
  node.port.onmessage = ({ data }) => { if (!state.playing && performance.now() > heardUntil) return;
    heard.set(data.heard);
    device?.show(heard);
  };
  const level = new GainNode(context, { gain: 0.8 });
  node.connect(level).connect(context.destination);
  sound = node;
  node.port.postMessage({ set: settings() });
}

/** Turns every knob to a preset, the way a hand would. */
let turning = 0;
function turnTo(preset) {
  cancelAnimationFrame(turning);
  const ids = ["drive", "bias", "tone", "mix"], from = ids.map((id) => state[id]), begun = performance.now();
  const step = (now) => {
    const t = still ? 1 : Math.min(1, Math.max(0, now - begun) / 450), eased = 1 - (1 - t) ** 3;
    change({ curve: preset[0], ...Object.fromEntries(ids.map((id, i) => [id, from[i] + (preset[i + 1] - from[i]) * eased])) });
    if (t < 1) turning = requestAnimationFrame(step);
  };
  step(performance.now());
}

/** Plays one key by hand. This stops the tune. */
const held = new Set();
async function press(note, down) {
  if (down === held.has(note)) return;
  if (down) held.add(note); else held.delete(note);
  $(`[data-note="${note}"]`).classList.toggle("down", down);
  if (!sound && !down) return;
  try {
    if (!sound) await openSound();
    await sound.context.resume();
  } catch (error) { console.error(error); return; }
  if (down && state.playing) show(false);
  if (down && !held.has(note)) return;
  heardUntil = Infinity;
  if (!held.size) heardUntil = performance.now() + 900;
  sound.port.postMessage({ note: [note, down ? 0.85 : 0] });
}
let heardUntil = 0;
const keyOf = (event) => { const key = document.elementFromPoint(event.clientX, event.clientY)?.closest?.("[data-note]"); return key ? Number(key.dataset.note) : null; };
let sliding = null;
$(".keys").addEventListener("pointerdown", (event) => { const note = keyOf(event); if (note === null) return; sliding = note; press(note, true); });
addEventListener("pointermove", (event) => {
  if (sliding === null) return;
  const note = keyOf(event);
  if (note === null || note === sliding) return;
  press(sliding, false); sliding = note; press(note, true);
});
for (const name of ["pointerup", "pointercancel", "blur"]) addEventListener(name, () => { if (sliding !== null) press(sliding, false); sliding = null; });
const noteFor = (event) => { const at = "awsedftgyhujk".indexOf(event.key.toLowerCase()); return event.key.length === 1 && at >= 0 && !event.ctrlKey && !event.metaKey && !event.altKey ? 48 + at : null; };
addEventListener("keydown", (event) => { const note = noteFor(event); if (note !== null && !event.repeat) press(note, true); });
addEventListener("keyup", (event) => { const note = noteFor(event); if (note !== null) press(note, false); });
addEventListener("blur", () => { for (const note of [...held]) press(note, false); });
$(".keys").addEventListener("keydown", (event) => { if ((event.key === "Enter" || event.key === " ") && !event.repeat) press(Number(event.target.dataset.note), true); });
$(".keys").addEventListener("keyup", (event) => { if (event.key === "Enter" || event.key === " ") press(Number(event.target.dataset.note), false); });

function show(playing) {
  state.playing = playing;
  for (const button of all(".play")) {
    button.textContent = playing ? "Stop the sound" : "Play the plugin";
    button.setAttribute("aria-pressed", playing);
  }
}

async function toggle() {
  try {
    if (!sound) await openSound();
    await sound.context.resume();
  } catch (error) {
    console.error(error);
    for (const button of all(".play")) button.textContent = "This browser can’t play the demo";
    return;
  }
  show(!state.playing);
  sound.port.postMessage({ play: state.playing });
  if (!state.playing) preview();
}

for (const button of all(".play")) button.addEventListener("click", toggle);
$(".sliders").addEventListener("input", ({ target }) => change({ [target.id]: Number(target.value) }));
$(".presets").addEventListener("click", ({ target }) => {
  const preset = PRESETS[target.textContent];
  if (preset) turnTo(preset);
});

// The words stay where they are and fade from one to the next while the plugin moves.
const says = all(".say");
const clamp = (value) => Math.max(0, Math.min(1, value));
function place() {
  const step = Math.max(0, Math.min(says.length - 1, scrollY / innerHeight));
  says.forEach((say, i) => {
    const away = step - i, seen = clamp((0.48 - Math.abs(away)) / 0.16);
    say.classList.toggle("now", seen > 0);
    say.style.opacity = seen;
    say.style.translate = still ? "" : `0 ${(-Math.sign(away) * (1 - seen) * 28).toFixed(1)}px`;
  });
  const whole = Math.floor(step), eased = whole + clamp((step - whole - 0.25) / 0.5);
  device?.set(clamp((step - 0.2) / 0.6), 4 - Math.max(0, eased - 1));
}
// The edge between two sections is a line on a scope: still, then rippling with the sound or the scroll.
const edges = still ? [] : all("section:not(.tour), footer").map((section) => {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", "edge");
  svg.setAttribute("viewBox", "0 0 1000 44");
  svg.setAttribute("preserveAspectRatio", "none");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = `<path fill="${getComputedStyle(section).backgroundColor}"/>`;
  section.prepend(svg);
  const edge = { path: svg.firstChild, seen: false, flat: false };
  new IntersectionObserver((entries) => { const entry = entries.at(-1); edge.seen = entry.isIntersecting; }).observe(svg);
  return edge;
});
let [scrolled, push, rippling] = [scrollY, 0, 0];
function ripple(now) {
  rippling = 0;
  push = Math.max(push * 0.93, Math.min(1, Math.abs(scrollY - scrolled) / 90));
  scrolled = scrollY;
  const loud = state.playing || now < heardUntil;
  for (const edge of edges) {
    if (!edge.seen) continue;
    let path = "M0 44";
    for (let i = 0; i <= 100; i++) {
      const window_ = Math.sin((i / 100) * Math.PI);
      const sound_ = loud ? heard[(i * 6) % 1024] * 1.5 : 0;
      const swell = push * 0.55 * Math.sin(i * 0.19 - now * 0.009);
      path += `L${i * 10} ${(24 - 20 * window_ * Math.max(-1, Math.min(1, sound_ + swell))).toFixed(1)}`;
    }
    edge.path.setAttribute("d", `${path}L1000 44Z`);
  }
  if (loud || push > 0.004) wakeEdges();
}
function wakeEdges() { if (!rippling && edges.length) rippling = requestAnimationFrame(ripple); }
addEventListener("scroll", wakeEdges, { passive: true });
setInterval(() => { if (state.playing || performance.now() < heardUntil) wakeEdges(); }, 250);

// The plugin in Get started gains a part for each command that has scrolled into view.
const steps = all("#stack .step"), lines = all(".start li");
if (!still) for (const step of steps) step.classList.add("away");
function build() {
  if (still) return;
  lines.forEach((line, i) => steps[i].classList.toggle("away", line.getBoundingClientRect().top > innerHeight * 0.78));
}
if (!still) for (const row of all("tbody tr")) {
  row.classList.add("out");
  new IntersectionObserver((entries, watch) => { const entry = entries.at(-1); if (entry.isIntersecting) { row.classList.remove("out"); watch.disconnect(); } }, { rootMargin: "0px 0px -18% 0px" }).observe(row);
}

// The big name widens under the pointer.
const letters = all(".big span");
$("footer").addEventListener("pointermove", ({ clientX }) => {
  for (const letter of letters) {
    const box = letter.getBoundingClientRect(), near = Math.max(0, 1 - Math.abs(clientX - box.left - box.width / 2) / (innerWidth * 0.22));
    letter.style.fontStretch = `${100 + near * 50}%`;
    letter.style.fontWeight = 600 + near * 300;
  }
});
$("footer").addEventListener("pointerleave", () => { for (const letter of letters) letter.style.fontStretch = letter.style.fontWeight = ""; });

addEventListener("scroll", () => { place(); build(); }, { passive: true });
new ResizeObserver(() => { chart(); place(); }).observe(document.body);
change({});
place();
build();
wakeEdges();
push = 1;
