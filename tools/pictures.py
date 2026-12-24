"""Draws the pictures in docs/images. Needs Pillow and a gallery built with
`cargo build --locked --release -p gallery --features picture`.

    python tools/pictures.py [path of the gallery] [names of pictures]
"""

import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "images"
SIZE = "760,560"


def click(x, y, frame=8):
    return f"{frame}:down:{x},{y} {frame + 4}:up:{x},{y}"


# Name, page, what the mouse does, and the frame that is kept.
STILLS = [
    ("controls", "Controls", "", 40),
    ("tab-bar", "Tab Bar", "", 40),
    ("tab-bar-minimized", "Tab Bar", click(380, 431), 110),
    ("text-field", "Text Field", "", 40),
    ("buttons", "Buttons", "", 40),
    ("morph", "Morph", click(380, 292), 110),
    ("segmented-control", "Segmented Control", "", 40),
    ("select", "Select", click(380, 163), 110),
    ("glass-tabs", "Glass Tabs", "", 40),
    ("menu", "Navigation", click(717, 54), 110),
    ("dialog", "Dialog", click(115, 487), 110),
    ("popover", "Popover", click(65, 54), 110),
    ("sheet", "Sheet", click(115, 205), 120),
    ("tray", "Tray", click(380, 299), 120),
    ("motion", "Motion", "", 40),
    ("symbols", "Symbols", "", 40),
    ("liquid-glass", "Liquid Glass", "", 40),
]
# The same with the frames from the first to the last, for something that moves.
FILMS = [
    ("morph-film", "Morph", f"{click(380, 292)} {click(380, 292, 70)}", 4, 130),
    ("menu-film", "Navigation", f"{click(717, 54)} {click(380, 480, 70)}", 4, 120),
    ("motion-film", "Motion", f"{click(252, 530)} {click(535, 257, 45)} {click(474, 530, 80)}", 4, 130),
    ("tray-film", "Tray", f"{click(380, 299)} {click(380, 40, 80)}", 4, 130),
]


def draw(gallery, page, dark, steps, frames, scale, size, folder, bare=True):
    command = [gallery, "--page", page, "--size", size, "--scale", str(scale), "--picture", f"{folder}/%.bmp"]
    command += ["--frames", ",".join(map(str, frames))]
    command += ["--bare"] if bare else []
    command += ["--dark"] if dark else []
    command += ["--do", steps] if steps else []
    subprocess.run(command, check=True)
    return [Image.open(f"{folder}/{frame:03}.bmp").convert("RGB") for frame in frames]


def still(gallery, name, page, steps, frame, dark, size=SIZE, bare=True):
    with tempfile.TemporaryDirectory() as folder:
        [image] = draw(gallery, page, dark, steps, [frame], 2, size, folder, bare)
        image.save(OUT / f"{name}-{'dark' if dark else 'light'}.webp", quality=90, method=6)


def film(gallery, name, page, steps, first, last):
    with tempfile.TemporaryDirectory() as folder:
        # Every other frame of the 60 per second is enough, and the file half as large.
        images = draw(gallery, page, False, steps, range(first, last, 2), 1, SIZE, folder)
        images[0].save(
            OUT / f"{name}.webp", save_all=True, append_images=images[1:], duration=33, loop=0, quality=80, method=4
        )


def main():
    arguments = sys.argv[1:]
    gallery = arguments.pop(0) if arguments else str(ROOT / "target" / "release" / "gallery")
    wanted = lambda name: not arguments or name in arguments
    OUT.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(4) as pool:
        work = [
            pool.submit(still, gallery, *picture, dark)
            for picture in STILLS
            if wanted(picture[0])
            for dark in (False, True)
        ]
        if wanted("preview"):
            for dark in (False, True):
                work.append(pool.submit(still, gallery, "preview", "Liquid Glass", "", 40, dark, "1280,960", False))
        work += [pool.submit(film, gallery, *moving) for moving in FILMS if wanted(moving[0])]
        for one in work:
            one.result()


if __name__ == "__main__":
    main()
