/** Stands in for the plugin behind the controls in the docs. It keeps every value on the page. */
((start) => {
  const texts = {
    float: ({ decimals = 0, unit }, value) => `${value.toFixed(decimals)} ${unit}`.trim(),
    choice: ({ choices }, value) => choices[value],
    bool: (_, value) => (value ? "On" : "Off"),
  };
  const plain = (info, normalized) => {
    const share = info.steps ? Math.round(normalized * info.steps) / info.steps : normalized;
    return info.min + share * (info.max - info.min);
  };
  const describe = (index, normalized) => [
    index,
    normalized,
    texts[start.params[index].kind](start.params[index], plain(start.params[index], normalized)),
  ];
  const values = start.params.map((info) => info.defaultValue);
  start.values = values.map((value, index) => describe(index, value));

  const presets = start.presets.map(([name, category, ...settings], id) => {
    return { id: String(id), name, category, author: "", tags: [], factory: true, favorite: false, settings };
  });
  const state = { current: "0", changed: false, slot: "A", canUndo: false, canRedo: false, error: null };
  const other = { A: null, B: null };
  let undo = null;
  const events = (...list) => window.syrup.receive([[], list]);
  const share = () => events(["syrup:presets", { ...state, list: presets }]);
  const show = (index, value) => {
    values[index] = value;
    window.syrup.receive([[describe(index, value)], []]);
  };
  const load = (entry) => {
    undo = { values: [...values], current: state.current };
    entry.settings.forEach((value, index) => value === null || show(index, value));
    Object.assign(state, { current: entry.id, changed: false, canUndo: true });
  };
  const commands = {
    load: (id) => load(presets.find((entry) => entry.id === id)),
    step(count) {
      const at = presets.findIndex((entry) => entry.id === state.current);
      load(presets[(at + count + presets.length) % presets.length]);
    },
    favorite(id, isFavorite) {
      presets.find((entry) => entry.id === id).favorite = isFavorite;
    },
    undo() {
      undo?.values.forEach((value, index) => show(index, value));
      Object.assign(state, { current: undo?.current ?? state.current, canUndo: false });
      undo = null;
    },
    switch() {
      other[state.slot] = [...values];
      state.slot = state.slot === "A" ? "B" : "A";
      other[state.slot]?.forEach((value, index) => show(index, value));
    },
    save() {
      state.error = "Saving works in a plugin, not on this page.";
    },
  };

  const held = new Map();
  window.syrupPreviewHost = (text) => {
    const [kind, ...rest] = JSON.parse(text);
    if (kind === "load") share();
    if (kind === "set") {
      show(...rest);
      if (!state.changed) {
        state.changed = true;
        share();
      }
    }
    if (kind === "text") {
      const [index, typed] = rest;
      const { min, max } = start.params[index];
      const number = Number.parseFloat(typed);
      const value = (number - min) / (max - min);
      show(index, Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : values[index]);
    }
    if (kind === "note") {
      const [, key, velocity] = rest;
      if (velocity > 0) held.set(key, velocity);
      else held.delete(key);
    }
    if (kind === "preset") {
      state.error = null;
      commands[rest[0]]?.(...rest.slice(1));
      share();
    }
  };

  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const time = () => (still.matches ? 1.3 : performance.now() / 1000);
  const loud = () => Math.max(0.35 + 0.2 * Math.sin(time() * 2.1), ...held.values()) * (0.3 + values[0]);
  const sources = {
    level: () => [0, 0.4].map((late) => 20 * Math.log10(loud() * (0.8 + 0.15 * Math.sin(time() * 9 + late)))),
    wave: () => {
      const pitch = held.size ? 2 ** ((Math.min(...held.keys()) - 60) / 12) : 1;
      return Array.from({ length: 1024 }, (_, at) => {
        const turn = (at / 1024) * Math.PI * 10 * pitch;
        return loud() * Math.tanh((Math.sin(turn) + 0.4 * Math.sin(turn * 3 + time())) * (1 + 3 * values[1]));
      });
    },
    spectrum: () =>
      Array.from({ length: 96 }, (_, at) => {
        const ripple = 14 * Math.sin(at * 0.9 + time() * 1.7) * Math.sin(at * 0.23 - time());
        return 20 * Math.log10(loud()) - 12 - at * (0.75 - 0.4 * values[1]) + ripple;
      }),
  };
  start.sources = Object.keys(sources);
  window.syrupPreview = {
    start,
    telemetry(name, read) {
      let frame = 0;
      const draw = () => {
        read(new Float32Array(sources[name]?.() ?? []));
        frame = requestAnimationFrame(draw);
      };
      frame = requestAnimationFrame(draw);
      return () => cancelAnimationFrame(frame);
    },
  };
})({
  plugin: "Preview",
  hasPresets: true,
  kept: [],
  telemetry: "",
  presets: [
    ["Warm start", "Basics", 0.75, 0.2, 0.4, 0.3, null, null, 0.05, 0.3, 0.7, 0.3],
    ["Bright and hard", "Basics", 0.7, 0.8, 0.85, 0.6, null, null, 0, 0.2, 0.4, 0.15],
    ["Slow pad", "Soft", 0.65, 0.1, 0.3, 0.2, null, null, 0.7, 0.5, 0.8, 0.8],
  ],
  params: [
    { id: "gain", name: "Gain", kind: "float", unit: "dB", min: -24, max: 6, decimals: 1, defaultValue: 0.75 },
    { id: "drive", name: "Drive", kind: "float", unit: "%", min: 0, max: 100, defaultValue: 0.2 },
    { id: "cutoff", name: "Cutoff", kind: "float", unit: "%", min: 0, max: 100, defaultValue: 0.4 },
    { id: "resonance", name: "Resonance", kind: "float", unit: "%", min: 0, max: 100, defaultValue: 0.3 },
    { id: "bypass", name: "Bypass", kind: "bool", unit: "", min: 0, max: 1, steps: 1, bypass: true, defaultValue: 0 },
    { id: "shape", name: "Shape", kind: "choice", choices: ["Sine", "Saw", "Square"], unit: "", min: 0, max: 2, steps: 2, defaultValue: 0.5 },
    { id: "attack", name: "Attack", kind: "float", unit: "ms", min: 0, max: 2000, defaultValue: 0.05 },
    { id: "decay", name: "Decay", kind: "float", unit: "ms", min: 0, max: 2000, defaultValue: 0.3 },
    { id: "sustain", name: "Sustain", kind: "float", unit: "%", min: 0, max: 100, defaultValue: 0.7 },
    { id: "release", name: "Release", kind: "float", unit: "ms", min: 0, max: 2000, defaultValue: 0.3 },
  ].map((info) => ({ group: "", choices: [], steps: 0, bypass: false, ...info })),
});
