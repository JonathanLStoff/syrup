const COUNT = 8;
const [LOW, HIGH] = [20, 20000];
const RANGE = 18;
const VIEW = 21;
const COLORS = ["#f28b82", "#fbbc64", "#f5e663", "#9be27a", "#5fd9c0", "#6ea8fe", "#b69cff", "#f59ad5"];
const FIELDS = ["on", "kind", "placement", "frequency", "gain", "q", "slope"];
const SHAPES = { bell: 0, cuts: [3, 4], notch: 5 };

const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const element = (id) => document.getElementById(id);
const bands = COLORS.map((color, index) => ({
  color,
  ...Object.fromEntries(FIELDS.map((field) => [field, syrup.param(`b${index + 1}.${field}`)])),
}));
let curves = new Float32Array();
let chosen = Math.min(COUNT - 1, Math.max(0, Number(syrup.kept("band", 0)) || 0));
let solo = false;
let held = null;

const kind = (band) => Math.round(band.kind.value * 5);
const isCut = (band) => SHAPES.cuts.includes(kind(band));
const hasGain = (band) => !isCut(band) && kind(band) !== SHAPES.notch;
const frequency = (band) => Number.parseFloat(band.frequency.text);
const gain = (band) => (hasGain(band) ? (band.gain.value * 2 - 1) * RANGE : 0);

const width = () => canvas.clientWidth;
const height = () => canvas.clientHeight;
const toX = (hertz) => (Math.log(hertz / LOW) / Math.log(HIGH / LOW)) * width();
const toHertz = (x) => LOW * (HIGH / LOW) ** Math.min(1, Math.max(0, x / width()));
const toY = (level) => (0.5 - level / VIEW / 2) * height();
const toLevel = (y) => (0.5 - y / height()) * 2 * VIEW;
const limit = (value) => Math.min(1, Math.max(0, value));

const buttons = bands.map((band, index) => {
  const button = document.createElement("button");
  button.textContent = index + 1;
  button.style.setProperty("--band", band.color);
  button.title = "Click to choose, double-click to switch on or off";
  button.onclick = () => choose(index);
  button.ondblclick = () => turn(band, band.on.value < 0.5);
  element("bands").append(button);
  return button;
});

function turn(band, isOn) {
  band.on.begin();
  band.on.set(isOn ? 1 : 0);
  band.on.end();
}

function setHertz(band, hertz) {
  band.frequency.setText(String(Math.min(HIGH, Math.max(LOW, hertz))));
}

function sendSolo() {
  element("solo").setAttribute("aria-pressed", solo);
  syrup.send("solo", solo ? chosen + 1 : 0);
}

function choose(index) {
  chosen = index;
  syrup.keep("band", index);
  document.body.style.setProperty("--syrup-accent", bands[index].color);
  for (const control of document.querySelectorAll("[data-of]")) {
    control.setAttribute("param", `b${index + 1}.${control.dataset.of}`);
  }
  if (solo) sendSolo();
  update();
}

function update() {
  const band = bands[chosen];
  const control = (field) => document.querySelector(`[data-of="${field}"]`);
  control("gain").hidden = !hasGain(band);
  control("q").hidden = isCut(band);
  control("slope").hidden = !isCut(band);
  buttons.forEach((button, index) => {
    const isOn = bands[index].on.value > 0.5;
    button.classList.toggle("on", isOn);
    button.classList.toggle("chosen", index === chosen);
    button.setAttribute("aria-label", `Band ${index + 1}, ${isOn ? "on" : "off"}`);
    button.setAttribute("aria-current", index === chosen);
  });
  canvas.setAttribute(
    "aria-label",
    `Band ${chosen + 1}: ${band.kind.text}, ${band.frequency.text}, ${hasGain(band) ? band.gain.text : ""}. ` +
      "Arrow keys move it, plus and minus change Q, and the numbers choose a band.",
  );
  draw();
}

function line(start, points, color, thickness, fill) {
  const y = (point) => toY(Math.max(-VIEW * 1.2, curves[start + point]));
  context.beginPath();
  for (let point = 0; point < points; point++) {
    context.lineTo((point / (points - 1)) * width(), y(point));
  }
  context.strokeStyle = context.fillStyle = color;
  context.lineWidth = thickness;
  if (fill) {
    context.lineTo(width(), toY(0));
    context.lineTo(0, toY(0));
    context.globalAlpha = 0.18;
    context.fill();
    context.globalAlpha = 1;
  } else {
    context.stroke();
  }
}

