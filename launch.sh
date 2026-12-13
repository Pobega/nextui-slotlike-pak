#!/bin/sh

PAK_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
if [ -n "$PLATFORM" ]; then
	PLATFORM_NAME="$PLATFORM"
elif [ -e /usr/trimui/bin/MainUI ]; then
	PLATFORM_NAME="tg5040"
else
	PLATFORM_NAME="h700"
fi

case "$PLATFORM_NAME" in
	tg5040|tg5050)
		if [ -d /usr/trimui/lib ]; then
			case ":$LD_LIBRARY_PATH:" in
				*":/usr/trimui/lib:"*) ;;
				*)
					if [ -n "$LD_LIBRARY_PATH" ]; then
						export LD_LIBRARY_PATH="/usr/trimui/lib:$LD_LIBRARY_PATH"
					else
						export LD_LIBRARY_PATH="/usr/trimui/lib"
					fi
					;;
			esac
		fi
		;;
esac

UI_BIN="$PAK_DIR/bin/$PLATFORM_NAME/slotlike"
if [ ! -x "$UI_BIN" ]; then
	UI_BIN="$PAK_DIR/bin/h700/slotlike"
fi
SIMPLE_SHIM="$PAK_DIR/bin/$PLATFORM_NAME/libslotlike_simple.so"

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

read_shim_flags() {
	DISABLE_EMU_MENUS=1
	SIMPLE_MODE=0
	_userdata="$USERDATA_PATH"
	if [ -z "$_userdata" ]; then
		_sdcard="${SDCARD_PATH:-/mnt/SDCARD}"
		_userdata="$_sdcard/.userdata/$PLATFORM_NAME"
	fi
	_cfg="$_userdata/slotlike.cfg"
	[ -f "$_cfg" ] || return 0
	_disable_val=""
	_legacy_val=""
	_simple_val=""
	while IFS='=' read -r _k _v || [ -n "$_k" ]; do
		_k=$(printf '%s' "$_k" | tr -d ' \t\r\n')
		_v=$(printf '%s' "$_v" | tr -d ' \t\r\n' | tr 'A-Z' 'a-z')
		case "$_k" in
			disable_emu_menus) _disable_val="$_v" ;;
			pure_slot_mode) _legacy_val="$_v" ;;
			simple_mode) _simple_val="$_v" ;;
		esac
	done < "$_cfg"
	_effective_disable="${_disable_val:-$_legacy_val}"
	case "$_effective_disable" in
		0|false|off|no) DISABLE_EMU_MENUS=0 ;;
		*) DISABLE_EMU_MENUS=1 ;;
	esac
	case "$_simple_val" in
		1|true|on|yes) SIMPLE_MODE=1 ;;
		*) SIMPLE_MODE=0 ;;
	esac
}

is_minarch_emu() {
	[ -f "$1" ] && grep -q 'minarch\.elf' "$1"
}

gametime_start_cmd() {
	command -v gametimectl.elf >/dev/null 2>&1 || return 0
	eval "set -- $1"
	if [ -n "$2" ]; then
		gametimectl.elf start "$2" >/dev/null 2>&1 || true
	fi
}

gametime_stop_all() {
	command -v gametimectl.elf >/dev/null 2>&1 || return 0
	gametimectl.elf stop_all >/dev/null 2>&1 || true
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
gametime_stop_all

while true; do
	rm -f "$NEXT_PATH"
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

	if [ "$HOOK_TYPE" = "rom" ]; then
		gametime_start_cmd "$CMD"
	fi

	read_shim_flags
	if [ "$HOOK_TYPE" = "rom" ] && is_minarch_emu "$HOOK_EMU_PATH" && [ -f "$SIMPLE_SHIM" ] && { [ "$DISABLE_EMU_MENUS" = "1" ] || [ "$SIMPLE_MODE" = "1" ]; }; then
		(
			export PLATFORM="$PLATFORM_NAME"
			if [ "$DISABLE_EMU_MENUS" = "1" ]; then
				export SLOTLIKE_DISABLE_MENUS=1
			fi
			if [ "$SIMPLE_MODE" = "1" ]; then
				export SLOTLIKE_SIMPLE_MODE=1
			fi
			if [ -n "$LD_PRELOAD" ]; then
				export LD_PRELOAD="$SIMPLE_SHIM:$LD_PRELOAD"
			else
				export LD_PRELOAD="$SIMPLE_SHIM"
			fi
			if [ -n "$SHARED_USERDATA_PATH" ]; then
				export SLOTLIKE_SIMPLE_MODE_PATH="$SHARED_USERDATA_PATH/enable-simple-mode"
			fi
			eval "$CMD"
		)
	else
		eval "$CMD"
	fi

	if [ "$HOOK_TYPE" = "rom" ]; then
		gametime_stop_all
	fi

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
