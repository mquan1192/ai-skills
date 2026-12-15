<!-- Original text and code of this plugin (Apache-2.0, like the plugin). The OKLab matrices are the published values of Bjorn Ottosson's OKLab; the contrast formula is WCAG 2.x. No third-party text is copied. -->
# Colour maths

Contents: 1 Use · 2 Script

## 1. Use

Optional. Python 3 standard library only, no network. Write the script of § 2 to `color_math.py` in the output folder, then run it (the user approves each run):

```
python -I -B color_math.py contrast "#1a1a1a" "#ffffff"
python -I -B color_math.py oklch "#ff0000"
python -I -B color_math.py hue "#3366cc" 150
```

- `contrast FG BG` prints the WCAG ratio, for example `21.00` for black on white.
- `oklch HEX` prints `L C h` (lightness 0 to 1, chroma, hue 0 to 360).
- `hue HEX DEGREES` sets the hue, keeps lightness and chroma, and lowers chroma until the colour fits sRGB. Prints a hex colour.
- Input is `#rrggbb`. A value that is not valid prints an error and exits 2.
- Without Python, write "contrast not computed" in the report; do not estimate a ratio by eye.

## 2. Script

```python
import sys, math

def lin(c):
    c /= 255
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

def unlin(c):
    c = max(0.0, min(1.0, c))
    return 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055

def parse(h):
    h = h.strip().lstrip("#")
    if len(h) != 6:
        raise ValueError("expected #rrggbb")
    return [int(h[i:i + 2], 16) for i in (0, 2, 4)]

def lum(h):
    r, g, b = (lin(v) for v in parse(h))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b

def contrast(a, b):
    hi, lo = sorted((lum(a), lum(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)

def to_oklch(h):
    r, g, b = (lin(v) for v in parse(h))
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    L = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s
    a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
    bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
    return L, math.hypot(a, bb), math.degrees(math.atan2(bb, a)) % 360

def from_oklch(L, C, hdeg):
    a, b = C * math.cos(math.radians(hdeg)), C * math.sin(math.radians(hdeg))
    l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
    m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
    s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3
    return (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s)

def set_hue(h, deg):
    L, C, _ = to_oklch(h)
    while True:
        rgb = from_oklch(L, C, deg)
        if all(-0.0005 <= v <= 1.0005 for v in rgb) or C < 0.0005:
            break
        C *= 0.97
    return "#%02x%02x%02x" % tuple(round(unlin(v) * 255) for v in rgb)

def main(argv):
    try:
        if argv[0] == "contrast":
            print("%.2f" % contrast(argv[1], argv[2]))
        elif argv[0] == "oklch":
            print("%.4f %.4f %.2f" % to_oklch(argv[1]))
        elif argv[0] == "hue":
            print(set_hue(argv[1], float(argv[2])))
        else:
            raise ValueError("unknown command")
    except (IndexError, ValueError) as err:
        print("error: %s" % err)
        return 2
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
```
