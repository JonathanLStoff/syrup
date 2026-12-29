const ALGORITHM = 0;
const CONVOLUTION = 1;
const FILE = 3;
const LARGEST = 3_000_000;
const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const [mode, blend, room, predelay, decay, mix] = [
  "mode", "blend", "room", "predelay", "decay", "mix",
].map(syrup.param);
const element = (id) => document.getElementById(id);
const number = (param) => Number.parseFloat(param.text);
const choice = (param, count) => Math.round(param.value * (count - 1));
let impulse = null;
let problem = "";

function shares() {
  const current = choice(mode, 3);
  if (current === ALGORITHM) return [1, 0];
  if (current === CONVOLUTION) return [0, 1];
  const angle = (blend.value * Math.PI) / 2;
  return [Math.cos(angle), Math.sin(angle)];
}

function draw() {
  const scale = devicePixelRatio;
  const { clientWidth: width, clientHeight: height } = canvas;
  if (canvas.width !== Math.round(width * scale)) canvas.width = Math.round(width * scale);
  if (canvas.height !== Math.round(height * scale)) canvas.height = Math.round(height * scale);
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width, height);
  const colors = getComputedStyle(canvas);
  const color = (name) => colors.getPropertyValue(name);
  const [hall, own] = shares();
  const late = number(predelay) / 1000;
  const seconds = number(decay);
  const roomSeconds = impulse?.seconds ?? 0;
  const longest = late + Math.max(0.5, hall > 0 ? seconds : 0, own > 0 ? roomSeconds : 0);
  const left = 14;
  const x = (time) => left + (time / longest) * (width - left * 2);
  const middle = (height - 18) / 2;
  const size = middle - 12;
  // Loudness in decibels, so that the quiet end stays visible.
  const tall = (level) => Math.max(0, 1 + Math.log10(Math.max(level, 1e-6)) / 3) * size;

  context.font = "11px system-ui, sans-serif";
  context.textAlign = "center";
  const step = [0.1, 0.25, 0.5, 1, 2, 5].find((step) => longest / step <= 8);
  for (let time = 0; time < longest; time += step) {
    context.strokeStyle = color("--syrup-track");
    context.beginPath();
    context.moveTo(x(time), 8);
    context.lineTo(x(time), height - 20);
    context.stroke();
    context.fillStyle = color("--syrup-muted");
    context.fillText(`${Number(time.toFixed(2))} s`, x(time) + (time ? 0 : 6), height - 6);
  }

  function shape(points, fill, share) {
    context.beginPath();
    for (const [time, level] of points) context.lineTo(x(time), middle - tall(level * share));
    for (const [time, level] of points.toReversed()) context.lineTo(x(time), middle + tall(level * share));
    context.closePath();
    context.fillStyle = fill;
    context.globalAlpha = 0.55;
    context.fill();
    context.globalAlpha = 1;
    context.strokeStyle = fill;
    context.stroke();
  }
  if (own > 0 && impulse?.peaks) {
    const { peaks } = impulse;
    shape(peaks.map((peak, at) => [late + (at / peaks.length) * roomSeconds, peak]), color("--room"), own);
  }
  if (hall > 0) {
    const points = Array.from({ length: 101 }, (_, at) => [late + (at / 100) * seconds, 10 ** (-3 * (at / 100))]);
    shape(points, color("--syrup-accent"), hall);
  }
}

function change() {
  const current = choice(mode, 3);
  const isFile = choice(room, 4) === FILE;
  const usesRoom = current !== ALGORITHM;
  element("room").hidden = !usesRoom;
  element("file").hidden = !usesRoom || !isFile;
  element("blend").hidden = current !== 2;
  for (const knob of document.querySelectorAll(".hall")) knob.hidden = current === CONVOLUTION;
  const text = element("name");
  const issue = problem || impulse?.problem || "";
  text.classList.toggle("problem", Boolean(issue));
  text.textContent = issue
    ? `${impulse?.name ? `${impulse.name}: ` : ""}${issue}`
    : impulse?.name || "Or drop a WAV, FLAC or AIFF file on the picture. It is silent until then.";
  draw();
}

async function take(file) {
  if (!file) return;
  if (file.size > LARGEST) {
    problem = "Dropped files can have up to 3 MB. Use the button for larger ones.";
    change();
    return;
  }
  const reader = new FileReader();
  reader.onload = () => {
    const [, data] = reader.result.split(",", 2);
    syrup.send("file", { name: file.name, data: data ?? "" });
  };
  reader.onerror = () => {
    problem = "The file could not be read.";
    change();
  };
  reader.readAsDataURL(file);
}

const picture = element("picture");
addEventListener("dragover", (event) => {
  event.preventDefault();
  picture.classList.add("drop");
});
addEventListener("dragleave", (event) => {
  if (!event.relatedTarget) picture.classList.remove("drop");
});
addEventListener("drop", (event) => {
  event.preventDefault();
  picture.classList.remove("drop");
  take(event.dataTransfer.files[0]);
});
element("load").onclick = () => syrup.send("choose");
element("input").onchange = ({ target }) => {
  take(target.files[0]);
  target.value = "";
};
syrup.on("choose", () => element("input").click());
syrup.on("loaded", (result) => {
  problem = result.problem ?? "";
  if (!problem) {
    if (choice(room, 4) !== FILE) room.set(1);
    if (choice(mode, 3) === ALGORITHM) mode.set(0.5);
  }
  syrup.send("describe");
});
syrup.on("room", (description) => {
  impulse = description;
  change();
});
room.subscribe(() => {
  problem = "";
  syrup.send("describe");
});
for (const param of [mode, blend, predelay, decay, mix]) param.subscribe(change);
new ResizeObserver(draw).observe(canvas);
