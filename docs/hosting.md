# Host Plugins

How a SYRUP app finds, opens and plays other people's plugins. Turn on the formats you want:

```toml
syrup = { version = "0.1", features = ["hosting-vst3", "hosting-clap", "hosting-lv2"] }
```

VST3, CLAP and LV2 work on Windows and Linux, for ARM64 and x86-64. The macOS code compiles but has
not run on a Mac. A program can only open plugins built for its own processor type.

## Find plugins

```rust
use syrup::processors::hosting::AudioPluginFormatManager;
use syrup::processors::scanning::{PluginScanner, run_scan_worker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_scan_worker();

    let mut scanner = PluginScanner::new(AudioPluginFormatManager::new(), "plugins.json".into());
    scanner.scan(|file| println!("{}", file.display()))?;
    for plugin in scanner.plugins() {
        println!("{} by {}", plugin.name, plugin.vendor);
    }
    for (file, problem) in scanner.problems() {
        println!("{}: {problem:?}", file.display());
    }
    Ok(())
}
```

- LV2 plugins describe themselves in text files, so listing them runs none of their code.
- `run_scan_worker()` must be the first line of `main`. Each plugin is scanned in a second copy of
  your program, so a plugin that crashes cannot take your program with it.
- A plugin that is still busy after 30 seconds is stopped.
- The list is kept in the file you name. Later scans open only plugins that are new or changed.
- A plugin that failed stays out until it changes, or until you call `retry`.
- Where a program may not start another one, use `.isolation(Isolation::None)`. A plugin that
  crashes then ends your program too, and is left out of the next scan.

## Open and play one

```rust
let (mut instance, processor) = manager.open(plugin)?;
```

You get two halves:

| Half | Where it lives | What it does |
| --- | --- | --- |
| `AudioPluginInstance` | Main thread | Parameters, saved state, the editor window |
| `HostedProcessor` | Audio thread | Sound and notes. It is an `AudioProcessor`, so it goes into an `AudioProcessorGraph` like your own processors |

- Call `instance.poll()` about 30 times a second on the main thread. It carries out what the plugin
  asks for and tells you what changed.
- `instance.open_editor_in(window, scale, resize)` puts the plugin's own interface into your window.
- `instance.save()` and `instance.load(&state)` keep its settings.
- `processor.set_value(frame, id, value)` automates a parameter at an exact sample.
- Values run from 0 to 1. `instance.to_text(id, value)` gives the plugin's own wording.
