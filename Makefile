APP_NAME := slotlike
SHIM_NAME := libslotlike_simple.so
TARGET_ARCH := aarch64-unknown-linux-gnu
PLATFORMS ?= h700 tg5040
PUSH_PLATFORM ?= tg5040
PUSH_SDCARD_PATH ?= /mnt/SDCARD

CROSS_PREFIX := /opt/aarch64-nextui-linux-gnu/bin/aarch64-nextui-linux-gnu
CROSS_GCC := $(CROSS_PREFIX)-gcc
CROSS_STRIP := $(CROSS_PREFIX)-strip

IMAGE_h700 := ghcr.io/loveretro/h700-toolchain:latest
SDL2_LIB_h700 := /opt/nextui/lib

IMAGE_tg5040 := ghcr.io/loveretro/tg5040-toolchain:latest
SDL2_LIB_tg5040 := /opt/aarch64-nextui-linux-gnu/aarch64-nextui-linux-gnu/libc/usr/lib

.PHONY: desktop test build $(PLATFORMS) package push clean

desktop:
	cargo build --release

test:
	cargo test

build: $(PLATFORMS)

define build_platform
	mkdir -p build/bin/$(1)
	podman run --rm \
		--security-opt label=disable \
		-v $(HOME)/.rustup:/root/.rustup:ro \
		-v $(HOME)/.cargo:/root/.cargo:rw \
		-v $(CURDIR):/workspace:rw \
		-w /workspace \
		-e RUSTUP_HOME=/root/.rustup \
		-e CARGO_HOME=/root/.cargo \
		-e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$(CROSS_GCC) \
		-e SDL2_LIB_DIR=$(SDL2_LIB_$(1)) \
		$(IMAGE_$(1)) \
		sh -c 'set -e; export PATH="/root/.cargo/bin:$$PATH"; \
			cargo build --release --target $(TARGET_ARCH) --target-dir target/$(1); \
			cp target/$(1)/$(TARGET_ARCH)/release/$(APP_NAME) /workspace/build/bin/$(1)/$(APP_NAME); \
			$(CROSS_GCC) -shared -fPIC -O2 -Wall -Wextra -Werror shim/simple_mode.c -o /workspace/build/bin/$(1)/$(SHIM_NAME) -ldl; \
			$(CROSS_STRIP) --strip-unneeded /workspace/build/bin/$(1)/$(APP_NAME) /workspace/build/bin/$(1)/$(SHIM_NAME)'
endef

h700:
	$(call build_platform,h700)

tg5040:
	$(call build_platform,tg5040)

package: $(PLATFORMS)
	rm -rf build/staging dist
	mkdir -p build/staging/bin dist
	cp pak.json launch.sh README.md LICENSE build/staging/
	chmod 0755 build/staging/launch.sh
	cp -r themes build/staging/themes
	for p in $(PLATFORMS); do \
		mkdir -p build/staging/bin/$$p dist/Tools/$$p/Slotlike.pak/bin/$$p; \
		cp build/bin/$$p/$(APP_NAME) build/bin/$$p/$(SHIM_NAME) build/staging/bin/$$p/; \
		chmod 0755 build/staging/bin/$$p/$(APP_NAME) build/staging/bin/$$p/$(SHIM_NAME); \
		cp pak.json launch.sh README.md LICENSE dist/Tools/$$p/Slotlike.pak/; \
		chmod 0755 dist/Tools/$$p/Slotlike.pak/launch.sh; \
		cp -r themes dist/Tools/$$p/Slotlike.pak/themes; \
		cp build/bin/$$p/$(APP_NAME) build/bin/$$p/$(SHIM_NAME) dist/Tools/$$p/Slotlike.pak/bin/$$p/; \
		chmod 0755 dist/Tools/$$p/Slotlike.pak/bin/$$p/$(APP_NAME) dist/Tools/$$p/Slotlike.pak/bin/$$p/$(SHIM_NAME); \
	done
	cd build/staging && zip -r ../../dist/Slotlike.pak.zip .

push: package
	adb push dist/Tools/$(PUSH_PLATFORM)/Slotlike.pak/. $(PUSH_SDCARD_PATH)/Tools/$(PUSH_PLATFORM)/Slotlike.pak

clean:
	cargo clean
	rm -rf dist build
