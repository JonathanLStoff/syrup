// A plugin that comes apart. Each part is a crate, and each part shows the live settings.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";

const COLA = "#2b1110", CHERRY = "#c8102e", AMBER = "#f7a81b", TOFFEE = "#d47a06", MILK = "#ffffff";
const [W, D] = [6, 4];
const [CLOSED, APART, LIFT, SLIDE] = [0.44, 2.5, 1.5, 0.5];
const SWEEP = 1.5 * Math.PI;

export const CURVES = [
  Math.tanh,
  (x) => (x > 0 ? 1 - Math.exp(-x) : (Math.exp(0.6 * x) - 1) / 0.6),
  (x) => x / (1 + x ** 4) ** 0.25,
];
export const KNOBS = {
  drive: { min: 0, max: 36, x: 1.75, z: 0.45, r: 0.82, color: CHERRY, label: "Drive" },
  bias: { min: -100, max: 100, x: -2.25, z: 1.1, r: 0.36, color: COLA, label: "Bias" },
  tone: { min: -12, max: 12, x: -1.05, z: 1.1, r: 0.36, color: COLA, label: "Tone" },
  mix: { min: 0, max: 100, x: 0.15, z: 1.1, r: 0.36, color: COLA, label: "Mix" },
};

const plastic = (color, more) => new THREE.MeshPhysicalMaterial({
  color, roughness: 0.4, clearcoat: color === COLA ? 0.2 : 0.4, clearcoatRoughness: 0.3, envMapIntensity: color === COLA ? 0.3 : 0.75, ...more,
});

function picture(width, height, draw) {
  const canvas = Object.assign(document.createElement("canvas"), { width, height });
  const context = canvas.getContext("2d");
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 8;
  const redraw = () => { draw(context, width, height); texture.needsUpdate = true; };
  redraw();
  return { texture, redraw };
}

function flat(width, depth, texture, more) {
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(width, depth),
    new THREE.MeshBasicMaterial({ map: texture, transparent: true, toneMapped: false, ...more }));
  mesh.rotation.x = -Math.PI / 2;
  return mesh;
}

