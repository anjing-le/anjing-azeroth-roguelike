.DEFAULT_GOAL := help
SHELL := /bin/bash

WASM := web/dist/wenilla_bg.wasm

.PHONY: help build start native macos-app macos-release check-data fetch-data toolchain wasm clean

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

check-data: ## Check the local client for the browser host
	./scripts/fetch-data.sh

# Backward compatible target. Client data is always supplied locally.
fetch-data: check-data

toolchain: ## Install the wasm toolchain (wasi-sdk, wasm-bindgen, binaryen)
	./scripts/web-setup.sh

wasm: ## Build the browser client into web/dist/
	./scripts/web-build.sh

build: check-data toolchain wasm ## Check data, install the toolchain and build the web client

start: ## Serve the game at http://127.0.0.1:8090 (run `make build` first)
	@test -f $(WASM) || { echo "  not built yet — run: make build"; exit 1; }
	@data=$$(./scripts/fetch-data.sh --path) && cargo run --release -p wenilla-host -- --www web/dist --data "$$data"

native: ## Build and run the game with the native first-launch guide
	cargo run --release -p warcraft-survivors

macos-app: ## Build a standalone macOS app without client files
	./scripts/build-macos-app.sh

macos-release: ## Make a local app-only ZIP and SHA-256 checksum in target/releases/
	./scripts/build-macos-app.sh --zip

clean: ## Remove generated web output only
	rm -rf web/dist

.PHONY: windows-release
windows-release: ## Build the Windows x64 ZIP and SHA-256 checksum in target/releases/
	pwsh -NoProfile -File ./scripts/build-windows.ps1
