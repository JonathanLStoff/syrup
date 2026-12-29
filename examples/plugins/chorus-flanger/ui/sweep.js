const ZERO_POINT = 5;
const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const names = ["mode", "voices", "through_zero", "sync", "delay", "depth", "stereo"];
const [mode, voices, zero, sync, delay, depth, stereo] = names.map(syrup.param);
const element = (id) => document.getElementById(id);
let phase = 0;

const number = (param) => Number.parseFloat(param.text);

function settings() {
  const isFlanger = mode.value > 0.5;
  const isZero = isFlanger && zero.value > 0.5;
  const time = number(delay);
  const amount = number(depth) / 100;
  return {
    count: isFlanger ? 1 : [1, 2, 3][Math.round(voices.value * 2)],
    centre: isZero ? 0 : time,
    swing: isZero ? Math.min(time, ZERO_POINT) * amount : time * amount * 0.95,
    offset: number(stereo) / 360,
    isZero,
  };
}

function draw() {
  const scale = devicePixelRatio;
  const { clientWidth: width, clientHeight: height } = canvas;
  if (canvas.width !== Math.round(width * scale)) canvas.width = Math.round(width * scale);
  if (canvas.height !== Math.round(height * scale)) canvas.height = Math.round(height * scale);
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width, height);
  const colors = getComputedStyle(canvas);
  const color = (name) => colors.getPropertyValue(`--syrup-${name}`);
  const { count, centre, swing, offset, isZero } = settings();
  const [low, high] = isZero ? [-ZERO_POINT, ZERO_POINT] : [0, Math.max(5, (centre + swing) * 1.15)];
  const left = 46;
  const x = (cycle) => left + cycle * (width - left - 12);
  const y = (time) => height - 14 - ((time - low) / (high - low)) * (height - 28);
  const at = (cycle) => centre + swing * Math.sin(2 * Math.PI * cycle);

  context.font = "11px system-ui, sans-serif";
  context.textAlign = "right";
  context.textBaseline = "middle";
  context.lineWidth = 1;
  for (const time of isZero ? [low, 0, high] : [0, high / 2, high]) {
    context.strokeStyle = color("track");
    context.beginPath();
    context.moveTo(left, y(time));
    context.lineTo(width - 12, y(time));
    context.stroke();
    context.fillStyle = color("muted");
    context.fillText(`${time.toFixed(1)} ms`, left - 6, y(time));
  }
  context.strokeStyle = color("accent");
  context.globalAlpha = 0.6;
  context.lineWidth = 2;
  context.beginPath();
  for (let step = 0; step <= 100; step++) context.lineTo(x(step / 100), y(at(step / 100)));
  context.stroke();
  context.globalAlpha = 1;
  for (const channel of [0, 1]) {
    context.fillStyle = channel ? color("text") : color("accent");
    for (let voice = 0; voice < count; voice++) {
      const cycle = (phase + (voice + offset * channel) / count) % 1;
      context.beginPath();
      context.arc(x(cycle), y(at(cycle)), channel ? 5 : 7, 0, 2 * Math.PI);
      context.fill();
    }
  }
}

function change() {
  const isFlanger = mode.value > 0.5;
  element("voices").hidden = isFlanger;
  element("zero").hidden = !isFlanger;
  element("length").hidden = sync.value < 0.5;
  element("rate").hidden = sync.value > 0.5;
  draw();
}

for (const param of [mode, voices, zero, sync, delay, depth, stereo]) param.subscribe(change);
new ResizeObserver(draw).observe(canvas);
syrup.telemetry("phase", ([value]) => {
  if (value === phase) return;
  phase = value;
  draw();
});
