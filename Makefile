APP_NAME := slotlike
TARGET_H700 := aarch64-unknown-linux-gnu
TOOLCHAIN_IMAGE := ghcr.io/loveretro/h700-toolchain:latest
DIST_PAK := dist/Tools/h700/Slotlike.pak
DIST_ZIP := dist/Slotlike.pak.zip

.PHONY: desktop test h700 package push clean

desktop:
	cargo build --release

test:
	cargo test

h700:
	podman run --rm \
		--security-opt label=disable \
		-v $(HOME)/.rustup:/root/.rustup:ro \
		-v $(HOME)/.cargo:/root/.cargo:rw \
		-v $(CURDIR):/workspace:rw \
		-w /workspace \
		-e RUSTUP_HOME=/root/.rustup \
		-e CARGO_HOME=/root/.cargo \
		-e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=/opt/aarch64-nextui-linux-gnu/bin/aarch64-nextui-linux-gnu-gcc \
		-e SDL2_LIB_DIR=/opt/nextui/lib \
		$(TOOLCHAIN_IMAGE) \
		sh -c 'export PATH="/root/.cargo/bin:$$PATH"; cargo build --release --target $(TARGET_H700)'

package: h700
	rm -rf $(DIST_PAK) $(DIST_ZIP)
	mkdir -p $(DIST_PAK)/bin/h700
	cp target/$(TARGET_H700)/release/$(APP_NAME) $(DIST_PAK)/bin/h700/$(APP_NAME)
	chmod 0755 $(DIST_PAK)/bin/h700/$(APP_NAME)
	cp launch.sh $(DIST_PAK)/launch.sh
	chmod 0755 $(DIST_PAK)/launch.sh
	cp pak.json README.md LICENSE $(DIST_PAK)/
	cd dist/Tools/h700 && zip -r ../../Slotlike.pak.zip Slotlike.pak

push: package
	adb push $(DIST_PAK)/. /mnt/SDCARD/Tools/h700/Slotlike.pak

clean:
	cargo clean
	rm -rf dist
