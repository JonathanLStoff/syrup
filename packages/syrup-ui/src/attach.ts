/**
 * Connects a plain `<input type="range">`, `<input type="checkbox">` or `<select>` to a parameter.
 * Returns a function that disconnects it.
 */
export function attach(control: HTMLInputElement | HTMLSelectElement, id: string): () => void {
  const param = window.syrup?.param(id);
  if (!param) throw new Error(`No parameter has the id "${id}", or this page is not in a plugin.`);
  const end = new AbortController();
  const listen = (name: string, run: () => void) =>
    control.addEventListener(name, run, { signal: end.signal });
  control.addEventListener(
    "contextmenu",
    (event) => {
      event.preventDefault();
      window.syrup?.menu(id, (event as MouseEvent).clientX, (event as MouseEvent).clientY);
    },
    { signal: end.signal },
  );
  let show: () => void;

  if (control instanceof HTMLSelectElement) {
    if (!control.options.length) param.choices.forEach((choice) => control.add(new Option(choice)));
    show = () => (control.selectedIndex = Math.round(param.value * param.steps));
    listen("change", () => param.set(control.selectedIndex / Math.max(1, param.steps)));
  } else if (control.type === "checkbox") {
    show = () => (control.checked = param.value >= 0.5);
    listen("change", () => param.set(control.checked ? 1 : 0));
  } else {
    control.min = "0";
    control.max = "1";
    control.step = param.steps ? String(1 / param.steps) : "any";
    let isHeld = false;
    const release = () => {
      if (isHeld) param.end();
      isHeld = false;
    };
    show = () => {
      if (!isHeld) control.value = String(param.value);
      control.setAttribute("aria-valuetext", param.text);
    };
    listen("pointerdown", () => {
      isHeld = true;
      param.begin();
    });
    listen("input", () => param.set(control.valueAsNumber));
    for (const name of ["pointerup", "pointercancel", "blur"]) listen(name, release);
    listen("dblclick", () => param.reset());
    end.signal.addEventListener("abort", release);
  }
  if (!control.hasAttribute("aria-label") && !control.labels?.length) {
    control.setAttribute("aria-label", param.name);
  }
  show();
  const stop = param.subscribe(show);
  return () => {
    stop();
    end.abort();
  };
}
