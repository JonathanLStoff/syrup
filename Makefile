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

# Crates with native windows. They need Rust 1.96, and baseview does not compile on 32-bit Windows.
NATIVE := syrup-graphics syrup-gui-basics syrup-audio-processors \
	example-limiter-gate example-phaser example-spectrum-loudness-meter example-waveshaper-crusher

.DEFAULT_GOAL := help

.PHONY: help check check-oldest-rust lint fmt build build-release clean board board-html decisions check-platforms \
	examples build-clap build-lv2 build-vst3 build-aax build-standalone build-formats-tier1 \
	build-windows build-macos build-linux validate-plugins docs docs-serve

help:
	@echo "SYRUP targets:"
	@echo "  make check          cargo check across the workspace"
	@echo "  make check-oldest-rust  the same without the crates that need a newer compiler"
	@echo "  make lint           cargo clippy (warnings as errors)"
	@echo "  make check-platforms  clippy for ARM64 and x86 on every platform (PLATFORMS=\"<targets>\")"
	@echo "  make examples       every example plugin as CLAP, LV2, VST3 and an app"
	@echo "  make build-<format> the example plugins as clap, lv2, vst3, aax or standalone"
	@echo "  make build-<system> the example plugins for every processor of windows, macos or linux"
	@echo "  make validate-plugins  check the example plugins with clap-validator and pluginval"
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

build-clap build-lv2 build-vst3 build-standalone: build-%:
	$(call bundle,--format $*)

build-aax:
	$(if $(SYRUP_AAX_SDK_PATH),,$(error build-aax needs the AAX SDK: set SYRUP_AAX_SDK_PATH to its folder, as docs/aax-eden-guide.md shows))
	$(call bundle,--format aax --features aax)

build-windows:
	$(call bundle,--target x86_64-pc-windows-msvc$(comma)aarch64-pc-windows-msvc$(comma)i686-pc-windows-msvc$(comma)arm64ec-pc-windows-msvc)

build-macos:
	$(call bundle,--target aarch64-apple-darwin$(comma)x86_64-apple-darwin)

build-linux:
	$(call bundle,--target $(if $(filter aarch64,$(shell uname -m)),aarch64,x86_64)-unknown-linux-gnu)

check-oldest-rust:
	$(CARGO) check --workspace $(addprefix --exclude ,syrup-audio-formats syrup-audio-devices syrup-audio-utils example-reverb $(NATIVE)) --all-targets

lint:
	$(CARGO) clippy --workspace --exclude syrup-audio-devices $(if $(SYRUP_AAX_SDK_PATH),,--exclude "example-*") --all-features --all-targets -- -D warnings
	$(if $(SYRUP_AAX_SDK_PATH),,$(CARGO) clippy --package "example-*" --features standalone --all-targets -- -D warnings)
	$(CARGO) clippy --package syrup-audio-devices --features jack,winrt-midi --all-targets -- -D warnings
	$(CARGO) clippy --manifest-path crates/tauri-plugin-syrup/Cargo.toml --workspace -- -D warnings

check-platforms: $(addprefix check-platform-,$(PLATFORMS))

check-platform-%:
	$(CARGO) clippy $(if $(findstring linux,$*),--package syrup,--workspace $(if $(findstring i686,$*),$(addprefix --exclude ,$(NATIVE)))) --target $* -- -D warnings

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
