from pathlib import Path
import html, json, re, subprocess


def browser(markup, javascript, width=1440):
    page = Path("probe.html").resolve()
    page.write_text(
        "<!doctype html><meta charset=utf-8><style>*{box-sizing:border-box}body{margin:0}</style>"
        + markup
        + '<pre id="result"></pre><script>'
        + javascript
        + "</script>"
    )
    raw = subprocess.check_output(
        [
            "google-chrome",
            "--headless",
            "--no-sandbox",
            "--disable-dev-shm-usage",
            f"--window-size={width},920",
            "--dump-dom",
            page.as_uri(),
        ],
        stderr=subprocess.DEVNULL,
        text=True,
    )
    return json.loads(
        html.unescape(re.search(r'<pre id="result">(.*?)</pre>', raw, re.S)[1])
    )


def save(name, rows):
    Path(name + ".json").write_text(json.dumps(rows, separators=(",", ":")))


def picture(name, width, panels):
    h = 844 if width == 390 else 920
    page = Path("plate.html").resolve()
    page.write_text(
        "<!doctype html><meta charset=utf-8><style>*{box-sizing:border-box}body{margin:0;font:16px sans-serif;color:#172e40}h2{padding:12px;background:#edf2f5;font-size:17px}article{padding:10px}</style>"
        + "".join(
            "<h2>" + html.escape(k) + "</h2><article>" + v + "</article>"
            for k, v in panels
        )
    )
    subprocess.run(
        [
            "google-chrome",
            "--headless",
            "--no-sandbox",
            "--disable-dev-shm-usage",
            "--hide-scrollbars",
            f"--window-size={width},{h}",
            f"--screenshot={name}-{width}.png",
            page.as_uri(),
        ],
        stderr=subprocess.DEVNULL,
        check=True,
    )
