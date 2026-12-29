const LOWEST = -60;
const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const [style, threshold, ratio, knee] = ["style", "threshold", "ratio", "knee"].map(syrup.param);
let activity = [LOWEST, 0];

const plain = (param) => {
  const { min, max } = param;
  const value = Number.parseFloat(param.text);
  return Number.isFinite(value) ? value : min + (max - min) * param.value;
};

const isOptical = () => style.value > 0.5;

function gainAt(level) {
  const slope = 1 / plain(ratio) - 1;
  const width = plain(knee) + (isOptical() ? 12 : 0);
  const over = level - plain(threshold);
  if (over <= -width / 2) return 0;
  if (over < width / 2) return (slope * (over + width / 2) ** 2) / (2 * width);
  return slope * over;
}

function draw() {
  const scale = devicePixelRatio;
  const { clientWidth: width, clientHeight: height } = canvas;
  if (canvas.width !== Math.round(width * scale)) canvas.width = Math.round(width * scale);
  if (canvas.height !== Math.round(height * scale)) canvas.height = Math.round(height * scale);
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width, height);
  const x = (level) => (1 - level / LOWEST) * width;
  const y = (level) => (level / LOWEST) * height;
  const colors = getComputedStyle(canvas);
  const color = (name) => colors.getPropertyValue(`--syrup-${name}`);
  context.strokeStyle = color("track");
  context.lineWidth = 1;
  context.beginPath();
  for (let level = -48; level < 0; level += 12) {
    context.moveTo(x(level), 0);
    context.lineTo(x(level), height);
    context.moveTo(0, y(level));
    context.lineTo(width, y(level));
  }
  context.moveTo(0, height);
  context.lineTo(width, 0);
  context.stroke();
  context.strokeStyle = color("accent");
  context.lineWidth = 2;
  context.beginPath();
  for (let level = LOWEST; level <= 0; level += 0.5) {
    context.lineTo(x(level), y(level + gainAt(level)));
  }
  context.stroke();
  const [level, reduction] = activity;
  if (level > LOWEST) {
    context.fillStyle = color("text");
    context.beginPath();
    context.arc(x(level), y(level - reduction), 4, 0, 2 * Math.PI);
    context.fill();
  }
}

const RATIO_DISTANCE = 200;
let drag;

canvas.addEventListener("pointerdown", (event) => {
  if (event.button !== 0) return;
  canvas.setPointerCapture(event.pointerId);
  drag = { x: event.clientX, y: event.clientY, threshold: threshold.value, ratio: ratio.value };
  threshold.begin();
  ratio.begin();
});
canvas.addEventListener("pointermove", (event) => {
  if (!drag) return;
  threshold.set(drag.threshold + (event.clientX - drag.x) / canvas.clientWidth);
  ratio.set(drag.ratio + (event.clientY - drag.y) / RATIO_DISTANCE);
});
canvas.addEventListener("lostpointercapture", () => {
  if (!drag) return;
  drag = undefined;
  threshold.end();
  ratio.end();
});
canvas.addEventListener("dblclick", () => {
  threshold.reset();
  ratio.reset();
});

for (const param of [style, threshold, ratio, knee]) param.subscribe(draw);
new ResizeObserver(draw).observe(canvas);
syrup.telemetry("activity", (values) => {
  if (values[0] === activity[0] && values[1] === activity[1]) return;
  activity = [...values];
  draw();
});
