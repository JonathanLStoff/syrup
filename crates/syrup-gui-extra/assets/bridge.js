(() => {
  if ((window.top !== window && !window.name.startsWith("syrup:")) || window.syrup) return;
  const start = __SYRUP_START__;
  const send = __SYRUP_POST__;
  const post = (...message) => send(JSON.stringify(message));
  const byId = new Map();
  const listeners = new Map();
  const kept = new Map(start.kept);

  const params = start.params.map((info, index) => {
    const [, value, text] = start.values[index];
    const watchers = new Set();
    let held = false;
    const param = {
      ...info,
      value,
      text,
      begin() {
        held = true;
        post("begin", index);
      },
      set(next) {
        if (!Number.isFinite(next)) return;
        param.value = Math.min(1, Math.max(0, next));
        post("set", index, param.value);
        watchers.forEach((watch) => watch(param));
      },
      setText(next) {
        post("text", index, String(next));
      },
      reset() {
        param.set(param.defaultValue);
      },
      end() {
        held = false;
        post("end", index);
      },
      subscribe(watch) {
        watchers.add(watch);
        return () => watchers.delete(watch);
      },
      receive(next, nextText) {
        if (!held || param.steps) param.value = next;
        param.text = nextText;
        watchers.forEach((watch) => watch(param));
      },
    };
    byId.set(info.id, param);
    return param;
  });

  const readers = new Map();
  let isReading = false;
  const readFrame = async () => {
    const indexes = [...readers.keys()];
    if (!indexes.length) {
      isReading = false;
      return;
    }
    try {
      const response = await fetch(`${start.telemetry}?${indexes}`);
      const buffer = await response.arrayBuffer();
      let offset = 0;
      for (const index of indexes) {
        const length = new DataView(buffer).getUint32(offset, true);
        const values = new Float32Array(buffer, offset + 4, length);
        offset += 4 + length * 4;
        readers.get(index)?.forEach((read) => read(values));
      }
    } finally {
      requestAnimationFrame(readFrame);
    }
  };

  const presetWatchers = new Set();
  const preset = (...command) => post("preset", ...command);
  const presets = {
    list: [],
    current: null,
    changed: false,
    slot: "A",
    canUndo: false,
    canRedo: false,
    error: null,
    load: (id) => preset("load", id),
    step: (count) => preset("step", count),
    save: (info, replace = false) => preset("save", info, replace),
    delete: (id) => preset("delete", id),
    setFavorite: (id, isFavorite) => preset("favorite", id, isFavorite),
    undo: () => preset("undo"),
    redo: () => preset("redo"),
    switchSlot: () => preset("switch"),
    copyToOtherSlot: () => preset("copy"),
    subscribe(watch) {
      presetWatchers.add(watch);
      return () => presetWatchers.delete(watch);
    },
  };
  listeners.set(
    "syrup:presets",
    new Set([
      (state) => {
        Object.assign(presets, state);
        presetWatchers.forEach((watch) => watch(presets));
      },
    ]),
  );

  window.syrup = {
    presets: start.hasPresets ? presets : undefined,
    telemetry(name, read) {
      const index = start.sources.indexOf(name);
      if (index < 0) return () => {};
      if (!readers.has(index)) readers.set(index, new Set());
      readers.get(index).add(read);
      if (!isReading) {
        isReading = true;
        requestAnimationFrame(readFrame);
      }
      return () => {
        const all = readers.get(index);
        all?.delete(read);
        if (all && !all.size) readers.delete(index);
      };
    },
    plugin: start.plugin,
    params,
    param: (id) => byId.get(id),
    send: (name, data = null) => post("send", name, data),
    on(name, listen) {
      if (!listeners.has(name)) listeners.set(name, new Set());
      listeners.get(name).add(listen);
      return () => listeners.get(name).delete(listen);
    },
    kept: (name, fallback = null) => (kept.has(name) ? kept.get(name) : fallback),
    keep(name, value) {
      kept.set(name, value);
      post("keep", name, value);
    },
    note: (key, velocity, channel = 0) => post("note", channel, key, velocity),
    resize: (width, height) => post("size", Math.round(width), Math.round(height)),
    menu(id, x, y) {
      const index = params.findIndex((param) => param.id === id);
      post("menu", index < 0 ? null : index, Math.max(0, Math.round(x)), Math.max(0, Math.round(y)));
    },
    receive([values, events]) {
      for (const [index, value, text] of values) params[index].receive(value, text);
      for (const [name, data] of events) {
        listeners.get(name)?.forEach((listen) => listen(data));
      }
    },
  };

  const takesText = () => {
    let active = document.activeElement;
    while (active?.shadowRoot?.activeElement) active = active.shadowRoot.activeElement;
    return active?.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(active?.tagName ?? "");
  };
  window.addEventListener("pointerup", () => setTimeout(() => takesText() || post("focus")));

  window.addEventListener("DOMContentLoaded", () => post("load"));
})();
