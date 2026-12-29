CARGO ?= cargo

ifndef PYTHON
ifeq ($(OS),Windows_NT)
PYTHON := $(if $(shell py -3 -c "print(1)"),py -3,python)
else
PYTHON := $(shell command -v python3 2>/dev/null || command -v python 2>/dev/null || echo python3)
endif
endif

BOARD_HOST ?= 127.0.0.1
BOARD_PORT ?= 7878

PLATFORMS ?= x86_64-pc-windows-msvc aarch64-pc-windows-msvc i686-pc-windows-msvc \
	x86_64-apple-darwin aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios \
	x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
	aarch64-linux-android x86_64-linux-android armv7-linux-androideabi i686-linux-android

# The example plugins to build. PLUGIN=compressor builds one.
PLUGIN ?= $(notdir $(wildcard examples/plugins/*))
# More options for `cargo syrup bundle`, such as --debug, --install or --target <target>.
FLAGS ?=
comma := ,

# What `make fuzz` runs, and for how long.
TARGET ?= $(basename $(notdir $(wildcard fuzz/fuzz_targets/*.rs)))
SECONDS_EACH ?= 60

# Crates with native windows. They need Rust 1.96, and baseview does not compile on 32-bit Windows.
NATIVE := syrup-graphics syrup-gui-basics syrup-audio-processors \
	example-limiter-gate example-phaser example-spectrum-loudness-meter example-waveshaper-crusher

.DEFAULT_GOAL := help

.PHONY: help check check-new check-oldest-rust check-dependencies fuzz sbom lint fmt build build-release clean board board-html decisions check-platforms check-formats \
	examples build-au build-auv3 build-clap build-lv2 build-vst3 build-aax build-standalone build-formats-tier1 \
	build-windows build-macos build-ios build-linux validate-plugins docs docs-serve

help:
	@echo "SYRUP targets:"
	@echo "  make check          cargo check across the workspace"
	@echo "  make check-oldest-rust  the same without the crates that need a newer compiler"
	@echo "  make lint           cargo clippy (warnings as errors)"
	@echo "  make check-dependencies  known security problems and licences of all dependencies (needs cargo-deny)"
	@echo "  make fuzz           feeds random data to every file reader (needs nightly Rust and cargo-fuzz)"
	@echo "                      TARGET=<name> picks one, and SECONDS_EACH=60 sets the time"
	@echo "  make sbom           lists what SYRUP contains, into target/sbom (needs cargo-cyclonedx)"
	@echo "  make check-new      creates a project of every kind with cargo syrup new, and builds it (needs Node.js)"
	@echo "  make check-platforms  clippy for ARM64 and x86 on every platform (PLATFORMS=\"<targets>\")"
	@echo "  make check-formats  clippy with each plugin format on its own"
	@echo "  make examples       every example plugin as CLAP, LV2, VST3 and an app"
	@echo "  make build-<format> the example plugins as au, clap, lv2, vst3, aax or standalone"
	@echo "  make build-<system> the example plugins for every processor of windows, macos or linux"
	@echo "  make validate-plugins  check the example plugins with clap-validator, pluginval and auval"
	@echo "                      PLUGIN=<name> builds one, and FLAGS=\"--debug --install\" passes options on"
	@echo "  make fmt            cargo fmt across the workspace"
	@echo "  make build          cargo build (debug)"
	@echo "  make build-release  cargo build --release"
	@echo "  make clean          cargo clean"
	@echo "  make board          live studio Kanban board + /questions deck (BOARD_HOST=, BOARD_PORT=, NO_BROWSER=1)"
	@echo "  make board-html     static HTML board snapshot"
	@echo "  make docs           the website and the documentation, into website/dist"
	@echo "  make docs-serve     the same, live at http://localhost:4321/syrup/"
	@echo "  make decisions      apply new answers from DECISIONS.md and rebuild it"

check:
	$(CARGO) check --all-targets

SYRUP := $(CARGO) run --quiet --package syrup-cli -- syrup
define bundle
	$(foreach plugin,$(PLUGIN),$(SYRUP) bundle --package example-$(plugin) $(1) $(FLAGS) && ) echo Done
endef

validate-plugins:
	$(foreach plugin,$(PLUGIN),$(SYRUP) validate --package example-$(plugin) $(FLAGS) && ) echo Done

examples build-formats-tier1:
	$(call bundle,--format clap$(comma)lv2$(comma)vst3$(comma)standalone)

build-au build-clap build-lv2 build-vst3 build-standalone: build-%:
	$(call bundle,--format $*)

build-aax:
	$(if $(SYRUP_AAX_SDK_PATH),,$(error build-aax needs the AAX SDK: set SYRUP_AAX_SDK_PATH to its folder, as docs/aax-eden-guide.md shows))
	$(call bundle,--format aax --features aax)

build-windows:
	$(call bundle,--target x86_64-pc-windows-msvc$(comma)aarch64-pc-windows-msvc$(comma)i686-pc-windows-msvc$(comma)arm64ec-pc-windows-msvc)

build-macos:
	$(call bundle,--target aarch64-apple-darwin$(comma)x86_64-apple-darwin)

build-ios:
	$(call bundle,--target aarch64-apple-ios$(comma)aarch64-apple-ios-sim)

build-linux:
	$(call bundle,--target $(if $(filter aarch64,$(shell uname -m)),aarch64,x86_64)-unknown-linux-gnu)

check-oldest-rust:
	$(CARGO) check --workspace $(addprefix --exclude ,syrup-audio-formats syrup-audio-devices syrup-audio-utils syrup-box2d syrup-cryptography syrup-javascript example-reverb $(NATIVE)) --all-targets

check-dependencies:
	$(CARGO) deny check

fuzz:
	$(CARGO) run --quiet --manifest-path fuzz/Cargo.toml --bin seeds
	$(foreach target,$(TARGET),$(CARGO) +nightly fuzz run $(target) -- -max_total_time=$(SECONDS_EACH) -timeout=10 -rss_limit_mb=2048 && ) echo Done

sbom:
	$(CARGO) cyclonedx --quiet --manifest-path crates/syrup/Cargo.toml --all-features --format json --spec-version 1.5 --override-filename syrup-sbom
	$(PYTHON) -c "import pathlib; o = pathlib.Path('target/sbom'); o.mkdir(parents=True, exist_ok=True); [p.replace(o / (p.parent.name + '.cdx.json')) for p in pathlib.Path('.').glob('*/**/syrup-sbom.json') if 'target' not in p.parts]"

lint:
	$(CARGO) clippy --workspace --exclude syrup-audio-devices $(if $(SYRUP_AAX_SDK_PATH),,--exclude "example-*") --all-features --all-targets -- -D warnings
	$(if $(SYRUP_AAX_SDK_PATH),,$(CARGO) clippy --package "example-*" --features standalone --all-targets -- -D warnings)
	$(CARGO) clippy --package syrup-audio-devices --features jack,winrt-midi --all-targets -- -D warnings
	$(CARGO) clippy --manifest-path crates/tauri-plugin-syrup/Cargo.toml --workspace -- -D warnings

check-formats: $(addprefix check-format-,au clap lv2 vst3 standalone)

check-format-%:
	$(CARGO) clippy --package syrup --no-default-features --features $* -- -D warnings

check-new: check-new-effect-react check-new-effect-none check-new-instrument-react check-new-instrument-none

check-new-%: export CARGO_TARGET_DIR := $(CURDIR)/target
check-new-%:
	$(PYTHON) -c "import shutil; shutil.rmtree('target/new/$*', ignore_errors=True)"
	$(SYRUP) new target/new/$* --kind $(word 1,$(subst -, ,$*)) --ui $(word 2,$(subst -, ,$*)) --syrup-path .
	cd target/new/$* && "$(CURDIR)/target/debug/cargo-syrup" syrup bundle --debug
	cd target/new/$* && $(CARGO) clippy --features standalone -- -D warnings

check-platforms: $(addprefix check-platform-,$(PLATFORMS))

check-platform-%:
	$(CARGO) clippy $(if $(findstring linux,$*),--package syrup,--workspace $(if $(findstring i686,$*),$(addprefix --exclude ,$(NATIVE)))) --target $* -- -D warnings
	$(CARGO) clippy --package syrup-audio-plugin-client --no-default-features --features app --target $* -- -D warnings

fmt:
	$(CARGO) fmt --all

build:
	$(CARGO) build --workspace

build-release:
	$(CARGO) build --workspace --release

clean:
	$(CARGO) clean

board:
	$(PYTHON) scripts/issues/board.py serve --host $(BOARD_HOST) --port $(BOARD_PORT)

board-html:
	$(PYTHON) scripts/issues/board.py html

website/node_modules: website/package-lock.json
	cd website && npm ci --no-audit --no-fund

docs: website/node_modules
	cd website && npm run build

docs-serve: website/node_modules
	cd website && npm run dev

decisions:
	$(PYTHON) scripts/issues/decisions.py
