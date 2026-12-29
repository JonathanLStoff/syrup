const BANDS = 24;
const LOWEST = -72;
const HIGHEST = 0;
const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const readout = document.querySelector("output");
const buttons = [...document.querySelectorAll("button[data-show]")];
const params = Object.fromEntries(
  ["volume", "pan", "from"].map((kind) => [
    kind,
    Array.from({ length: BANDS }, (_, index) => syrup.param(`b${index + 1}.${kind}`)),
  ]),
);
let shown = "volume";
let levels = [];
let held;

const middle = () => ({ volume: 0.8, pan: 0.5 })[shown];

function draw() {
  const scale = devicePixelRatio;
  const { clientWidth: width, clientHeight: height } = canvas;
  if (canvas.width !== Math.round(width * scale)) canvas.width = Math.round(width * scale);
  if (canvas.height !== Math.round(height * scale)) canvas.height = Math.round(height * scale);
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width, height);
  const colors = getComputedStyle(canvas);
  const color = (name) => colors.getPropertyValue(`--syrup-${name}`);
  const step = width / (levels.length || 1);
  if (middle()) {
    context.strokeStyle = color("track");
    context.beginPath();
    context.moveTo(0, (1 - middle()) * height);
    context.lineTo(width, (1 - middle()) * height);
    context.stroke();
  }
  levels.forEach((level, index) => {
    const left = index * step + step * 0.12;
    const size = step * 0.76;
    context.fillStyle = color("track");
    context.fillRect(left, 0, size, height);
    const full = Math.min(1, Math.max(0, (level - LOWEST) / (HIGHEST - LOWEST)));
    context.globalAlpha = 0.55;
    context.fillStyle = color("accent");
    context.fillRect(left, height * (1 - full), size, height * full);
    context.globalAlpha = 1;
    context.fillStyle = index === held ? color("accent") : color("text");
    const place = (1 - params[shown][index].value) * (height - 4);
    context.fillRect(left, place, size, 4);
  });
}

function bandAt(event) {
  const x = event.clientX - canvas.getBoundingClientRect().left;
  return Math.min(levels.length - 1, Math.max(0, Math.floor((x / canvas.clientWidth) * levels.length)));
}

function show(index) {
  const verb = shown === "from" ? " follows" : ":";
  readout.textContent =
    index === undefined ? "" : `Band ${index + 1}${verb} ${params[shown][index].text}`;
}

function follow(event) {
  const index = bandAt(event);
  if (index !== held) {
    if (held !== undefined) params[shown][held].end();
    held = index;
    params[shown][index].begin();
  }
  const y = event.clientY - canvas.getBoundingClientRect().top;
  params[shown][index].set(Math.min(1, Math.max(0, 1 - y / canvas.clientHeight)));
}

canvas.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || levels.length === 0) return;
  canvas.setPointerCapture(event.pointerId);
  follow(event);
});
canvas.addEventListener("pointermove", (event) => {
  if (levels.length === 0) return;
  if (held === undefined) show(bandAt(event));
  else follow(event);
});
canvas.addEventListener("pointerleave", () => {
  if (held === undefined) show();
});
canvas.addEventListener("lostpointercapture", () => {
  if (held === undefined) return;
  params[shown][held].end();
  held = undefined;
  draw();
});
canvas.addEventListener("dblclick", (event) => {
  if (levels.length > 0) params[shown][bandAt(event)].reset();
});

for (const button of buttons) {
  button.addEventListener("click", () => {
    shown = button.dataset.show;
    for (const other of buttons) other.setAttribute("aria-pressed", String(other === button));
    show();
    draw();
  });
}
for (const [kind, list] of Object.entries(params)) {
  list.forEach((param, index) =>
    param.subscribe(() => {
      if (kind !== shown) return;
      if (index === held) show(index);
      draw();
    }),
  );
}
new ResizeObserver(draw).observe(canvas);
syrup.telemetry("bands", (values) => {
  if (values.length === levels.length && values.every((value, index) => value === levels[index])) {
    return;
  }
  levels = [...values];
  draw();
});

const tabs = [...document.querySelectorAll("nav button")];
for (const tab of tabs) {
  tab.addEventListener("click", () => {
    for (const other of tabs) {
      const isOpen = other === tab;
      other.setAttribute("aria-selected", String(isOpen));
      document.getElementById(other.getAttribute("aria-controls")).hidden = !isOpen;
    }
  });
}

const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const noteText = document.querySelector("#notes");
const hint = noteText.textContent;
const nameOf = (note) => {
  const number = Math.round(note);
  return `${NAMES[((number % 12) + 12) % 12]}${Math.floor(number / 12) - 1}`;
};
syrup.telemetry("notes", ([sung, ...played]) => {
  const list = [...new Set(played.sort((left, right) => left - right).map(nameOf))].join(" ");
  const parts = [sung ? `You sing ${nameOf(sung)}` : "", list ? `Playing ${list}` : ""];
  const text = parts.filter(Boolean).join(" · ") || hint;
  if (noteText.textContent !== text) noteText.textContent = text;
});
