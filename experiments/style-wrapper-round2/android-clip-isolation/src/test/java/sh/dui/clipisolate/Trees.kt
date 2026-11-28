package sh.dui.clipisolate

import android.content.Context
import android.graphics.Color as AndroidColor
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import org.json.JSONArray
import org.json.JSONObject

internal class Built(
    val root: FrameLayout,
    val frames: Map<String, View>,
    val badge: View,
    val meta: JSONObject,
)

internal fun buildArm(context: Context, model: ClipModel, arm: String, density: Float): Built {
    return if (arm == "viewport-host" || arm == "draw-child") buildHosted(context, model, arm, density)
    else buildLegacy(context, model, arm, density)
}

private fun buildLegacy(context: Context, model: ClipModel, mode: String, density: Float): Built {
    val root = FrameLayout(context)
    root.setBackgroundColor(AndroidColor.WHITE)
    var rootAssigned = false
    if (mode == "blanket") {
        root.clipChildren = false
        rootAssigned = true
    }
    var parent: ViewGroup = root
    val owned = JSONArray()
    val frames = linkedMapOf<String, View>()
    for (layer in model.layers) {
        val frame = FrameLayout(context)
        frame.setBackgroundColor(androidColor(layer.rect.color))
        val applied = applyLegacyClip(frame, layer.childClip, mode)
        addBox(frame, parent, layer.rect, density)
        owned.put(ownedJson(layer, frame, applied, explicit = "none"))
        frames[layer.role] = frame
        parent = frame
    }
    val badge = leaf(context, model)
    addBox(badge, parent, model.child, density)
    return Built(root, frames, badge, meta(mode, root, rootAssigned, owned))
}

private fun buildHosted(context: Context, model: ClipModel, arm: String, density: Float): Built {
    val root = FrameLayout(context)
    root.setBackgroundColor(AndroidColor.WHITE)
    val rootBefore = root.clipChildren
    val host = FullViewportHost(context)
    root.addView(host, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    var parent: ViewGroup = host
    val owned = JSONArray()
    val frames = linkedMapOf<String, View>()
    frames["viewport"] = host
    for (layer in model.layers) {
        val frame = UnboundedChildHost(context)
        frame.clipMode = when (layer.childClip) {
            "bounds" -> if (arm == "viewport-host") "dispatch-draw" else "draw-child"
            else -> "none"
        }
        frame.setBackgroundColor(androidColor(layer.rect.color))
        addBox(frame, parent, layer.rect, density)
        owned.put(ownedJson(layer, frame, applied = layer.childClip != "unresolved", explicit = frame.clipMode))
        frames[layer.role] = frame
        parent = frame
    }
    val badge = leaf(context, model)
    addBox(badge, parent, model.child, density)
    val document = meta(arm, root, rootAssigned = false, owned)
        .put("rootClipBeforeHost", rootBefore)
        .put("viewportClipChildren", host.clipChildren)
        .put("viewportClipToPadding", host.clipToPadding)
    return Built(root, frames, badge, document)
}

private fun applyLegacyClip(frame: FrameLayout, childClip: String, mode: String): Boolean {
    when (mode) {
        "blanket" -> {
            frame.clipChildren = false
            return true
        }
        "ownership" -> when (childClip) {
            "visible" -> {
                frame.clipChildren = false
                return true
            }
            "bounds" -> {
                frame.clipChildren = true
                return true
            }
        }
    }
    return false
}

private fun leaf(context: Context, model: ClipModel): View {
    val badge = View(context)
    badge.setBackgroundColor(androidColor(model.child.color))
    return badge
}

private fun addBox(view: View, parent: ViewGroup, box: BoxSpec, density: Float) {
    val params = FrameLayout.LayoutParams(px(box.width, density), px(box.height, density))
    params.leftMargin = px(box.x, density)
    params.topMargin = px(box.y, density)
    params.gravity = Gravity.TOP or Gravity.START
    parent.addView(view, params)
}

private fun ownedJson(layer: LayerSpec, frame: FrameLayout, applied: Boolean, explicit: String) = JSONObject()
    .put("role", layer.role)
    .put("childClip", layer.childClip)
    .put("clipChildren", frame.clipChildren)
    .put("clipToPadding", frame.clipToPadding)
    .put("applied", applied)
    .put("explicitClip", explicit)

private fun meta(arm: String, root: FrameLayout, rootAssigned: Boolean, owned: JSONArray) = JSONObject()
    .put("kind", "view-canvas-draw")
    .put("mode", arm)
    .put("rootClipChildren", root.clipChildren)
    .put("rootClipAssigned", rootAssigned)
    .put("owned", owned)
