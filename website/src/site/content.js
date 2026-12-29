const isPublic = !import.meta.env.PUBLIC_SOURCE_PENDING;

const PARTS = [
  ["The window", "syrup-gui-extra", "What people see and touch. Draw it with HTML, React or any web tool. Knobs, meters and scopes come ready-made."],
  ["The controls", "syrup-macros", "Declare a control once in Rust. The window turns it, presets remember it and your music software can automate it."],
  ["The sound", "syrup-dsp", "The red line is the real curve that shapes what you hear. Filters, delays, dynamics and oscillators are here too."],
  ["The safety", "syrup-rt", "Messages wait in a ring for the audio to collect them. A slow window never makes the sound drop out."],
  ["Rust in, plugin out", "syrup-audio-plugin-client", "You write Rust. Syrup turns it into an audio plugin that opens in your music software, as CLAP or VST3."],
];
const points = (count, y) => Array.from({ length: count + 1 }, (_, i) => [i / count, y(i / count)]);
const wave = (x, turns = 3) => Math.sin(x * turns * Math.PI * 2);
const [WHITE, RED, GOLD, DARK] = [["#ffffff", "#d9d2d0", "#2b1110", "#c8102e"], ["#c8102e", "#8f0a20", "#2b1110", "#ffffff"], ["#f7a81b", "#c97f00", "#2b1110", "#2b1110"], ["#2b1110", "#160706", "#d47a06", "#f7a81b"]];
const EXAMPLES = [
  ["Tape saturator", "tape-saturator", "Rounds off the peaks for warmth. The one you just played.", RED, points(90, (x) => 0.5 - 0.34 * Math.tanh(3 * wave(x)))],
  ["Compressor", "compressor", "Turns loud parts down so quiet parts stand out.", WHITE, points(140, (x) => 0.5 - wave(x, 9) * (x < 0.35 ? 0.14 : 0.14 + 0.3 * Math.exp(-(x - 0.35) * 11)))],
  ["Limiter and gate", "limiter-gate", "Stops peaks at a ceiling and silences the gaps.", GOLD, points(140, (x) => 0.5 - (x > 0.4 && x < 0.62 ? 0 : Math.max(-0.26, Math.min(0.26, 0.42 * wave(x, 9)))))],
  ["Phaser", "phaser", "Sweeps notches through the sound.", DARK, points(120, (x) => 0.32 + 0.42 * [0.2, 0.5, 0.8].reduce((sum, at) => sum + Math.exp(-(((x - at) / 0.045) ** 2)), 0))],
  ["Spectrum and loudness meter", "spectrum-loudness-meter", "Shows what’s in a sound and how loud it is.", WHITE, points(90, (x) => 0.78 - 0.5 * Math.exp(-(((x - 0.22) / 0.13) ** 2)) - 0.26 * Math.exp(-(((x - 0.58) / 0.07) ** 2)) - 0.14 * Math.exp(-(((x - 0.82) / 0.05) ** 2)))],
  ["Waveshaper and crusher", "waveshaper-crusher", "Breaks a smooth wave into steps.", RED, points(160, (x) => 0.5 - 0.34 * Math.round(wave(Math.floor(x * 24) / 24, 2) * 3) / 3)],
];
const STATUS = [
  ["CLAP, VST3 and LV2", "Works", "Windows, Linux and macOS. The macOS version passes the usual validators, but hasn’t been tried in a DAW yet."],
  ["AAX", "Halfway", "Passes Avid’s validator on Windows. Not tried in Pro Tools yet."],
  ["Web windows", "Works", "Parameters, automation, meters, scopes and spectra."],
  ["Audio files", "Works", "Reads WAV, AIFF, FLAC, MP3, AAC, Ogg Vorbis, Opus, ALAC and CAF. Writes WAV, AIFF, FLAC, Vorbis and Opus, and AAC and CAF on Apple devices."],
  ["AU", "Works", "macOS. Passes Apple’s validator, but hasn’t been tried in a DAW yet."],
  ["AUv3 for iPhone and iPad", "Halfway", "Works in the iPhone simulator. Not tried on real devices or in a DAW yet."],
  ["Android", "Planned", "Not available yet."],
];

