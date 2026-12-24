CARGO ?= cargo

ifndef PYTHON
ifeq ($(OS),Windows_NT)
PYTHON := $(if $(shell py -3 -c "print(1)" 2>NUL),py -3,python)
else
PYTHON := $(shell command -v python3 2>/dev/null || command -v python 2>/dev/null || echo python3)
endif
endif

BOARD_HOST ?= 127.0.0.1
BOARD_PORT ?= 7878

.DEFAULT_GOAL := help

.PHONY: help check lint fmt build build-release clean board board-html

help:
	@echo "SYRUP targets:"
	@echo "  make check          cargo check across the workspace"
	@echo "  make lint           cargo clippy (warnings as errors)"
	@echo "  make fmt            cargo fmt across the workspace"
	@echo "  make build          cargo build (debug)"
	@echo "  make build-release  cargo build --release"
	@echo "  make clean          cargo clean"
	@echo "  make board          live studio Kanban board + /questions deck (BOARD_HOST=, BOARD_PORT=, NO_BROWSER=1)"
	@echo "  make board-html     static HTML board snapshot"

check:
	$(CARGO) check --workspace --all-targets

lint:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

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