export function createDevice(canvas, state, { onTurn, layout, still = false } = {}) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  renderer.toneMapping = THREE.NoToneMapping;
  const scene = new THREE.Scene();
  const bake = new THREE.PMREMGenerator(renderer);
  scene.environment = bake.fromScene(new RoomEnvironment(), 0.04).texture;
  scene.environmentIntensity = 0.62;
  const camera = new THREE.OrthographicCamera(-5, 5, 5, -5, 0.1, 80);
  const sun = new THREE.DirectionalLight("#fff4e0", 2.3);
  sun.position.set(-5, 12, 5);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.radius = 5;
  Object.assign(sun.shadow.camera, { left: -8, right: 8, top: 9, bottom: -9, near: 1, far: 32 });
  sun.shadow.normalBias = 0.03;
  scene.add(sun);

  const device = new THREE.Group();
  scene.add(device);
  const solid = (geometry, material, parent, x = 0, y = 0, z = 0) => {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.position.set(x, y, z);
    mesh.castShadow = mesh.receiveShadow = true;
    parent.add(mesh);
    return mesh;
  };
  const layers = [0.42, 0.42, 0.42, 0.42, 0.42].map((height, i) => {
    const layer = new THREE.Group();
    const color = [COLA, TOFFEE, MILK, COLA, MILK][i];
    solid(new RoundedBoxGeometry(W, height, D, 5, 0.14), plastic(color), layer, 0, 0, 0);
    device.add(layer);
    return layer;
  });
  const [client, realtime, dsp, params, face] = layers;

  // The plugin client: Rust goes in, an audio plugin comes out.
  for (const [i, words] of [["Rust"], ["Audio", "plugin"]].entries()) {
    const x = i ? 1.35 : -1.35;
    solid(new RoundedBoxGeometry(2.2, 0.22, 1.5, 4, 0.08), plastic(AMBER), client, x, 0.26, 0);
    const sign = picture(512, 320, (c, w, h) => {
      c.clearRect(0, 0, w, h);
      c.fillStyle = COLA;
      c.font = `800 ${words.length > 1 ? 118 : 160}px 'Anybody Variable', sans-serif`;
      c.textAlign = "center";
      c.textBaseline = "middle";
      words.forEach((word, line) => c.fillText(word, w / 2, h / 2 + 8 + (line - (words.length - 1) / 2) * 122));
    });
    const label = flat(2, 1.25, sign.texture);
    label.position.set(x, 0.375, 0);
    client.add(label);
    document.fonts?.ready.then(sign.redraw);
    for (let pin = 0; pin < 6; pin++) solid(new THREE.BoxGeometry(0.16, 0.1, 0.5), plastic(AMBER, { metalness: 0.6, roughness: 0.25 }), client, x - 0.8 + pin * 0.32, 0, D / 2);
  }

  // The lock-free queue: a ring of cells with a writer and a reader.
  const CELLS = 24;
  const cells = Array.from({ length: CELLS }, (_, i) => {
    const angle = (i / CELLS) * Math.PI * 2;
    const cell = solid(new RoundedBoxGeometry(0.25, 0.26, 0.5, 3, 0.05), plastic(MILK), realtime, Math.cos(angle) * 1.95, 0.27, Math.sin(angle) * 1.32);
    cell.rotation.y = -Math.atan2(Math.sin(angle) * 1.32, Math.cos(angle) * 1.95) + Math.PI / 2;
    return cell;
  });
  const [full, empty] = [new THREE.Color(COLA), new THREE.Color(MILK)];

  // The DSP: the saturator's real curve at every drive setting, with the current one picked out.
  const [ACROSS, ALONG] = [64, 36];
  const [SPAN_X, SPAN_Z] = [5.2, 3.2];
  const hill = new THREE.PlaneGeometry(SPAN_X, SPAN_Z, ACROSS, ALONG).rotateX(-Math.PI / 2);
  const terrain = solid(hill, plastic(AMBER, { side: THREE.DoubleSide, roughness: 0.3 }), dsp, 0, 0.62, 0);
  const lineAt = new Float32Array((ACROSS + 1) * 3);
  const ridge = new THREE.Mesh(new THREE.BufferGeometry(), plastic(CHERRY));
  ridge.castShadow = true;
  ridge.position.y = 0.62;
  dsp.add(ridge);
  const shape = (x, drive) => {
    const curve = CURVES[state.curve], gain = 10 ** (drive / 20), offset = (state.bias / 100) * 0.6;
    return curve(x * gain * 0.35 + offset) - curve(offset);
  };
  let drawn = "";
  function reshape() {
    const key = [state.curve, state.bias, state.drive].map((v) => v.toFixed(2)).join();
    if (key === drawn) return;
    drawn = key;
    const at = hill.attributes.position;
    for (let i = 0; i < at.count; i++) {
      const drive = (0.5 - at.getZ(i) / SPAN_Z) * 36;
      at.setY(i, 0.3 * shape((at.getX(i) / SPAN_X) * 2, drive));
    }
    at.needsUpdate = true;
    hill.computeVertexNormals();
    const z = (0.5 - state.drive / 36) * SPAN_Z;
    const points = [];
    for (let i = 0; i <= ACROSS; i++) {
      const x = (i / ACROSS - 0.5) * SPAN_X;
      points.push(new THREE.Vector3(x, 0.03 + 0.3 * shape((x / SPAN_X) * 2, state.drive), z));
    }
    ridge.geometry.dispose();
    ridge.geometry = new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points), 96, 0.055, 10);
  }

  // The parameters: one fader for each.
  const faders = Object.keys(KNOBS).map((id, i) => {
    const z = -1.35 + i * 0.9;
    solid(new RoundedBoxGeometry(5.1, 0.08, 0.16, 3, 0.03), plastic(TOFFEE), params, 0, 0.23, z);
    return [id, solid(new RoundedBoxGeometry(0.46, 0.34, 0.62, 4, 0.08), plastic(id === "drive" ? CHERRY : AMBER), params, 0, 0.36, z)];
  });

  // The window: knobs you can turn and a scope of the real output.
  const samples = new Float32Array(1024);
  const scope = picture(1024, 384, (c, w, h) => {
    c.fillStyle = COLA;
    c.fillRect(0, 0, w, h);
    c.strokeStyle = "#5a2f2a";
    c.lineWidth = 3;
    c.beginPath();
    c.moveTo(0, h / 2);
    c.lineTo(w, h / 2);
    c.stroke();
    c.strokeStyle = AMBER;
    c.lineWidth = 11;
    c.lineJoin = "round";
    c.beginPath();
    let from = 0;
    const loud = 0.86 / Math.max(0.12, samples.reduce((most, x) => Math.max(most, Math.abs(x)), 0));
    while (from < 380 && !(samples[from] <= 0 && samples[from + 1] > 0)) from++;
    for (let i = 0; i <= 320; i++) {
      const y = h / 2 - Math.max(-1, Math.min(1, samples[(from + i * 2) % 1024] * loud)) * h * 0.43;
      if (i) c.lineTo((i / 320) * w, y); else c.moveTo(0, y);
    }
    c.stroke();
  });
  solid(new RoundedBoxGeometry(3.5, 0.1, 1.55, 4, 0.05), plastic(COLA), face, -1.05, 0.22, -0.88);
  const screen = flat(3.3, 1.35, scope.texture);
  screen.position.set(-1.05, 0.278, -0.88);
  face.add(screen);
  const print = picture(2048, 1366, (c, w, h) => {
    c.clearRect(0, 0, w, h);
    c.fillStyle = COLA;
    c.textAlign = "center";
    const px = (x) => (x / W + 0.5) * w, py = (z) => (z / D + 0.5) * h;
    for (const knob of Object.values(KNOBS)) {
      const big = knob.r > 0.5;
      c.font = `700 ${big ? 92 : 62}px "Atkinson Hyperlegible Next Variable", sans-serif`;
      c.fillText(knob.label, px(knob.x), py(knob.z + knob.r) + (big ? 134 : 92));
      c.lineCap = "round";
      c.strokeStyle = COLA;
      const ticks = big ? 13 : 7;
      for (let i = 0; i < ticks; i++) {
        const angle = Math.PI / 2 + (2 * Math.PI - SWEEP) / 2 + (i / (ticks - 1)) * SWEEP;
        const [inner, outer] = [knob.r * 341 + 24, knob.r * 341 + (big ? 58 : 40)];
        c.lineWidth = big ? 9 : 6;
        c.beginPath();
        c.moveTo(px(knob.x) + Math.cos(angle) * inner, py(knob.z) + Math.sin(angle) * inner);
        c.lineTo(px(knob.x) + Math.cos(angle) * outer, py(knob.z) + Math.sin(angle) * outer);
        c.stroke();
      }
    }
  });
  const ink = flat(W, D, print.texture);
  ink.position.y = 0.214;
  face.add(ink);
  document.fonts?.ready.then(print.redraw);
  const knobs = Object.entries(KNOBS).map(([id, spec]) => {
    const knob = new THREE.Group();
    knob.position.set(spec.x, 0.21, spec.z);
    const tall = spec.r * 0.42 + 0.14;
    const outline = [[0, tall], [spec.r * 0.82, tall], [spec.r * 0.9, tall - 0.03], [spec.r * 0.94, tall - 0.09], [spec.r, 0]].map(([x, y]) => new THREE.Vector2(x, y));
    const body = solid(new THREE.LatheGeometry(outline, 72), plastic(spec.color, { side: THREE.DoubleSide }), knob);
    const mark = solid(new RoundedBoxGeometry(spec.r * 0.13, 0.04, spec.r * 0.5, 3, 0.018), plastic(MILK), knob, 0, tall + 0.005, -spec.r * 0.5);
    body.userData.knob = mark.userData.knob = id;
    face.add(knob);
    return [id, knob, body];
  });

  const share = (id) => (state[id] - KNOBS[id].min) / (KNOBS[id].max - KNOBS[id].min);
  let [open, goal, focus, focusGoal, last, beat] = [still ? 0 : 0.55, 0, 4, 4, 0, 0];
  let [visible, frame, size] = [true, 0, { width: 1, height: 1 }];

  function resize() {
    const { clientWidth: width, clientHeight: height } = canvas;
    if (!width || !height) return;
    size = { width, height };
    renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    renderer.setSize(width, height, false);
    if (still) draw(last);
  }

  function draw(now) {
    const seconds = Math.min((now - last) / 1000, 0.05);
    last = now;
    const ease = still ? 1 : 1 - Math.exp(-seconds * 7);
    open += (goal - open) * ease;
    focus += (focusGoal - focus) * ease;
    sun.shadow.intensity = 1 - 0.75 * open;
    const place = layout(size, open);
    const total = place.span;
    const half = (total * size.height) / place.height / 2;
    const units = (2 * half) / size.height;
    camera.top = half; camera.bottom = -half;
    camera.left = -units * size.width / 2; camera.right = -camera.left;
    camera.position.set(0, 12, 13.5);
    camera.lookAt(0, 0, 0);
    camera.setViewOffset(size.width, size.height, (0.5 - place.x) * size.width, (0.5 - place.y) * size.height, size.width, size.height);
    camera.updateProjectionMatrix();
    device.rotation.y = place.turn;
    layers.forEach((layer, i) => {
      const raised = Math.max(0, Math.min(1, i - focus));
      layer.position.y = CLOSED * (i - 2) * (1 - open) + open * ((i - focus) * APART + raised * LIFT);
      layer.position.z = open * (focus - i) * SLIDE;
    });
    reshape();
    for (const [id, knob] of knobs) knob.rotation.y = SWEEP / 2 - share(id) * SWEEP;
    for (const [id, cap] of faders) cap.position.x = -2.2 + share(id) * 4.4;
    const writer = Math.floor(beat) % CELLS, waiting = 7;
    cells.forEach((cell, i) => {
      const behind = (writer - i + CELLS) % CELLS;
      cell.material.color.lerp(behind < waiting ? full : empty, still ? 1 : 0.3);
      cell.position.y += ((behind < waiting ? 0.34 : 0.27) - cell.position.y) * (still ? 1 : 0.3);
    });
    if (state.playing || (open > 0.5 && Math.abs(focus - 1) < 0.6)) beat += seconds * 14;
    renderer.render(scene, camera);
  }

  const cast = new THREE.Raycaster();
  const under = (event) => {
    const box = canvas.getBoundingClientRect();
    cast.setFromCamera(new THREE.Vector2(((event.clientX - box.left) / box.width) * 2 - 1, 1 - ((event.clientY - box.top) / box.height) * 2), camera);
    return cast.intersectObjects(knobs.map(([, , body]) => body))[0]?.object.userData.knob;
  };
  let held = null;
  canvas.addEventListener("pointerdown", (event) => {
    const id = under(event);
    if (!id) return;
    held = { id, y: event.clientY, x: event.clientX, from: share(id) };
    canvas.setPointerCapture(event.pointerId);
    onTurn(id, state[id], true);
    event.preventDefault();
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!held) { canvas.style.cursor = under(event) ? "grab" : ""; return; }
    canvas.style.cursor = "grabbing";
    const { min, max } = KNOBS[held.id];
    const moved = (held.y - event.clientY + event.clientX - held.x) / 180;
    onTurn(held.id, min + Math.max(0, Math.min(1, held.from + moved)) * (max - min), false);
  });
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => { held = null; canvas.style.cursor = ""; });
  canvas.addEventListener("touchstart", (event) => { if (held) event.preventDefault(); }, { passive: false });

  const api = {
    /** How far apart the parts are, from 0 to 1, and which one is in the middle, from 0 (client) to 4 (window). */
    set(apart, part) { [goal, focusGoal] = [apart, part]; if (still) draw(last); },
    show(heard) { samples.set(heard); scope.redraw(); if (still) draw(last); },
    draw: () => draw(last),
    onFrame: null,
  };
  function loop(now) {
    frame = 0;
    if (!visible || document.hidden) return;
    api.onFrame?.();
    draw(now);
    frame = requestAnimationFrame(loop);
  }
  const wake = () => { if (!frame && !still) frame = requestAnimationFrame(loop); };
  new ResizeObserver(resize).observe(canvas);
  new IntersectionObserver((entries) => { const entry = entries.at(-1); visible = entry.isIntersecting; if (visible) wake(); }).observe(canvas);
  document.addEventListener("visibilitychange", wake);
  resize();
  wake();
  return api;
}
