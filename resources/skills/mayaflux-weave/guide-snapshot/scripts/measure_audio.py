#!/usr/bin/env python3
# SNAPSHOT, MAY LAG BEHIND. This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.
# SPDX-License-Identifier: 0BSD
"""Measure a WAV file so a piece can be checked without listening.

Usage: python3 measure_audio.py take.wav [--window 0.5] [--silence -60]

Prints duration, sample rate, channels, and per channel peak, RMS and DC offset
in dBFS, the correlation between the first two channels, clipped samples, the
longest silent stretch, and a coarse loudness envelope. Standard library only.
Reads PCM 8, 16, 24 and 32 bit integer and 32 or 64 bit float WAV files.
"""

import argparse
import math
import struct
import sys


def read_wav(path):
    with open(path, "rb") as handle:
        data = handle.read()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise SystemExit(f"{path}: not a RIFF WAVE file")
    fmt = None
    samples = None
    offset = 12
    while offset + 8 <= len(data):
        chunk_id = data[offset:offset + 4]
        size = struct.unpack_from("<I", data, offset + 4)[0]
        body = data[offset + 8:offset + 8 + size]
        if chunk_id == b"fmt ":
            tag, channels, rate, _, _, bits = struct.unpack_from("<HHIIHH", body, 0)
            if tag == 0xFFFE and len(body) >= 26:
                tag = struct.unpack_from("<H", body, 24)[0]
            fmt = (tag, channels, rate, bits)
        elif chunk_id == b"data":
            samples = body
        offset += 8 + size + (size & 1)
    if fmt is None or samples is None:
        raise SystemExit(f"{path}: missing fmt or data chunk")
    tag, channels, rate, bits = fmt
    width = bits // 8
    count = len(samples) // width
    if tag == 3 and bits in (32, 64):
        values = struct.unpack("<%d%s" % (count, "f" if bits == 32 else "d"), samples[:count * width])
    elif tag == 1 and bits == 8:
        values = [(b - 128) / 128.0 for b in samples[:count]]
    elif tag == 1 and bits in (16, 32):
        scale = float(1 << (bits - 1))
        raw = struct.unpack("<%d%s" % (count, "h" if bits == 16 else "i"), samples[:count * width])
        values = [v / scale for v in raw]
    elif tag == 1 and bits == 24:
        values = []
        for i in range(count):
            b = samples[i * 3:i * 3 + 3]
            v = b[0] | (b[1] << 8) | (b[2] << 16)
            if v & 0x800000:
                v -= 1 << 24
            values.append(v / 8388608.0)
    else:
        raise SystemExit(f"{path}: unsupported format tag {tag} with {bits} bits")
    frames = len(values) // channels
    per_channel = [values[c:frames * channels:channels] for c in range(channels)]
    return rate, per_channel


def db(value):
    return -math.inf if value <= 0.0 else 20.0 * math.log10(value)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("path")
    parser.add_argument("--window", type=float, default=0.5, help="envelope window in seconds")
    parser.add_argument("--silence", type=float, default=-60.0, help="silence threshold in dBFS")
    options = parser.parse_args()

    rate, channels = read_wav(options.path)
    frames = len(channels[0]) if channels else 0
    print(f"file: {options.path}")
    print(f"duration: {frames / rate:.3f} s, rate: {rate} Hz, channels: {len(channels)}")
    if frames == 0:
        print("no samples")
        return 1

    threshold = 10.0 ** (options.silence / 20.0)
    for index, signal in enumerate(channels):
        peak = max(abs(v) for v in signal)
        rms = math.sqrt(sum(v * v for v in signal) / frames)
        dc = sum(signal) / frames
        clipped = sum(1 for v in signal if abs(v) >= 0.999)
        longest = run = 0
        for v in signal:
            run = run + 1 if abs(v) < threshold else 0
            longest = max(longest, run)
        print(f"channel {index}: peak {db(peak):.1f} dBFS, rms {db(rms):.1f} dBFS, dc {dc:+.5f}, "
              f"clipped {clipped}, longest silence {longest / rate:.3f} s")

    if len(channels) >= 2:
        a, b = channels[0], channels[1]
        ma, mb = sum(a) / frames, sum(b) / frames
        cov = sum((x - ma) * (y - mb) for x, y in zip(a, b))
        va = sum((x - ma) ** 2 for x in a)
        vb = sum((y - mb) ** 2 for y in b)
        corr = cov / math.sqrt(va * vb) if va > 0 and vb > 0 else float("nan")
        print(f"correlation 0/1: {corr:+.3f} (1 identical, 0 unrelated, -1 inverted)")

    step = max(1, int(options.window * rate))
    mixed = [sum(c[i] for c in channels) / len(channels) for i in range(frames)]
    envelope = []
    for start in range(0, frames, step):
        part = mixed[start:start + step]
        envelope.append(db(math.sqrt(sum(v * v for v in part) / len(part))))
    print(f"rms every {options.window} s (dBFS): " + " ".join(
        "-inf" if math.isinf(v) else f"{v:.0f}" for v in envelope))
    return 0


if __name__ == "__main__":
    sys.exit(main())
