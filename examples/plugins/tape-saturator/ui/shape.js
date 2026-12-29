const HARMONICS = 7;
const REFERENCE = 10 ** (-12 / 20);
const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const [curve, drive, bias] = ["curve", "drive", "bias"].map(syrup.param);
let peak = 0;

const plain = ({ min, max, value }) => min + (max - min) * value;

const shapes = [
  Math.tanh,
  (x) => (x > 0 ? 1 - Math.exp(-x) : (Math.exp(0.6 * x) - 1) / 0.6),
  (x) => x / (1 + x ** 4) ** 0.25,
];

function transfer() {
  const shape = shapes[Math.round(curve.value * (shapes.length - 1))];
  const gain = 10 ** (plain(drive) / 20);
  const offset = (plain(bias) / 100) * 0.6;
  return (x) => shape(x * gain + offset) - shape(offset);
}

function harmonics(output) {
  const steps = 256;
  const levels = [];
  for (let order = 1; order <= HARMONICS; order++) {
    let [real, imaginary] = [0, 0];
    for (let step = 0; step < steps; step++) {
      const phase = (2 * Math.PI * step) / steps;
      const value = output(REFERENCE * Math.sin(phase));
      real += value * Math.cos(order * phase);
      imaginary += value * Math.sin(order * phase);
    }
    levels.push(Math.hypot(real, imaginary));
  }
  return levels.map((level) => 20 * Math.log10(level / levels[0] + 1e-9));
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
  const output = transfer();
  const bottom = height - 64;
  const x = (value) => ((value + 1) / 2) * width;
  const y = (value) => (0.5 - value / 3.6) * bottom;
  context.lineWidth = 1;
  context.strokeStyle = color("track");
  context.beginPath();
  context.moveTo(0, y(0));
  context.lineTo(width, y(0));
  context.moveTo(x(0), 0);
  context.lineTo(x(0), bottom);
  context.stroke();
  context.strokeStyle = color("accent");
  const line = (limit, thickness, alpha) => {
    context.lineWidth = thickness;
    context.globalAlpha = alpha;
    context.beginPath();
    for (let value = -limit; value <= limit; value += limit / 100) {
      context.lineTo(x(value), y(output(value)));
    }
    context.stroke();
    context.globalAlpha = 1;
  };
  line(1, 1.5, 0.45);
  if (peak > 0.001) line(Math.min(peak, 1), 3, 1);

  context.font = "11px system-ui, sans-serif";
  context.textAlign = "center";
  const slot = width / HARMONICS;
  harmonics(output).forEach((level, index) => {
    const size = Math.max(0, 1 + level / 80) * 40;
    context.fillStyle = color("accent");
    context.fillRect(slot * (index + 0.25), height - 18 - size, slot / 2, size);
    context.fillStyle = color("muted");
    context.fillText(index + 1, slot * (index + 0.5), height - 5);
  });
}

for (const param of [curve, drive, bias]) param.subscribe(draw);
new ResizeObserver(draw).observe(canvas);
syrup.telemetry("peak", ([value]) => {
  const next = Math.max(value, peak * 0.9);
  if (Math.abs(next - peak) < 0.001) return;
  peak = next;
  draw();
});
