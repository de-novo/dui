"""Draw the generated QML with an external Qt Quick installation, without showing a window."""
import json
import os
from pathlib import Path
import sys

os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["QT_QUICK_BACKEND"] = "software"

import PySide6
from PySide6.QtCore import QUrl, qVersion
from PySide6.QtGui import QGuiApplication, QImage
from PySide6.QtQml import QQmlComponent, QQmlEngine
from PySide6.QtQuick import (
    QQuickItem, QQuickRenderControl, QQuickRenderTarget, QQuickWindow, QSGRendererInterface,
)


def bounds(root):
    result = {}
    for item in [root, *root.findChildren(QQuickItem)]:
        if item.objectName() and item.isVisible():
            rect = item.mapRectToScene(item.boundingRect())
            if not rect.isEmpty():
                result[item.objectName()] = list(rect.getRect())
    return result


def capture(engine, source, scale):
    control = QQuickRenderControl()
    window = QQuickWindow(control)
    if window.rendererInterface().graphicsApi() != QSGRendererInterface.Software:
        raise RuntimeError("Qt Quick did not select the software scene graph")
    component = QQmlComponent(engine)
    component.setData(source.read_bytes(), QUrl())
    if not component.isReady():
        raise RuntimeError(component.errorString())
    root = component.create()
    if root is None:
        raise RuntimeError(component.errorString())
    w, h = int(root.width()), int(root.height())
    window.setGeometry(0, 0, w, h)
    image = QImage(w * scale, h * scale, QImage.Format_ARGB32_Premultiplied)
    image.fill(0)
    image.setDevicePixelRatio(scale)
    target = QQuickRenderTarget.fromPaintDevice(image)
    target.setDevicePixelRatio(scale)
    window.setRenderTarget(target)
    root.setParentItem(window.contentItem())
    control.polishItems()
    control.sync()
    control.render()
    if window.isVisible() or window.effectiveDevicePixelRatio() != scale:
        raise RuntimeError("unexpected window state or device scale")
    name = source.parent / f"qt-{scale}x"
    if not image.save(str(name.with_suffix(".png"))):
        raise RuntimeError("cannot save reference")
    name.with_suffix(".json").write_text(json.dumps(bounds(root), sort_keys=True) + "\n")
    window.setRenderTarget(QQuickRenderTarget())
    control.invalidate()
    root.setParentItem(None)


app = QGuiApplication([])
if app.platformName() != "offscreen":
    raise RuntimeError("offscreen QPA plugin required")
engine = QQmlEngine()
warnings = []
engine.warnings.connect(lambda items: warnings.extend(e.toString() for e in items))
for path in sys.argv[1:]:
    for ratio in (1, 2):
        capture(engine, Path(path), ratio)
if warnings:
    raise RuntimeError(warnings)
print(f"PySide6 {PySide6.__version__}, Qt Quick {qVersion()}, offscreen, software")
