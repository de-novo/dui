"""Verify the lossless side-by-side clips. An optional output directory recreates them."""
from pathlib import Path
import subprocess
import sys
import tempfile

from verify import HERE, VIEWS, rgb

SCENES = ("removed", "omitted", "given", "changed", "given", "omitted", "removed")


def create(folder, clip):
    clip.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        command = ["ffmpeg", "-v", "error", "-n", "-filter_complex_threads", "2"]
        for who in ("native", "dui"):
            for index, scene in enumerate(SCENES):
                (Path(tmp) / f"{who}{index}.png").symlink_to(folder / who / f"{scene}-1.png")
            command.extend(["-threads", "1", "-framerate", "1", "-i", str(Path(tmp) / f"{who}%d.png")])
        subprocess.run([*command, "-filter_complex", "hstack=inputs=2,format=rgb24", "-c:v", "libx264rgb",
                        "-crf", "0", "-threads", "2", "-movflags", "+faststart", str(clip)], check=True)


def check(folder, clip):
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["ffmpeg", "-v", "error", "-threads", "2", "-i", str(clip), "-start_number", "0",
                        "-threads", "1", str(Path(tmp) / "%d.png")], check=True)
        assert len(list(Path(tmp).glob("*.png"))) == len(SCENES)
        width, height = map(int, folder.name.split("x"))
        for index, scene in enumerate(SCENES):
            frame = rgb(Path(tmp) / f"{index}.png")
            assert frame.size == (width * 2, height)
            for i, who in enumerate(("native", "dui")):
                part = frame.crop((width * i, 0, width * (i + 1), height))
                assert part.tobytes() == rgb(folder / who / f"{scene}-1.png").tobytes(), (index, who)
        print(clip, "seven frames checked on both sides")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("run with Python assertions enabled")
    for view in VIEWS:
        dest = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
        file = dest / view / "controls.mp4"
        if dest != HERE:
            create(HERE / view, file)
        check(HERE / view, file)
