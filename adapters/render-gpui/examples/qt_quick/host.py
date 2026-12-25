"""Draw the generated QML with an external Qt Quick installation, without showing a window."""
import json
import os
from pathlib import Path
import sys

os.environ["QT_QPA_PLATFORM"] = "offscreen"
backend = os.environ.get("QT_QUICK_REFERENCE", "software")
if backend not in ("software", "metal"):
    raise ValueError("expected software or metal")
metal = backend == "metal"
os.environ["QT_QUICK_BACKEND"] = "rhi" if metal else "software"
if metal:
    os.environ["QSG_RHI_BACKEND"] = "metal"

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


def check_window(window, scale):
    if window.isVisible() or window.effectiveDevicePixelRatio() != scale:
        raise RuntimeError("unexpected window state or device scale")


def draw_software(control, window, root, w, h, scale):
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
    check_window(window, scale)
    window.setRenderTarget(QQuickRenderTarget())
    return image


def draw_metal(control, window, root, w, h, scale):
    from PySide6.QtCore import QSize
    from PySide6.QtGui import (
        QRhiTexture, QRhiRenderBuffer, QRhiTextureRenderTargetDescription,
        QRhiColorAttachment, QRhiReadbackResult, QRhiReadbackDescription,
    )

    if not control.initialize():
        raise RuntimeError("Qt Quick could not initialize Metal")
    rhi = control.rhi()
    size = QSize(w * scale, h * scale)
    color = rhi.newTexture(QRhiTexture.RGBA8, size, 1,
                           QRhiTexture.RenderTarget | QRhiTexture.UsedAsTransferSource)
    depth = rhi.newRenderBuffer(QRhiRenderBuffer.DepthStencil, size)
    if not color.create() or not depth.create():
        raise RuntimeError("missing Qt render buffers")
    texture = rhi.newTextureRenderTarget(QRhiTextureRenderTargetDescription(
        QRhiColorAttachment(color), depth))
    render_pass = texture.newCompatibleRenderPassDescriptor()
    texture.setRenderPassDescriptor(render_pass)
    if not texture.create():
        raise RuntimeError("missing Qt render target")
    target = QQuickRenderTarget.fromRhiRenderTarget(texture)
    target.setDevicePixelRatio(scale)
    window.setRenderTarget(target)
    root.setParentItem(window.contentItem())
    control.polishItems()
    control.beginFrame()
    control.sync()
    control.render()
    batch = rhi.nextResourceUpdateBatch()
    result = QRhiReadbackResult()
    batch.readBackTexture(QRhiReadbackDescription(color), result)
    control.commandBuffer().resourceUpdate(batch)
    control.endFrame()
    rhi.finish()
    if result.pixelSize != size or len(result.data) != size.width() * size.height() * 4:
        raise RuntimeError("missing or incomplete readback")
    image = QImage(result.data, size.width(), size.height(), QImage.Format_RGBA8888_Premultiplied).copy()
    check_window(window, scale)
    window.setRenderTarget(QQuickRenderTarget())
    for resource in (texture, render_pass, depth, color):
        resource.destroy()
    return image


def capture(engine, source, scale):
    control = QQuickRenderControl()
    window = QQuickWindow(control)
    api = QSGRendererInterface.Metal if metal else QSGRendererInterface.Software
    if window.rendererInterface().graphicsApi() != api:
        raise RuntimeError(f"Qt Quick did not select {backend}")
    component = QQmlComponent(engine)
    component.setData(source.read_bytes(), QUrl())
    if not component.isReady():
        raise RuntimeError(component.errorString())
    root = component.create()
    if root is None:
        raise RuntimeError(component.errorString())
    w, h = int(root.width()), int(root.height())
    window.setGeometry(0, 0, w, h)
    draw = draw_metal if metal else draw_software
    image = draw(control, window, root, w, h, scale)
    name = source.parent / f"qt-{scale}x"
    if not image.save(str(name.with_suffix(".png"))):
        raise RuntimeError("cannot save reference")
    name.with_suffix(".json").write_text(json.dumps(bounds(root), sort_keys=True) + "\n")
    control.invalidate()
    root.setParentItem(None)


app = QGuiApplication([])
if metal:
    QQuickWindow.setSceneGraphBackend("rhi")
    QQuickWindow.setGraphicsApi(QSGRendererInterface.Metal)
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
print(f"PySide6 {PySide6.__version__}, Qt Quick {qVersion()}, offscreen, {backend}")
