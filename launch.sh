#!/bin/sh

PAK_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
PLATFORM_NAME="${PLATFORM:-h700}"
UI_BIN="$PAK_DIR/bin/$PLATFORM_NAME/slotlike"
if [ ! -x "$UI_BIN" ]; then
	UI_BIN="$PAK_DIR/bin/h700/slotlike"
fi

if [ -n "$LOGS_PATH" ]; then
	mkdir -p "$LOGS_PATH"
	LOG_FILE="$LOGS_PATH/Slotlike.txt"
	exec >> "$LOG_FILE" 2>&1
fi

BOOT_MODE=0
if [ "$1" = "--boot" ]; then
	BOOT_MODE=1
fi

if [ "$BOOT_MODE" = "1" ]; then
	killall -9 show2.elf > /dev/null 2>&1 || true
	if ! "$UI_BIN" --check-failsafe; then
		echo "Slotlike: failsafe button held at boot, falling through to NextUI"
		exit 0
	fi
fi

parse_hook_cmd() {
	HOOK_CMD="$1"
	HOOK_EMU_PATH=$(printf '%s\n' "$HOOK_CMD" | sed "s/^'\\([^']*\\)'.*/\\1/")
	_remainder=$(printf '%s\n' "$HOOK_CMD" | sed "s/^'[^']*'//")
	if printf '%s\n' "$_remainder" | grep -q "'"; then
		HOOK_TYPE="rom"
		HOOK_ROM_PATH=$(printf '%s\n' "$_remainder" | sed "s/.*'\\([^']*\\)'.*/\\1/")
	else
		HOOK_TYPE="pak"
		HOOK_ROM_PATH=""
	fi
	[ -f /tmp/last.txt ] && HOOK_LAST=$(cat /tmp/last.txt) || HOOK_LAST=""
	export HOOK_CMD HOOK_EMU_PATH HOOK_TYPE HOOK_ROM_PATH HOOK_LAST
}

check_power_requests() {
	if [ -f "/tmp/poweroff" ]; then
		rm -f /tmp/poweroff
		poweroff_next || poweroff
		exit 0
	fi
	if [ -f "/tmp/reboot" ]; then
		rm -f /tmp/reboot
		reboot_next || reboot
		exit 0
	fi
}

NEXT_PATH="/tmp/next"
RETURNED_FLAG=""

while true; do
	"$UI_BIN" --pak-dir "$PAK_DIR" $RETURNED_FLAG
	RETURNED_FLAG=""

	check_power_requests

	if [ ! -f "$NEXT_PATH" ]; then
		exit 0
	fi

	if [ -n "$SYSTEM_PATH" ] && [ -f "$SYSTEM_PATH/bin/governor.sh" ]; then
		sh "$SYSTEM_PATH/bin/governor.sh" "performance"
	fi

	CMD="$(cat "$NEXT_PATH")"
	parse_hook_cmd "$CMD"

	if [ -n "$SYSTEM_PATH" ] && [ -x "$SYSTEM_PATH/bin/run_hooks.sh" ]; then
		"$SYSTEM_PATH/bin/run_hooks.sh" pre-launch.d
	fi

	eval "$CMD"

	if [ -n "$SYSTEM_PATH" ] && [ -x "$SYSTEM_PATH/bin/run_hooks.sh" ]; then
		"$SYSTEM_PATH/bin/run_hooks.sh" post-launch.d
	fi

	rm -f "$NEXT_PATH"

	if [ -n "$SYSTEM_PATH" ] && [ -f "$SYSTEM_PATH/bin/governor.sh" ]; then
		sh "$SYSTEM_PATH/bin/governor.sh" "performance"
	fi

	check_power_requests
	RETURNED_FLAG="--returned"
done
