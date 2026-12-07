export PATH := $(HOME)/.cargo/bin:$(PATH)

# Machine-local overrides (e.g., Silverblue/Toolbx flatpak-spawn wrappers) live in gitignored local.mk.
-include local.mk

PAK_NAME ?= Slotlike
APP_NAME := slotlike
SHIM_NAME := libslotlike_simple.so
TARGET_ARCH := aarch64-unknown-linux-gnu

PLATFORM ?= h700
PLATFORMS ?= h700 tg5040 tg5050
PUSH_SDCARD_PATH ?= /mnt/SDCARD

BUILD_DIR := $(CURDIR)/build
DIST_DIR := $(CURDIR)/dist
OUT_DIR ?= $(BUILD_DIR)/renders

CROSS_PREFIX := /opt/aarch64-nextui-linux-gnu/bin/aarch64-nextui-linux-gnu
CROSS_GCC := $(CROSS_PREFIX)-gcc
CROSS_STRIP := $(CROSS_PREFIX)-strip

IMAGE_h700 := ghcr.io/loveretro/h700-toolchain:latest
SDL2_LIB_h700 := /opt/nextui/lib

IMAGE_tg5040 := ghcr.io/loveretro/tg5040-toolchain:latest
SDL2_LIB_tg5040 := /opt/aarch64-nextui-linux-gnu/aarch64-nextui-linux-gnu/libc/usr/lib

IMAGE_tg5050 := ghcr.io/loveretro/tg5050-toolchain:latest
SDL2_LIB_tg5050 := /opt/aarch64-nextui-linux-gnu/aarch64-nextui-linux-gnu/libc/usr/lib

CONTAINER_RUNTIME ?= $(shell command -v podman 2>/dev/null || command -v docker 2>/dev/null)
CONTAINER_FLAGS ?= $(if $(findstring podman,$(CONTAINER_RUNTIME)),--security-opt label=disable,)
RUSTUP_HOME ?= $(HOME)/.rustup
CARGO_HOME ?= $(HOME)/.cargo
ADB ?= adb

.PHONY: all help fmt fmt-check clippy test-shim test check desktop preview \
	render-themes render-consoles render-samples rust-target build package \
	release bump-version push-only push deploy clean distclean \
	$(foreach p,$(PLATFORMS),build-$(p) push-$(p) $(p))

all: release

help:
	@echo "Slotlike targets:"
	@echo "  all / release    Build all platforms ($(PLATFORMS)) and package $(PAK_NAME).pak.zip"
	@echo "  check            Run fmt-check, clippy, cargo test, shim test, and script syntax checks"
	@echo "  test             Run cargo test, shim smoke test, and shell syntax checks"
	@echo "  fmt / fmt-check  Format or verify Rust formatting"
	@echo "  clippy           Run cargo clippy with -D warnings"
	@echo "  desktop          Build host release binary"
	@echo "  preview          Launch desktop UI preview (--preview)"
	@echo "  render-themes    Render theme screenshots to OUT_DIR/themes"
	@echo "  render-consoles  Render console deck screenshots to OUT_DIR/consoles"
	@echo "  render-samples   Render sample media PNGs to OUT_DIR/samples"
	@echo "  build            Cross-compile binary & shim for: $(PLATFORMS)"
	@echo "  build-<plat>     Cross-compile a single platform (h700, tg5040, tg5050)"
	@echo "  package          Stage and zip already-built binaries into dist/"
	@echo "  push             Build, package, and push to device via ADB (PLATFORM=$(PLATFORM))"
	@echo "  push-<plat>      Build, package, and push a specific platform"
	@echo "  push-only        Push existing dist package without rebuilding (PLATFORM=$(PLATFORM))"
	@echo "  clean / distclean Remove build/ and dist/ (distclean also runs cargo clean)"

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clippy:
	cargo clippy --all-targets -- -D warnings

test-shim:
	@mkdir -p "$(BUILD_DIR)/host"
	gcc -shared -fPIC -O2 -Wall -Wextra -Werror shim/simple_mode.c -o "$(BUILD_DIR)/host/$(SHIM_NAME)" -ldl
	python3 shim/test_simple_mode.py "$(BUILD_DIR)/host/$(SHIM_NAME)"

