# {{name}}

{{window}}
A SYRUP plugin with a React window.
{{/window}}
{{plain}}
A SYRUP plugin. Its window is made from its parameters.
{{/plain}}

## Try it in your DAW

    cargo syrup bundle --install

## Try it without a DAW

    cargo run --features standalone

`cargo syrup bundle --format standalone` packages it as an app.
{{instrument}}
Play it with a MIDI keyboard or with the keys in its window.
{{/instrument}}
{{window}}

## Change the window while it is open

1. Start the web server: `cd ui`, `npm install`, `npm run dev`
2. In another terminal, build the plugin: `cargo syrup bundle --debug --install`
3. Open the plugin in your DAW and edit `ui/src/App.tsx`
{{/window}}

## Change it

| What | Where |
| --- | --- |
| Parameters, which are also what a DAW can automate | `Controls` in `src/lib.rs` |
{{effect}}
| Sound | `process` in `src/lib.rs` |
{{/effect}}
{{instrument}}
| Sound of one note | `Tone` in `src/lib.rs` |
| Sound of all notes together | `process` in `src/lib.rs` |
{{/instrument}}
{{window}}
| Window | `ui/src/App.tsx`, and `ui/src/style.css` for its colors |
{{/window}}

SYRUP does the rest: plugin formats, saved projects, automation and packaging.
