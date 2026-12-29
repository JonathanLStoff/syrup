import { useEffect, useRef } from "react";
import { useParam } from "./react";

function Slider({ id }: { id: string }) {
  const param = useParam(id);
  return (
    <label className="slider">
      <span>{param.name}</span>
      <input
        type="range"
        min={0}
        max={1}
        step="any"
        value={param.value}
        aria-valuetext={param.text}
        onPointerDown={param.begin}
        onChange={(event) => param.set(event.target.valueAsNumber)}
        onPointerUp={param.end}
        onDoubleClick={param.reset}
      />
      <output>{param.text}</output>
    </label>
  );
}

function Toggle({ id }: { id: string }) {
  const param = useParam(id);
  const isOn = param.value >= 0.5;
  return (
    <button type="button" aria-pressed={isOn} onClick={() => param.set(isOn ? 0 : 1)}>
      {param.name}
    </button>
  );
}

function Meter({ source }: { source: string }) {
  const bars = useRef<HTMLDivElement>(null);
  useEffect(
    () =>
      window.syrup?.telemetry(source, (levels) => {
        levels.forEach((level, channel) => {
          const bar = bars.current?.children[channel] as HTMLElement | undefined;
          bar?.style.setProperty("scale", `${Math.max(0, Math.min(1, 1 + level / 60))} 1`);
        });
      }),
    [source],
  );
  return (
    <div className="meter" ref={bars} role="img" aria-label="Output level">
      <div />
      <div />
    </div>
  );
}

export function App() {
  return (
    <main>
      <h1>{window.syrup?.plugin}</h1>
      <Slider id="gain" />
      <Meter source="output" />
      <Toggle id="bypass" />
    </main>
  );
}
