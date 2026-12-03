export PATH := $(HOME)/.cargo/bin:$(PATH)

PAK_NAME ?= $(shell jq -r .name pak.json 2>/dev/null || echo Slotlike)
APP_NAME := slotlike
SHIM_NAME := libslotlike_simple.so
TARGET_ARCH := aarch64-unknown-linux-gnu
PLATFORMS ?= h700 tg5040
PUSH_PLATFORM ?= tg5040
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

CONTAINER_RUNTIME ?= $(shell command -v podman 2>/dev/null || command -v docker 2>/dev/null || (command -v flatpak-spawn >/dev/null 2>&1 && echo "flatpak-spawn --host podman"))
ifneq (,$(findstring podman,$(CONTAINER_RUNTIME)))
CONTAINER_MOUNT_OPTS ?= --security-opt label=disable
else
CONTAINER_MOUNT_OPTS ?=
endif

HOST_RUSTUP_HOME ?= $(or $(RUSTUP_HOME),$(shell rustup show home 2>/dev/null),$(HOME)/.rustup)
HOST_CARGO_HOME ?= $(or $(CARGO_HOME),$(if $(wildcard $(HOME)/.cargo/bin/cargo),$(HOME)/.cargo,$(patsubst %/bin/cargo,%,$(shell command -v cargo 2>/dev/null))))
ADB ?= $(shell command -v adb 2>/dev/null || ([ -x "$(HOME)/.local/bin/adb" ] && echo "$(HOME)/.local/bin/adb") || (command -v flatpak-spawn >/dev/null 2>&1 && echo "flatpak-spawn --host adb"))

.PHONY: all help fmt fmt-check clippy test-shim test check desktop preview \
	render-themes render-consoles render-samples rust-target build package \
	release bump-version push-only push deploy clean distclean \
	$(foreach p,$(PLATFORMS),build-$(p) $(p))

all: release

help:
	@echo "Slotlike targets:"
	@echo "  all / release    Build all platforms ($(PLATFORMS)) and package $(PAK_NAME).pak.zip"
	@echo "  check            Run fmt-check, clippy, cargo test, shim test, and launch.sh check"
	@echo "  test             Run cargo test, shim smoke test, and sh -n launch.sh"
	@echo "  fmt / fmt-check  Format or verify Rust formatting"
	@echo "  clippy           Run cargo clippy with -D warnings"
	@echo "  desktop          Build host release binary"
	@echo "  preview          Launch desktop UI preview (--preview)"
	@echo "  render-themes    Render theme screenshots to OUT_DIR/themes"
	@echo "  render-consoles  Render console deck screenshots to OUT_DIR/consoles"
	@echo "  render-samples   Render sample media PNGs to OUT_DIR/samples"
	@echo "  build            Cross-compile binary & shim for: $(PLATFORMS)"
	@echo "  package          Stage and zip already-built binaries into dist/"
	@echo "  push             Build, package, and push to device via ADB (PUSH_PLATFORM=$(PUSH_PLATFORM))"
	@echo "  push-only        Push existing dist package without rebuilding"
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
	SLOTLIKE_SIMPLE_MODE_PATH="/tmp/slotlike-shim-test-$$$$" \
		LD_PRELOAD="$(BUILD_DIR)/host/$(SHIM_NAME)" \
		python3 -c 'import os; p = os.environ["SLOTLIKE_SIMPLE_MODE_PATH"]; assert os.access(p, os.F_OK) and os.access(p, os.R_OK) and not os.access(p + ".other", os.F_OK)'

test:
	cargo test
	$(MAKE) test-shim
	sh -n launch.sh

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

define BUILD_PLATFORM_RULE
build-$(1): rust-target
	@if [ -z "$$(CONTAINER_RUNTIME)" ]; then \
		echo "Error: neither podman nor docker found in PATH" >&2; \
		exit 1; \
	fi
	@mkdir -p "$$(BUILD_DIR)/bin/$(1)"
	$$(CONTAINER_RUNTIME) run --rm $$(CONTAINER_MOUNT_OPTS) \
		-v "$$(HOST_RUSTUP_HOME):/root/.rustup:ro" \
		-v "$$(HOST_CARGO_HOME):/root/.cargo:rw" \
		-v "$$(CURDIR):/workspace:rw" \
		-w /workspace \
		-e RUSTUP_HOME=/root/.rustup \
		-e CARGO_HOME=/root/.cargo \
		-e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$$(CROSS_GCC) \
		-e SDL2_LIB_DIR=$$(SDL2_LIB_$(1)) \
		$$(IMAGE_$(1)) \
		sh -c 'set -e; export PATH="/root/.cargo/bin:$$$$PATH"; \
			cargo build --release --target $$(TARGET_ARCH) --target-dir target/$(1); \
			cp target/$(1)/$$(TARGET_ARCH)/release/$$(APP_NAME) /workspace/build/bin/$(1)/$$(APP_NAME); \
			$$(CROSS_GCC) -shared -fPIC -O2 -Wall -Wextra -Werror shim/simple_mode.c -o /workspace/build/bin/$(1)/$$(SHIM_NAME) -ldl; \
			$$(CROSS_STRIP) --strip-unneeded /workspace/build/bin/$(1)/$$(APP_NAME) /workspace/build/bin/$(1)/$$(SHIM_NAME); \
			chmod 0755 /workspace/build/bin/$(1)/$$(APP_NAME) /workspace/build/bin/$(1)/$$(SHIM_NAME)'