/** A slab seen from the same corner as the 3D plugin. */
function slab(x, y, wide, tall, top, side) {
  const [a, b] = [wide, wide * 0.5];
  return `<path d="M${x - a} ${y}V${y + tall}L${x} ${y + b + tall}L${x + a} ${y + tall}V${y}Z" fill="${side}" stroke="${side}" stroke-width="10" stroke-linejoin="round"/><path d="M${x - a} ${y}L${x} ${y - b}L${x + a} ${y}L${x} ${y + b}Z" fill="${top}" stroke="${top}" stroke-width="10" stroke-linejoin="round"/>`;
}
const knobAt = (x, y, r, top, side) => `<path d="M${x - r} ${y}v-${r * 0.5}h${r * 2}v${r * 0.5}a${r} ${r * 0.52} 0 0 1-${r * 2} 0" fill="${side}"/><ellipse cx="${x}" cy="${y - r * 0.5}" rx="${r}" ry="${r * 0.52}" fill="${top}"/><path d="M${x} ${y - r * 0.5}l-${r * 0.6}-${r * 0.24}" stroke="#fff" stroke-width="${r * 0.18}" stroke-linecap="round"/>`;
const screenAt = (x, y) => `<path d="M${x - 62} ${y}l62-31 52 26-62 31Z" fill="#2b1110" stroke="#2b1110" stroke-width="6" stroke-linejoin="round"/>`;

/** One example plugin: a slab whose lid shows what the effect does to a signal. */
function drawing([lid, side, base, line], trace) {
  const at = ([x, y]) => { const [s, t] = [0.09 + x * 0.82, 0.05 + y * 0.9]; return `${(20 + 180 * (s + t)).toFixed(1)} ${(105 - 90 * s + 90 * t).toFixed(1)}`; };
  const path = trace.map((point, i) => `${i ? "L" : "M"}${at(point)}`).join("");
  return `<svg viewBox="0 0 400 262" aria-hidden="true">${slab(200, 130, 180, 26, base, "#160706")}<g class="top">${slab(200, 105, 180, 20, lid, side)}<path class="trace" pathLength="1" d="${path}" fill="none" stroke="${line}" stroke-width="7" stroke-linejoin="round" stroke-linecap="round"/></g></svg>`;
}
export function plug(how) {
  const at = { Works: 0, Halfway: -14, Planned: -26 }[how];
  const color = { Works: "#f7a81b", Halfway: "#f7a81b", Planned: "#ffffff" }[how];
  return `<svg viewBox="0 0 120 34" aria-hidden="true"><path d="M92 4h22v26H92Z" fill="#2b1110" stroke="#2b1110" stroke-width="6" stroke-linejoin="round"/><g class="lead-in" style="--at:${at}px"><path d="M-40 17H50" stroke="#2b1110" stroke-width="5"/><path d="M76 12h18M76 22h18" stroke="#2b1110" stroke-width="4"/><rect x="46" y="5" width="32" height="24" rx="6" fill="${color}" stroke="#2b1110" stroke-width="3"/></g></svg>`;
}


export const parts = PARTS.map(([title, crate, text]) => `<article class="part say"><h2>${title}</h2><p>${text}</p><code>${crate}</code></article>`).join("");
export const status = STATUS.map(([what, how, note]) => `<tr><th scope="row">${what}</th><td class="plug">${plug(how)}${how}</td><td>${note}</td></tr>`).join("");
export const examples = EXAMPLES.map(([name, folder, text, body, trace]) => {
  const card = `${drawing(body, trace)}<h3>${name}</h3><p>${text}</p>`;
  return isPublic
    ? `<li><a class="card" href="https://github.com/JonathanLStoff/syrup/tree/main/examples/plugins/${folder}">${card}</a></li>`
    : `<li><div class="card">${card}</div></li>`;
}).join("");
export const stack = [["#2b1110", "#160706"], ["#d47a06", "#a85d00"], ["#ffffff", "#d9d2d0"], ["#f7a81b", "#c97f00"]].map(([top, side], i) =>
  `<g class="step">${slab(210, 300 - i * 62, 190, 34, top, side)}${i === 3 ? knobAt(270, 98, 30, "#c8102e", "#8f0a20") + screenAt(150, 118) : ""}</g>`).join("");
