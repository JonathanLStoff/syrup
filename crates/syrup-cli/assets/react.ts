import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { DetailedHTMLProps, HTMLAttributes } from "react";
import type { Json, Param, Presets } from "./syrup";

export type { Json, Param, PresetEntry, PresetInfo, Presets, Syrup } from "./syrup";

type Control<Attributes> = DetailedHTMLProps<HTMLAttributes<HTMLElement>, HTMLElement> & Attributes;

/** The controls that SYRUP puts into every plugin window. */
declare module "react" {
  namespace JSX {
    interface IntrinsicElements {
      "syrup-knob": Control<{ param: string; label?: string }>;
      "syrup-slider": Control<{ param: string; label?: string; vertical?: boolean }>;
      "syrup-toggle": Control<{ param: string; label?: string }>;
      "syrup-select": Control<{ param: string; label?: string }>;
      "syrup-xy-pad": Control<{ x: string; y: string; label?: string }>;
      "syrup-adsr": Control<{
        attack: string;
        decay: string;
        sustain: string;
        release: string;
        label?: string;
      }>;
      "syrup-keyboard": Control<{
        low?: number | string;
        high?: number | string;
        channel?: number | string;
        label?: string;
      }>;
      "syrup-preset-bar": Control<object>;
      "syrup-meter": Control<{ source: string }>;
      "syrup-scope": Control<{ source: string }>;
      "syrup-spectrum": Control<{ source: string }>;
    }
  }
}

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
