const isPhone = window.matchMedia("(max-width: 500px)").matches;

export function App() {
  return (
    <main>
      <header>
        <h1>{window.syrup?.plugin}</h1>
        <syrup-meter source="output" />
      </header>
      <div className="controls">
        <syrup-select param="shape" />
        <syrup-adsr
          label="Envelope"
          attack="attack"
          decay="decay"
          sustain="sustain"
          release="release"
        />
        <syrup-knob param="volume" />
      </div>
      <syrup-keyboard low={48} high={isPhone ? 64 : 84} />
    </main>
  );
}
