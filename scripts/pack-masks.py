#!/usr/bin/env python3
"""Coalesce transparent runs in app/masks.blood without changing pixel coverage."""
import argparse
from pathlib import Path
import re

MASKS = Path(__file__).resolve().parents[1] / "app/masks.blood"
DIGITS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_"
MASK = re.compile(r'(\b(\d+)\s*=>\s*"!)([^"\n]*)"')


def runs(data):
    if len(data) % 2:
        raise ValueError("incomplete mask pair")
    for i in range(0, len(data), 2):
        pair = data[i:i + 2]
        low = DIGITS.index(pair[1])
        if pair[0] == "~":
            yield pair, 0, 5 + low
        else:
            value = DIGITS.index(pair[0]) * 64 + low
            coverage = value & 1023
            if coverage > 4 * 255:
                raise ValueError(f"invalid coverage {coverage}")
            yield pair, coverage, 1 + (value >> 10)


def transparent(length):
    blocks, tail = divmod(length, 68)
    if tail < 5:
        return "~_" * blocks + ("", "00", "G0", "W0", "m0")[tail]
    return "~_" * blocks + "~" + DIGITS[tail - 5]


def repack(match):
    prefix, side, data = match.groups()
    before = []
    output = []
    pending = 0
    for pair, coverage, length in runs(data):
        before.extend([coverage] * length)
        if coverage == 0:
            pending += length
        else:
            output.extend((transparent(pending), pair))
            pending = 0
    if len(before) != int(side) ** 2:
        raise ValueError(f"wrong pixel count for {side}×{side} mask")
    packed = "".join(output) + transparent(pending)
    after = [value for _, value, length in runs(packed) for _ in range(length)]
    if after != before:
        raise ValueError(f"coverage changed in {side}×{side} mask")
    return prefix + packed + '"'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if repacking is needed, without writing")
    args = parser.parse_args()
    source = MASKS.read_text(encoding="utf-8")
    try:
        packed, count = MASK.subn(repack, source)
    except ValueError as error:
        parser.error(str(error))
    if not count or count != source.count('"!'):
        parser.error("could not identify all packed masks")
    if packed != source:
        if args.check:
            raise SystemExit("Run scripts/pack-masks.py to repack app/masks.blood")
        MASKS.write_text(packed, encoding="utf-8")
    print(f"Verified {count} masks, saved {len(source) - len(packed)} bytes")


if __name__ == "__main__":
    main()
