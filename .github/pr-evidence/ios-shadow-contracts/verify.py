"""Check model controls, GPUI crops and decoded video phases. No image synthesis."""
import json
from pathlib import Path
import subprocess
import sys

from sheets import API, ROWS, SCREENS

out = Path(sys.argv[1])
phases = ["before", "after", "omit", "after"]


def clip(folder, w, h):
    movie = folder/"compare.mp4"
    # Four unmodified GPUI captures, held for 1.5 seconds each.
    command = ["ffmpeg", "-loglevel", "error", "-threads", "2"]
    frames = b"".join((folder/(phase+".png")).read_bytes() for phase in phases)
    subprocess.run(command+["-y", "-f", "image2pipe", "-framerate", "2/3", "-c:v", "png",
                            "-i", "-", "-vf", "fps=10", "-an", "-threads", "3", "-c:v", "libx264",
                            "-crf", "10", "-pix_fmt", "yuv420p", "-movflags", "+faststart", movie],
                   input=frames, check=True)
    info = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", movie]))
    stream, = info["streams"]
    assert (stream["width"],stream["height"],stream["nb_read_frames"]) == (w,h,"60")
    assert stream["codec_name"] == "h264" and float(stream["duration"]) == 6
    # Decode each hold at its midpoint and compare against the same size source.
    raw = subprocess.check_output(command+["-i",movie,"-vf",r"select=eq(mod(n\,15)\,7)",
                                           "-fps_mode","passthrough","-f","rawvideo","-pix_fmt","rgb24","-"])
    size = w*h*3
    assert len(raw) == size * 4
    expected = [subprocess.check_output(command+["-i",folder/(phase+".png"),"-f","rawvideo",
                                                "-pix_fmt","rgb24","-"]) for phase in phases[:3]]
    for index, phase in enumerate(phases):
        frame = raw[index*size:(index+1)*size]
        errors = [sum(abs(a-b) for a,b in zip(frame[::13],source[::13])) for source in expected]
        assert errors.index(min(errors)) == phases.index(phase) and min(errors)*13/size < 3, errors
        print(w,phase,"decoded RGB sampled MAE",round(min(errors)*13/size,3))


def tile(data, box, margin=0):
    x,y,w,h = (int(box[k]) for k in ("x","y","width","height"))
    return b"".join(data[4*(row*width+x-margin):4*(row*width+x+w+margin)]
                    for row in range(y-margin,y+h+margin))


def delta(a,b):
    return sum(a[i:i+4]!=b[i:i+4] for i in range(0,len(a),4))


def load(folder,phase):
    raw = (folder/(phase+".png.rgba")).read_bytes()
    assert len(raw)==4*width*height
    return raw


table = ["viewport\tsource\trow\tbefore_after\tafter_omit\tmacOS_GPUI\n"]
for width,height in SCREENS:
    folder = out/f"{width}x{height}"
    boxes = None
    for phase in ["before","after","pin","omit"]:
        report = json.loads((folder/(phase+".png.json")).read_bytes())
        assert not report["unrenderable"]
        assert len(report["unresolved"]) == (4 if phase == "before" else 0)
        assert len(report["texts"]) == 10
        assert all(0 <= b["x"] <= width-b["width"] and 0 <= b["y"] <= height-b["height"]
                   for b in report["texts"]+report["boxes"])
        assert not boxes or boxes == report["boxes"]
        boxes = report["boxes"]
    boxes = {b["id"]:b for b in boxes}
    assert (folder/"pin.png").read_bytes() == (folder/"after.png").read_bytes()
    before,after,omit,mac = (load(folder,p) for p in ["before","after","omit","macos"])
    for api in API:
        def area(i,data=after):
            return tile(data,boxes[api+str(i)],12)
        assert area(2) == area(4)
        assert area(2) != area(3)
        if api == "UIKit":
            assert area(0) == area(1)
        else:
            assert area(0) != area(1)
            assert area(2,mac) == area(4,mac)
            assert area(2,mac) != area(3,mac)
        for i,label in enumerate(ROWS):
            change = delta(area(i,before),area(i))
            control = delta(area(i),area(i,omit))
            assert bool(change) == (api=="UIKit" and i not in (1,3)), (width,api,i,change)
            assert bool(control) == (i != 1 and (i != 0 or api=="CALayer")), (width,api,i,control)
            ref = delta(area(i,mac),area(i)) if api=="CALayer" else "-"
            table.append(f"{folder.name}\t{api}\t{label}\t{change}\t{control}\t{ref}\n")
    clip(folder,width,height)
(out/"pixels.tsv").write_text("".join(table))