test:
	cargo test
	$(MAKE) test-shim
	sh -n launch.sh scripts/package-pak.sh

check: fmt-check clippy test

desktop:
	cargo build --release

preview: desktop
	./target/release/$(APP_NAME) --preview

render-themes: desktop
	./target/release/$(APP_NAME) --render-themes "$(OUT_DIR)/themes"

render-consoles: desktop
	./target/release/$(APP_NAME) --render-consoles "$(OUT_DIR)/consoles"

render-samples: desktop
	./target/release/$(APP_NAME) --render-samples "$(OUT_DIR)/samples"

rust-target:
	@if command -v rustup >/dev/null 2>&1 && ! rustup target list --installed | grep -qx "$(TARGET_ARCH)"; then \
		rustup target add "$(TARGET_ARCH)"; \
	fi

$(addprefix build-,$(PLATFORMS)): build-%: rust-target
	@test -n "$(IMAGE_$*)" || { echo "Error: unknown platform '$*' (expected one of: $(PLATFORMS))" >&2; exit 1; }
	@test -n "$(CONTAINER_RUNTIME)" || { echo "Error: neither podman nor docker found in PATH" >&2; exit 1; }
	@mkdir -p "$(BUILD_DIR)/bin/$*"
	$(CONTAINER_RUNTIME) run --rm $(CONTAINER_FLAGS) \
		-v "$(RUSTUP_HOME):/root/.rustup:ro" \
		-v "$(CARGO_HOME):/root/.cargo:rw" \
		-v "$(CURDIR):/workspace:rw" \
		-w /workspace \
		-e RUSTUP_HOME=/root/.rustup \
		-e CARGO_HOME=/root/.cargo \
		-e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$(CROSS_GCC) \
		-e SDL2_LIB_DIR=$(SDL2_LIB_$*) \
		-e SS_DEV_ID \
		-e SS_DEV_PASSWORD \
		$(IMAGE_$*) \
		sh -c 'set -e; export PATH="/root/.cargo/bin:$$PATH"; \
			cargo build --release --target $(TARGET_ARCH) --target-dir target/$*; \
			cp target/$*/$(TARGET_ARCH)/release/$(APP_NAME) /workspace/build/bin/$*/$(APP_NAME); \
			$(CROSS_GCC) -shared -fPIC -O2 -Wall -Wextra -Werror shim/simple_mode.c -o /workspace/build/bin/$*/$(SHIM_NAME) -ldl; \
			$(CROSS_STRIP) --strip-unneeded /workspace/build/bin/$*/$(APP_NAME) /workspace/build/bin/$*/$(SHIM_NAME); \
			chmod 0755 /workspace/build/bin/$*/$(APP_NAME) /workspace/build/bin/$*/$(SHIM_NAME)'

$(PLATFORMS): %: build-%

build: $(foreach p,$(PLATFORMS),build-$(p))

package:
	./scripts/package-pak.sh "$(PAK_NAME)" $(PLATFORMS)

release: build package

bump-version:
ifneq ($(strip $(RELEASE_VERSION)),)
	python3 scripts/bump-version.py "$(RELEASE_VERSION)"
	cargo metadata --format-version 1 >/dev/null 2>&1 || true
endif

push-only:
	@test -d "$(DIST_DIR)/Tools/$(PLATFORM)/$(PAK_NAME).pak" || { \
		echo "Error: $(DIST_DIR)/Tools/$(PLATFORM)/$(PAK_NAME).pak not found. Run 'make build-$(PLATFORM) && make package PLATFORMS=$(PLATFORM)' first." >&2; \
		exit 1; \
	}
	$(ADB) push "$(DIST_DIR)/Tools/$(PLATFORM)/$(PAK_NAME).pak/." "$(PUSH_SDCARD_PATH)/Tools/$(PLATFORM)/$(PAK_NAME).pak"

push:
	$(MAKE) build-$(PLATFORM)
	$(MAKE) package PLATFORMS=$(PLATFORM)
	$(MAKE) push-only PLATFORM=$(PLATFORM)

$(addprefix push-,$(PLATFORMS)): push-%:
	$(MAKE) push PLATFORM=$*

deploy: push

clean:
	rm -rf "$(BUILD_DIR)" "$(DIST_DIR)"

distclean: clean
	cargo clean