$(1): build-$(1)
endef

$(foreach p,$(PLATFORMS),$(eval $(call BUILD_PLATFORM_RULE,$(p))))

build: $(foreach p,$(PLATFORMS),build-$(p))

package:
	@for p in $(PLATFORMS); do \
		if [ ! -f "$(BUILD_DIR)/bin/$$p/$(APP_NAME)" ] || [ ! -f "$(BUILD_DIR)/bin/$$p/$(SHIM_NAME)" ]; then \
			echo "Error: missing built artifacts for '$$p' in $(BUILD_DIR)/bin/$$p. Run 'make build' first." >&2; \
			exit 1; \
		fi; \
	done
	@rm -rf "$(BUILD_DIR)/staging" "$(DIST_DIR)/$(PAK_NAME).pak.zip"
	@mkdir -p "$(BUILD_DIR)/staging/bin" "$(DIST_DIR)"
	@cp pak.json launch.sh README.md LICENSE "$(BUILD_DIR)/staging/"
	@chmod 0755 "$(BUILD_DIR)/staging/launch.sh"
	@cp -r themes "$(BUILD_DIR)/staging/themes"
	@for p in $(PLATFORMS); do \
		rm -rf "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak"; \
		mkdir -p "$(BUILD_DIR)/staging/bin/$$p" "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/bin/$$p"; \
		cp "$(BUILD_DIR)/bin/$$p/$(APP_NAME)" "$(BUILD_DIR)/bin/$$p/$(SHIM_NAME)" "$(BUILD_DIR)/staging/bin/$$p/"; \
		chmod 0755 "$(BUILD_DIR)/staging/bin/$$p/$(APP_NAME)" "$(BUILD_DIR)/staging/bin/$$p/$(SHIM_NAME)"; \
		cp pak.json launch.sh README.md LICENSE "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/"; \
		chmod 0755 "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/launch.sh"; \
		cp -r themes "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/themes"; \
		cp "$(BUILD_DIR)/bin/$$p/$(APP_NAME)" "$(BUILD_DIR)/bin/$$p/$(SHIM_NAME)" "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/bin/$$p/"; \
		chmod 0755 "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/bin/$$p/$(APP_NAME)" "$(DIST_DIR)/Tools/$$p/$(PAK_NAME).pak/bin/$$p/$(SHIM_NAME)"; \
	done
	@if command -v zip >/dev/null 2>&1; then \
		(cd "$(BUILD_DIR)/staging" && zip -rq "$(DIST_DIR)/$(PAK_NAME).pak.zip" .); \
	else \
		(cd "$(BUILD_DIR)/staging" && python3 -m zipfile -c "$(DIST_DIR)/$(PAK_NAME).pak.zip" .); \
	fi
	@echo "Packaged $(DIST_DIR)/$(PAK_NAME).pak.zip"

release: build package

bump-version:
ifneq ($(strip $(RELEASE_VERSION)),)
	@CLEAN_VER="$(patsubst v%,%,$(strip $(RELEASE_VERSION)))"; \
	if command -v jq >/dev/null 2>&1; then \
		jq --arg v "v$$CLEAN_VER" '.version = $$v' pak.json > pak.json.tmp && mv pak.json.tmp pak.json; \
	else \
		python3 -c 'import json, sys; p = "pak.json"; d = json.load(open(p)); d["version"] = "v" + sys.argv[1]; json.dump(d, open(p, "w"), indent=2); open(p, "a").write("\n")' "$$CLEAN_VER"; \
	fi; \
	python3 -c 'import re, sys; p = "Cargo.toml"; raw = open(p).read(); updated = re.sub(r"(?m)^(\[package\][\s\S]*?^version\s*=\s*\")[^\"]*(\")", lambda m: m.group(1) + sys.argv[1] + m.group(2), raw, count=1); open(p, "w").write(updated)' "$$CLEAN_VER"; \
	cargo metadata --format-version 1 >/dev/null 2>&1 || true; \
	echo "Bumped pak.json to v$$CLEAN_VER and Cargo.toml to $$CLEAN_VER"
endif

push-only:
	@if [ -z "$(ADB)" ]; then \
		echo "Error: adb not found in PATH" >&2; \
		exit 1; \
	fi
	@if [ ! -d "$(DIST_DIR)/Tools/$(PUSH_PLATFORM)/$(PAK_NAME).pak" ]; then \
		echo "Error: $(DIST_DIR)/Tools/$(PUSH_PLATFORM)/$(PAK_NAME).pak not found. Run 'make release' first." >&2; \
		exit 1; \
	fi
	$(ADB) push "$(DIST_DIR)/Tools/$(PUSH_PLATFORM)/$(PAK_NAME).pak/." "$(PUSH_SDCARD_PATH)/Tools/$(PUSH_PLATFORM)/$(PAK_NAME).pak"

push: release push-only

deploy: push

clean:
	rm -rf "$(BUILD_DIR)" "$(DIST_DIR)"

distclean: clean
	cargo clean
