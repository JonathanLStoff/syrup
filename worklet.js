// Runs the Rust demo (syrup-dsp, compiled to WebAssembly) on the audio thread.
const STEP = 0.18; // seconds between notes
const CHORDS = [
  [36, 48, 55, 58, 63, 67],
  [32, 44, 51, 55, 60, 63],
  [39, 51, 55, 58, 62, 67],
  [34, 46, 53, 58, 62, 65],
];
const ORDER = [0, 2, 3, 4, 5, 4, 3, 2];

class SyrupDemo extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.rust = new WebAssembly.Instance(new WebAssembly.Module(processorOptions.bytes), {}).exports;
    this.rust.start(sampleRate);
    this.frames = 0;
    this.step = -1;
    this.sounding = [];
    this.playing = false;
    this.heard = new Float32Array(1024);
    this.clean = new Float32Array(1024);
    this.at = 0;
    this.port.onmessage = ({ data }) => {
      if (data.set) this.rust.set(...data.set);
      if (data.note) {
        if (data.note[1] && this.playing) {
          this.playing = false;
          this.quiet();
        }
        this.rust.note(...data.note);
      }
      if (data.play !== undefined) {
        this.playing = data.play;
        if (!data.play) this.quiet();
        else [this.frames, this.step] = [0, -1];
      }
    };
  }

  quiet() {
    for (const note of this.sounding) this.rust.note(note, 0);
    this.sounding = [];
  }

  advance() {
    const step = Math.floor(this.frames / (STEP * sampleRate));
    this.frames += 128;
    if (step === this.step) return;
    this.step = step;
    this.quiet();
    const chord = CHORDS[Math.floor(step / 16) % CHORDS.length];
    const beat = step % 8;
    this.sounding = beat === 0 ? [chord[0], chord[1]] : [chord[ORDER[beat]]];
    for (const note of this.sounding) this.rust.note(note, beat === 0 ? 0.95 : 0.6);
  }

  process(_inputs, [output]) {
    if (this.playing) this.advance();
    const made = this.rust.process();
    const memory = this.rust.memory.buffer;
    const heard = new Float32Array(memory, made, 128);
    for (const channel of output) channel.set(heard);
    this.heard.set(heard, this.at);
    this.clean.set(new Float32Array(memory, this.rust.clean(), 128), this.at);
    this.at += 128;
    if (this.at === 1024) {
      this.at = 0;
      this.port.postMessage({ heard: this.heard, clean: this.clean });
    }
    return true;
  }
}
registerProcessor("syrup-demo", SyrupDemo);
