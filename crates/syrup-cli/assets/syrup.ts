export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/** One plugin parameter. `value` and `defaultValue` run from 0 to 1. */
export interface Param {
  readonly id: string;
  readonly name: string;
  readonly group: string;
  readonly unit: string;
  readonly kind: "float" | "int" | "bool" | "choice";
  readonly choices: readonly string[];
  readonly min: number;
  readonly max: number;
  /** The number of steps between `min` and `max`, or 0 when the value moves freely. */
  readonly steps: number;
  readonly bypass: boolean;
  readonly defaultValue: number;
  readonly value: number;
  /** The value as the plugin writes it, with its unit. */
  readonly text: string;
  /** Call this before the first `set` of a drag, so the host records one gesture. */
  begin(): void;
  set(value: number): void;
  setText(text: string): void;
  reset(): void;
  end(): void;
  /** Calls `watch` after each change and returns a function that stops it. */
  subscribe(watch: (param: Param) => void): () => void;
}

export interface PresetInfo {
  name: string;
  author?: string;
  category?: string;
  tags?: string[];
}

export interface PresetEntry extends Required<PresetInfo> {
  readonly id: string;
  /** Factory presets cannot be deleted or replaced. */
  readonly factory: boolean;
  readonly favorite: boolean;
}

/** The plugin's presets. Commands answer through `subscribe`. */
export interface Presets {
  readonly list: readonly PresetEntry[];
  /** The id of the preset in use. */
  readonly current: string | null;
  /** Whether the sound differs from the preset in use. */
  readonly changed: boolean;
  /** The side of the A/B comparison in use. */
  readonly slot: "A" | "B";
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  /** Why the last command failed. */
  readonly error: string | null;
  load(id: string): void;
  /** Loads the preset a number of places after or before the one in use. */
  step(count: number): void;
  /** Saves the current sound. With `replace`, it overwrites a preset of the same name. */
  save(info: PresetInfo, replace?: boolean): void;
  delete(id: string): void;
  setFavorite(id: string, isFavorite: boolean): void;
  /** Takes back the last preset load. */
  undo(): void;
  redo(): void;
  switchSlot(): void;
  copyToOtherSlot(): void;
  subscribe(watch: (presets: Presets) => void): () => void;
}

/** The connection from a page to the plugin that shows it. */
export interface Syrup {
  readonly plugin: string;
  readonly params: readonly Param[];
  /** Missing when the plugin has no preset manager. */
  readonly presets?: Presets;
  param(id: string): Param | undefined;
  /** Sends data to the plugin's `on_message`. */
  send(name: string, data?: Json): void;
  /** Receives what the plugin emits and returns a function that stops it. */
  on(name: string, listen: (data: Json) => void): () => void;
  /**
   * Reads live numbers that the plugin offers under `name`, once per frame.
   * The array is only valid during the call.
   */
  telemetry(name: string, read: (values: Float32Array) => void): () => void;
  resize(width: number, height: number): void;
  /**
   * Keeps a value, such as the open tab, for when the user closes and reopens the window. It stays
   * until the plugin is removed from the project or the project is closed.
   */
  keep(name: string, value: Json): void;
  /** The value from `keep`, or `fallback` if there is none. */
  kept(name: string, fallback?: Json): Json;
  /**
   * Plays a MIDI note on the plugin. `velocity` runs from 0 to 1, and 0 ends the note.
   * `channel` runs from 0 to 15.
   */
  note(key: number, velocity: number, channel?: number): void;
  /**
   * Opens the host's menu for a parameter, with entries such as automation and MIDI learn, or for
   * the whole plugin when `id` is null. The position is that of a mouse event (`clientX` and
   * `clientY`). Nothing happens in hosts that have no such menu.
   */
  menu(id: string | null, x: number, y: number): void;
}

declare global {
  interface Window {
    /** Missing when the page is open in a normal browser. */
    syrup?: Syrup;
  }
}
