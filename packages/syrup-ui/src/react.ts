import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { Json, Param, Presets } from "./syrup";

export type { Json, Param, PresetEntry, PresetInfo, Presets, Syrup } from "./syrup";

function findParam(id: string): Param {
  const param = window.syrup?.param(id);
  if (!param) throw new Error(`No parameter has the id "${id}", or this page is not in a plugin.`);
  return param;
}

/** The parameter `id`. The component renders again whenever its value changes. */
export function useParam(id: string): Param {
  const param = findParam(id);
  const subscribe = useCallback((changed: () => void) => param.subscribe(changed), [param]);
  const shown = useSyncExternalStore(subscribe, () => `${param.value} ${param.text}`);
  return useMemo(() => ({ ...param }), [param, shown]);
}

/** The plugin's presets. The component renders again whenever they change. */
export function usePresets(): Presets {
  const presets = window.syrup?.presets;
  if (!presets) throw new Error("This plugin has no presets, or this page is not in a plugin.");
  const [shown, show] = useState({ presets });
  useEffect(() => presets.subscribe(() => show({ presets })), [presets]);
  return useMemo(() => ({ ...presets }), [presets, shown]);
}

/** Like `useState`, but the value is still there when the user closes and reopens the window. */
export function useKept<T extends Json>(name: string, initial: T): [T, (value: T) => void] {
  const [value, setValue] = useState(() => (window.syrup?.kept(name, initial) ?? initial) as T);
  const keep = useCallback(
    (next: T) => {
      setValue(next);
      window.syrup?.keep(name, next);
    },
    [name],
  );
  return [value, keep];
}

/** Calls `listen` with everything the plugin emits under `name`. */
export function useSyrupEvent(name: string, listen: (data: Json) => void) {
  const latest = useRef(listen);
  useEffect(() => {
    latest.current = listen;
  });
  useEffect(() => window.syrup?.on(name, (data) => latest.current(data)), [name]);
}
