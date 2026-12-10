#!/usr/bin/env python3
"""Compare 1D step responses against a discrete Gaussian of matching variance.

A vertical high-contrast edge is constant on the other axis, so separable
vertical passes leave the result unchanged. This measures response quality,
independently of rasterization or host timing.
"""
import json
import math


def at(values, index):
    return values[min(len(values) - 1, max(0, index))]


def box(values, radius):
    width = 2 * radius + 1
    return [
        (sum(at(values, x + i) for i in range(-radius, radius + 1)) + radius) // width
        for x in range(len(values))
    ]


def response(values, step, radius, passes, bilinear):
    reduced = [(sum(values[x:x + step]) + step // 2) // step
               for x in range(0, len(values), step)]
    for _ in range(passes):
        reduced = box(reduced, radius)
    output = []
    for x in range(len(values)):
        if bilinear:
            coord = max(0, (x * 256 + 128) // step - 128)
            index, frac = divmod(coord, 256)
            output.append((at(reduced, index) * (256 - frac)
                           + at(reduced, index + 1) * frac + 128) // 256)
        else:
            output.append(reduced[x // step])
    return output


def compare(step, radius, passes, bilinear):
    variance = step ** 2 * passes * radius * (radius + 1) / 3 + (step ** 2 - 1) / 12
    support = math.ceil(4 * math.sqrt(variance))
    weights = [math.exp(-i * i / (2 * variance)) for i in range(-support, support + 1)]
    gain = sum(weights)
    errors, jumps = [], []
    # Test all four subpixel phases against a reference on the original grid.
    for phase in range(4):
        values = [0] * (128 + phase) + [255] * (128 - phase)
        result = response(values, step, radius, passes, bilinear)
        for x in range(96, 160):
            ideal = sum(w * at(values, x + i - support) for i, w in enumerate(weights)) / gain
            errors.append(abs(result[x] - ideal))
            jumps.append(abs(result[x] - result[x - 1]))
    return {
        "step": step,
        "box_radius": radius,
        "box_passes": passes,
        "reconstruction": "bilinear" if bilinear else "nearest",
        "mean_absolute_error": round(sum(errors) / len(errors), 3),
        "max_neighbor_delta": max(jumps),
    }


if __name__ == "__main__":
    print(json.dumps([
        compare(2, 4, 1, False),
        compare(2, 4, 2, False),
        compare(2, 4, 2, True),
        compare(4, 2, 2, True),
        compare(2, 6, 3, True),
        compare(4, 3, 3, True),
    ], indent=2))
