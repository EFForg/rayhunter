#!/usr/bin/env python3
"""Replace the Orbic RC400L boot animation with the Rayhunter logo.

The Orbic's boot animation is the Qt resource ``:/image/boot/poweron.gif``: an
uncompressed 128x128, 78-frame GIF compiled into ``/usr/bin/qt_daemon`` (it is
what plays right after the vendor splash).  This script finds that GIF inside
a copy of ``qt_daemon`` and swaps it for ``rayhunter_boot.gif`` from this
directory.

The Qt resource table stores the GIF's byte length, so the replacement must be
exactly the same size.  The bundled GIF is padded to the stock 21463-byte
length with a GIF comment block; ``--gif`` lets you supply another 128x128 GIF
that is padded/shortened the same way (it must not be larger than the stock
one).

Usage::

    # pull the binary from the device, patch it, push it back
    adb pull /usr/bin/qt_daemon
    python3 patch_boot_logo.py qt_daemon
    adb push qt_daemon /tmp/qt_daemon
    adb shell '/bin/rootshell -c "cp /tmp/qt_daemon /usr/bin/qt_daemon && sync"'
    adb reboot

``qt_daemon.orig`` is created next to the binary; ``--restore`` copies it back.
"""

import argparse
import pathlib
import struct
import sys

BOOT_GIF_WIDTH = 128
BOOT_GIF_HEIGHT = 128
BOOT_GIF_MIN_FRAMES = 30  # stock poweron.gif has 78 frames


def gif_end(data: bytes, start: int):
    """Walk the GIF block structure from ``start``; return the end offset."""
    i = start + 6
    if i + 7 > len(data):
        return None
    flags = data[i + 4]
    i += 7
    if flags & 0x80:
        i += 3 * (2 << (flags & 7))
    frames = 0
    while i < len(data):
        b = data[i]
        if b == 0x3B:
            return i + 1, frames
        if b == 0x21:  # extension
            i += 2
            while i < len(data):
                n = data[i]
                i += 1
                if n == 0:
                    break
                i += n
        elif b == 0x2C:  # image descriptor
            frames += 1
            if i + 10 > len(data):
                return None
            lf = data[i + 9]
            i += 10
            if lf & 0x80:
                i += 3 * (2 << (lf & 7))
            i += 1  # LZW minimum code size
            while i < len(data):
                n = data[i]
                i += 1
                if n == 0:
                    break
                i += n
        else:
            return None
    return None


def find_boot_gif(data: bytes):
    """Return ``(offset, length)`` of the largest 128x128 GIF in ``data``."""
    best = None
    pos = 0
    while True:
        pos = data.find(b"GIF89a", pos)
        if pos < 0:
            break
        if pos + 10 <= len(data):
            w, h = struct.unpack_from("<HH", data, pos + 6)
            parsed = gif_end(data, pos)
            if w == BOOT_GIF_WIDTH and h == BOOT_GIF_HEIGHT and parsed:
                end, frames = parsed
                if frames >= BOOT_GIF_MIN_FRAMES and (best is None or frames > best[2]):
                    best = (pos, end - pos, frames)
        pos += 6
    if best is None:
        return None
    return best[0], best[1]


def pad_gif(gif: bytes, target: int) -> bytes:
    """Pad a GIF to ``target`` bytes with a comment block before the trailer."""
    if len(gif) > target:
        raise ValueError(f"gif is {len(gif)} bytes, larger than the stock {target}")
    if gif[-1:] != b"\x3b":
        raise ValueError("not a GIF (missing trailer)")
    out = gif[:-1]
    pad = target - len(gif)
    if pad >= 3:
        out += b"\x21\xfe"  # comment extension
        budget = pad - 3
        while budget >= 2:
            size = min(budget - 1, 255)
            out += bytes([size]) + b"A" * size
            budget -= size + 1
        out += b"\x00"
    out += b"\x3b"
    out += b"\x00" * (target - len(out))
    assert len(out) == target
    return out


def patch(binary: pathlib.Path, gif_path: pathlib.Path):
    data = bytearray(binary.read_bytes())
    found = find_boot_gif(bytes(data))
    if found is None:
        sys.exit("could not find the 128x128 boot animation GIF in this binary")
    offset, length = found
    gif = gif_path.read_bytes()
    padded = pad_gif(gif, length)
    backup = binary.with_suffix(binary.suffix + ".orig")
    if not backup.exists():
        backup.write_bytes(bytes(data))
    data[offset : offset + length] = padded
    binary.write_bytes(bytes(data))
    print(f"replaced {length}-byte boot GIF at offset {offset} in {binary}")
    print(f"backup: {backup}")


def restore(binary: pathlib.Path):
    backup = binary.with_suffix(binary.suffix + ".orig")
    if not backup.exists():
        sys.exit(f"no backup found at {backup}")
    binary.write_bytes(backup.read_bytes())
    backup.unlink()
    print(f"restored {binary} from backup")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("qt_daemon", type=pathlib.Path, help="path to the Orbic qt_daemon binary")
    parser.add_argument(
        "--gif",
        type=pathlib.Path,
        default=pathlib.Path(__file__).with_name("rayhunter_boot.gif"),
        help="replacement 128x128 GIF (default: bundled Rayhunter logo animation)",
    )
    parser.add_argument("--restore", action="store_true", help="restore from qt_daemon.orig")
    args = parser.parse_args()
    if args.restore:
        restore(args.qt_daemon)
    else:
        patch(args.qt_daemon, args.gif)


if __name__ == "__main__":
    main()
