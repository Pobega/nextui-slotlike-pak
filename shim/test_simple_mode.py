#!/usr/bin/env python3
"""Smoke test for shim/simple_mode.c under LD_PRELOAD."""

import ctypes
import os
import struct
import subprocess
import sys
import tempfile

EV_KEY = 1
KEY_START = 311
KEY_MENU = 312
KEY_VOL_UP = 115

EVDEV_SEQUENCE = [
    (KEY_MENU, 1),
    (KEY_MENU, 0),
    (KEY_START, 1),
    (KEY_START, 0),
    (KEY_MENU, 1),
    (KEY_START, 1),
    (KEY_START, 0),
    (KEY_MENU, 0),
    (KEY_MENU, 1),
    (KEY_VOL_UP, 1),
    (KEY_VOL_UP, 0),
    (KEY_MENU, 0),
]

CHILD_CHECK = r"""
import ctypes
import os
import struct

libc = ctypes.CDLL(None)
libc.fopen.restype = ctypes.c_void_p
libc.fopen.argtypes = [ctypes.c_char_p, ctypes.c_char_p]
libc.fread.restype = ctypes.c_size_t
libc.fread.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_void_p]
libc.fclose.argtypes = [ctypes.c_void_p]
libc.open.argtypes = [ctypes.c_char_p, ctypes.c_int]
libc.read.restype = ctypes.c_ssize_t
libc.read.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t]
libc.close.argtypes = [ctypes.c_int]


def read_file(path):
    fp = libc.fopen(path.encode(), b"r")
    assert fp, f"fopen failed for {path}"
    buf = ctypes.create_string_buffer(4096)
    n = libc.fread(buf, 1, 4096, fp)
    libc.fclose(fp)
    return buf.raw[:n]


def read_evdev(path):
    fd = libc.open(path.encode(), os.O_RDONLY)
    assert fd >= 0, f"open failed for {path}"
    chunk = ctypes.create_string_buffer(24)
    events = []
    while libc.read(fd, chunk, 24) == 24:
        _, _, _, code, value = struct.unpack("qqHHi", chunk.raw)
        events.append((code, value))
    libc.close(fd)
    return events


simple_mode = os.environ.get("SLOTLIKE_SIMPLE_MODE") == "1"
disable_menus = os.environ.get("SLOTLIKE_DISABLE_MENUS") == "1"
simple_path = os.environ["SLOTLIKE_SIMPLE_MODE_PATH"]

assert os.access(simple_path, os.F_OK) == simple_mode
assert os.access(simple_path, os.R_OK) == simple_mode
assert not os.access(simple_path + ".other", os.F_OK)

expected_cfg = (
    b"bind Save & Quit = MENU+START\nplayer1_up = UP\n"
    if disable_menus
    else b"player1_up = UP\n"
)
assert read_file(os.environ["SLOTLIKE_TEST_CFG_PATH"]) == expected_cfg
assert read_file(os.environ["OTHER_PATH"]) == b"untouched\n"

expected_evdev = (
    [(311, 1), (311, 0), (312, 1), (311, 1), (311, 0), (312, 0), (312, 1), (115, 1), (115, 0), (312, 0)]
    if disable_menus
    else [(312, 1), (312, 0), (311, 1), (311, 0), (312, 1), (311, 1), (311, 0), (312, 0), (312, 1), (115, 1), (115, 0), (312, 0)]
)
assert read_evdev(os.environ["SLOTLIKE_TEST_EVDEV_PATH"]) == expected_evdev
"""


def main():
    shim_path = os.path.abspath(
        sys.argv[1] if len(sys.argv) > 1 else "build/host/libslotlike_simple.so"
    )
    if not os.path.isfile(shim_path):
        raise SystemExit(f"Error: shim library not found at {shim_path}")

    with tempfile.TemporaryDirectory() as tmp:
        cfg_path = os.path.join(tmp, "test.cfg")
        other_path = os.path.join(tmp, "other.txt")
        evdev_path = os.path.join(tmp, "evdev.bin")

        with open(cfg_path, "wb") as f:
            f.write(b"player1_up = UP\n")
        with open(other_path, "wb") as f:
            f.write(b"untouched\n")
        with open(evdev_path, "wb") as f:
            f.write(
                b"".join(
                    struct.pack("qqHHi", 0, 0, EV_KEY, code, value)
                    for code, value in EVDEV_SEQUENCE
                )
            )

        base_env = os.environ.copy()
        base_env.pop("SLOTLIKE_SIMPLE_MODE", None)
        base_env.pop("SLOTLIKE_DISABLE_MENUS", None)
        base_env.update(
            {
                "LD_PRELOAD": shim_path,
                "SLOTLIKE_SIMPLE_MODE_PATH": os.path.join(tmp, "missing-simple"),
                "SLOTLIKE_TEST_CFG_PATH": cfg_path,
                "SLOTLIKE_TEST_EVDEV_PATH": evdev_path,
                "OTHER_PATH": other_path,
            }
        )

        for extra in (
            {"SLOTLIKE_SIMPLE_MODE": "1"},
            {"SLOTLIKE_DISABLE_MENUS": "1"},
            {},
        ):
            env = {**base_env, **extra}
            subprocess.run([sys.executable, "-c", CHILD_CHECK], env=env, check=True)


if __name__ == "__main__":
    main()
