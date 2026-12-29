# {{name}}

A SYRUP plugin with a React window.

## Try it in your DAW

    cargo syrup bundle --install

## Try it without a DAW

    cargo run --features standalone

`cargo syrup bundle --format standalone` packages it as an app.

## Change the window while it is open

1. Start the web server: `cd ui`, `npm install`, `npm run dev`
2. In another terminal, build the plugin: `cargo syrup bundle --debug --install`
3. Open the plugin in your DAW and edit `ui/src/App.tsx`

## Where things are

- `src/lib.rs`: parameters and sound
- `src/main.rs`: the app that runs without a DAW
- `ui/src/App.tsx`: the window