function draw() {
  const scale = devicePixelRatio;
  const [wide, high] = [Math.round(width() * scale), Math.round(height() * scale)];
  if (canvas.width !== wide) canvas.width = wide;
  if (canvas.height !== high) canvas.height = high;
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width(), height());
  const colors = getComputedStyle(canvas);
  const color = (name) => colors.getPropertyValue(`--syrup-${name}`);

  context.font = "10px system-ui, sans-serif";
  context.lineWidth = 1;
  context.strokeStyle = color("track");
  context.fillStyle = color("muted");
  context.beginPath();
  for (const hertz of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) {
    context.moveTo(toX(hertz), 0);
    context.lineTo(toX(hertz), height());
    context.fillText(hertz < 1000 ? hertz : `${hertz / 1000}k`, toX(hertz) + 3, height() - 5);
  }
  for (const level of [-12, -6, 0, 6, 12]) {
    context.moveTo(0, toY(level));
    context.lineTo(width(), toY(level));
    context.fillText(level > 0 ? `+${level}` : level, 4, toY(level) - 3);
  }
  context.stroke();

  const points = curves.length / (COUNT + 2);
  if (points) {
    line(points * (chosen + 2), points, bands[chosen].color, 1, true);
    const isSplit = curves.subarray(0, points).some((level, at) => level !== curves[points + at]);
    if (isSplit) line(points, points, color("muted"), 2);
    line(0, points, color("text"), 2);
  }
  bands.forEach((band, index) => {
    const isOn = band.on.value > 0.5;
    if (!isOn && index !== chosen) return;
    const [x, y] = [toX(frequency(band)), toY(gain(band))];
    context.beginPath();
    context.arc(x, y, index === chosen ? 10 : 8, 0, 2 * Math.PI);
    context.fillStyle = isOn ? band.color : color("surface");
    context.strokeStyle = index === chosen ? color("text") : band.color;
    context.lineWidth = 2;
    context.fill();
    context.stroke();
    context.fillStyle = isOn ? "#10141a" : color("muted");
    context.textAlign = "center";
    context.fillText(index + 1, x, y + 3.5);
    context.textAlign = "start";
  });
}

function nearest(event) {
  let best = null;
  bands.forEach((band, index) => {
    if (band.on.value < 0.5 && index !== chosen) return;
    const distance = Math.hypot(toX(frequency(band)) - event.offsetX, toY(gain(band)) - event.offsetY);
    if (distance < 16 && (!best || distance < best.distance)) best = { index, distance };
  });
  return best?.index ?? null;
}

canvas.onpointerdown = (event) => {
  const index = nearest(event);
  if (index === null || event.button) return;
  choose(index);
  held = bands[index];
  canvas.setPointerCapture(event.pointerId);
  held.frequency.begin();
  held.gain.begin();
};
canvas.onpointermove = (event) => {
  if (!held) {
    canvas.style.cursor = nearest(event) === null ? "default" : "grab";
    return;
  }
  setHertz(held, toHertz(event.offsetX));
  if (hasGain(held)) held.gain.set(limit((toLevel(event.offsetY) / RANGE + 1) / 2));
};
canvas.onpointerup = canvas.onpointercancel = () => {
  held?.frequency.end();
  held?.gain.end();
  held = null;
};
canvas.ondblclick = (event) => {
  const index = nearest(event);
  if (index !== null) {
    turn(bands[index], bands[index].on.value < 0.5);
    return;
  }
  const free = bands.findIndex((band) => band.on.value < 0.5 && kind(band) === SHAPES.bell);
  if (free < 0) return;
  const band = bands[free];
  band.gain.begin();
  band.gain.set(limit((toLevel(event.offsetY) / RANGE + 1) / 2));
  band.gain.end();
  setHertz(band, toHertz(event.offsetX));
  turn(band, true);
  choose(free);
};

function widen(amount) {
  const { q } = bands[chosen];
  q.begin();
  q.set(limit(q.value + amount));
  q.end();
}
canvas.addEventListener(
  "wheel",
  (event) => {
    event.preventDefault();
    widen(event.deltaY < 0 ? 0.03 : -0.03);
  },
  { passive: false },
);
canvas.onkeydown = (event) => {
  const band = bands[chosen];
  const step = event.shiftKey ? 0.2 : 1;
  const keys = {
    ArrowLeft: () => setHertz(band, frequency(band) / 2 ** (step / 12)),
    ArrowRight: () => setHertz(band, frequency(band) * 2 ** (step / 12)),
    ArrowUp: () => band.gain.setText(String(gain(band) + step / 2)),
    ArrowDown: () => band.gain.setText(String(gain(band) - step / 2)),
    "+": () => widen(0.03),
    "-": () => widen(-0.03),
    Enter: () => turn(band, band.on.value < 0.5),
  };
  if (event.key >= "1" && event.key <= "8") choose(Number(event.key) - 1);
  else if (keys[event.key]) keys[event.key]();
  else return;
  event.preventDefault();
};

element("solo").onclick = () => {
  solo = !solo;
  sendSolo();
};
element("freeze").onclick = (event) => {
  const isFrozen = event.currentTarget.getAttribute("aria-pressed") !== "true";
  event.currentTarget.setAttribute("aria-pressed", isFrozen);
  for (const id of ["before", "after"]) element(id).setAttribute("source", isFrozen ? "" : id);
};

for (const band of bands) for (const field of FIELDS) band[field].subscribe(update);
new ResizeObserver(draw).observe(canvas);
syrup.telemetry("curves", (values) => {
  if (values.length === curves.length && values.every((level, at) => level === curves[at])) return;
  curves = values.slice();
  draw();
});
sendSolo();
choose(chosen);
