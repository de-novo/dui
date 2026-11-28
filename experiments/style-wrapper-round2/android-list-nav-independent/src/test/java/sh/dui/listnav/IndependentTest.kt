package sh.dui.listnav

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import androidx.fragment.app.FragmentActivity
import androidx.navigation.NavController
import androidx.navigation.NavGraph
import androidx.navigation.NavHostController
import androidx.navigation.NavOptions
import androidx.navigation.fragment.NavHostFragment
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import java.io.File
import kotlin.math.min
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33])
class IndependentTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()
    private val stage = Holder()
    private var composeInstalled = false
    private var composeCaptureFailure: String? = null

    @Test fun independentArms() {
        val out = File(System.getProperty("listnav.out") ?: "evidence")
        out.mkdirs()
        val report = JSONObject()
        try {
            val plan = JSONObject(File(System.getProperty("listnav.plan") ?: "evidence/plan.json").readText())
            report.put("oracle", oracle())
            report.put("syntheticOracle", syntheticOracle())
            report.put("pins", plan.getJSONObject("pins"))
            report.put("lock", plan.getJSONObject("lock"))
            report.put("nativeEquivalent", plan.getJSONObject("nativeEquivalent"))
            report.put("paintSources", plan.getJSONObject("paintSources"))
            report.put("markerPolicy", plan.getJSONObject("marker").getString("policy"))
            report.put(
                "classpath",
                JSONObject()
                    .put("recyclerView", classProbe("androidx.recyclerview.widget.RecyclerView"))
                    .put("navController", classProbe("androidx.navigation.NavController"))
                    .put("navHostFragment", classProbe("androidx.navigation.fragment.NavHostFragment"))
                    .put("composeNavigator", classProbe("androidx.navigation.compose.ComposeNavigator")),
            )
            report.put("list", JSONObject().put("viewports", JSONArray()))
            report.put("navigation", JSONObject().put("viewports", JSONArray()))
            report.put("marker", JSONObject().put("viewports", JSONArray()))
            val viewports = plan.getJSONArray("viewports")
            for (index in 0 until viewports.length()) {
                val viewport = viewports.getJSONObject(index)
                val width = viewport.getInt("width")
                val height = viewport.getInt("height")
                val density = composeRule.density.density
                val list = measureList(out, plan, width, height, density)
                val navigation = measureNav(out, plan, width, height, density)
                report.getJSONObject("list").getJSONArray("viewports").put(list)
                report.getJSONObject("navigation").getJSONArray("viewports").put(navigation.first)
                report.getJSONObject("marker").getJSONArray("viewports").put(navigation.second)
            }
            report.put("status", "recorded")
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("independent status=${report.optString("status")}")
        }
    }

    private fun measureList(out: File, plan: JSONObject, width: Int, height: Int, density: Float): JSONObject {
        val authored = authoredList(plan)
        val baselineView = planList(plan, "baseline")
        val mutatedView = planList(plan, "plan-keys")
        val baselineCompose = composeList(out, width, height, "baseline", authored)
        val baselineEngine = viewList(out, width, height, density, "baseline", baselineView)
        val mutatedCompose = composeList(out, width, height, "plan-keys", authored)
        val mutatedEngine = viewList(out, width, height, density, "plan-keys", mutatedView)
        val node = JSONObject()
            .put("width", width)
            .put("height", height)
            .put("density", density.toDouble())
            .put("crop", plan.getJSONObject("oracle").getJSONObject("listCrop"))
            .put("baseline", JSONObject().put("compose", armJson(baselineCompose)).put("view", armJson(baselineEngine)))
            .put("plan-keys", JSONObject().put("compose", armJson(mutatedCompose)).put("view", armJson(mutatedEngine)))
            .put("after", JSONObject()
                .put("compose", phaseDiffs(baselineCompose, mutatedCompose))
                .put("view", phaseDiffs(baselineEngine, mutatedEngine)))
            .put("wrongArm", JSONObject()
                .put("baseline", phaseDiffs(baselineCompose, baselineEngine))
                .put("plan-keys", phaseDiffs(mutatedCompose, mutatedEngine)))
            .put("checks", listChecks(authored, baselineView, mutatedView, baselineCompose, baselineEngine, mutatedCompose, mutatedEngine))
        return node
    }

    private fun measureNav(out: File, plan: JSONObject, width: Int, height: Int, density: Float): Pair<JSONObject, JSONObject> {
        val authored = authoredNav(plan)
        val baselineView = planNav(plan, "baseline")
        val mutatedView = planNav(plan, "plan-destination")
        val probe = NavCommand("other", "paint-probe", "paint-probe")
        val baselineCompose = composeNav(out, width, height, density, "baseline", authored)
        val baselineEngine = viewNav(out, width, height, density, "baseline", baselineView)
        val mutatedCompose = composeNav(out, width, height, density, "plan-destination", authored)
        val mutatedEngine = viewNav(out, width, height, density, "plan-destination", mutatedView)
        val probeCompose = composeNav(out, width, height, density, "paint-probe", probe)
        val probeEngine = viewNav(out, width, height, density, "paint-probe", probe)
        val navigation = JSONObject()
            .put("width", width)
            .put("height", height)
            .put("density", density.toDouble())
            .put("crop", plan.getJSONObject("oracle").getJSONObject("navCrop"))
            .put("baseline", JSONObject().put("compose", armJson(baselineCompose)).put("view", armJson(baselineEngine)))
            .put("plan-destination", JSONObject().put("compose", armJson(mutatedCompose)).put("view", armJson(mutatedEngine)))
            .put("paint-probe", JSONObject().put("compose", armJson(probeCompose)).put("view", armJson(probeEngine)))
            .put("after", JSONObject()
                .put("compose", phaseDiffs(baselineCompose, mutatedCompose))
                .put("view", phaseDiffs(baselineEngine, mutatedEngine)))
            .put("wrongArm", JSONObject()
                .put("baseline", phaseDiffs(baselineCompose, baselineEngine))
                .put("plan-destination", phaseDiffs(mutatedCompose, mutatedEngine))
                .put("paint-probe", phaseDiffs(probeCompose, probeEngine)))
            .put("checks", navChecks(authored, baselineView, mutatedView, baselineCompose, baselineEngine, mutatedCompose, mutatedEngine))
        val marker = JSONObject()
            .put("width", width)
            .put("height", height)
            .put("policy", plan.getJSONObject("marker").getString("policy"))
            .put("inbox", markerReport(baselineCompose.getValue("initial"), baselineEngine.getValue("initial")))
            .put("archive", markerReport(baselineCompose.getValue("push"), baselineEngine.getValue("push")))
            .put("other", markerReport(probeCompose.getValue("push"), probeEngine.getValue("push")))
        return navigation to marker
    }

    private fun composeList(out: File, width: Int, height: Int, mutation: String, command: ListCommand): Map<String, Shot> {
        if (command.source != "authored") throw IllegalArgumentException("compose list read ${command.source}")
        openList(width, height, command.items)
        val shots = linkedMapOf<String, Shot>()
        fun read(phase: String) {
            val (bitmap, kind) = captureCompose(width, height)
            val cropped = crop(bitmap, px(8.0, composeRule.density.density), px(8.0, composeRule.density.density), px(100.0, composeRule.density.density), px(30.0, composeRule.density.density))
            val meta = phaseJson(kind, seenJson(stage.seen), placedJson(stage.placed), command)
            shots[phase] = saveShot(out, "list", mutation, "compose", width, phase, bitmap, cropped, meta)
        }
        read("before")
        stage.tick += 1
        pump()
        read("repeat")
        shots.getValue("repeat").meta.put("againstBefore", shotDiff(shots.getValue("before"), shots.getValue("repeat")))
        stage.placed.clear()
        scrollCompose(command.items.last().key)
        read("scrolled")
        stage.placed.clear()
        scrollCompose(command.items.first().key)
        stage.rows.add(command.insertionIndex.coerceAtMost(stage.rows.size), command.insertion)
        pump()
        read("inserted")
        stage.placed.clear()
        scrollCompose(command.items.last().key)
        read("insertedScrolled")
        return shots
    }

    private fun viewList(out: File, width: Int, height: Int, density: Float, mutation: String, command: ListCommand): Map<String, Shot> {
        if (command.source != "plan.fields") throw IllegalArgumentException("view list read ${command.source}")
        val rows = command.items.map { it.copy() }.toMutableList()
        val itemHeight = px(28.0, density)
        val adapter = StableAdapter(rows, itemHeight)
        val recycler = RecyclerView(composeRule.activity)
        recycler.layoutManager = LinearLayoutManager(composeRule.activity)
        recycler.setItemViewCacheSize(0)
        recycler.itemAnimator = null
        recycler.adapter = adapter
        recycler.setBackgroundColor(AndroidColor.WHITE)
        val root = FrameLayout(composeRule.activity)
        root.setBackgroundColor(AndroidColor.WHITE)
        val params = FrameLayout.LayoutParams(px(100.0, density), px(30.0, density))
        params.leftMargin = px(8.0, density)
        params.topMargin = px(8.0, density)
        root.addView(recycler, params)
        val shots = linkedMapOf<String, Shot>()
        fun read(phase: String) {
            ShadowLooper.idleMainLooper()
            val bitmap = render(root, px(width.toDouble(), density), px(height.toDouble(), density))
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(100.0, density), px(30.0, density))
            val meta = JSONObject()
                .put("kind", "view-canvas-draw")
                .put("input", inputJson(command))
                .put("hasStableIds", adapter.hasStableIds())
                .put("adapter", adapterSnapshot(adapter, rows))
                .put("visible", visibleSnapshot(recycler, rows))
                .put("scrollOffset", recycler.computeVerticalScrollOffset())
            shots[phase] = saveShot(out, "list", mutation, "view", width, phase, bitmap, cropped, meta)
            adapter.binds.clear()
        }
        read("before")
        read("repeat")
        shots.getValue("repeat").meta.put("againstBefore", shotDiff(shots.getValue("before"), shots.getValue("repeat")))
        scrollRecycler(recycler, rows.indexOfFirst { it.key == command.items.last().key }.coerceAtLeast(0), itemHeight)
        read("scrolled")
        scrollRecycler(recycler, 0, itemHeight)
        val insertAt = command.insertionIndex.coerceAtMost(rows.size)
        rows.add(insertAt, command.insertion.copy())
        adapter.notifyItemInserted(insertAt)
        read("inserted")
        scrollRecycler(recycler, rows.indexOfFirst { it.key == command.items.last().key }.coerceAtLeast(0), itemHeight)
        read("insertedScrolled")
        return shots
    }

    private fun composeNav(out: File, width: Int, height: Int, density: Float, mutation: String, command: NavCommand): Map<String, Shot> {
        if (command.source == "plan.fields") throw IllegalArgumentException("compose nav read plan.fields")
        if (command.source != "authored" && command.source != "paint-probe") throw IllegalArgumentException(command.source)
        val nav = openNav(width, height)
        val shots = linkedMapOf<String, Shot>()
        fun read(phase: String) {
            val (bitmap, kind) = captureCompose(width, height)
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(160.0, density), px(90.0, density))
            val stack = trace(nav)
            val meta = JSONObject()
                .put("kind", kind)
                .put("input", navInput(command))
                .put("backStack", stack)
                .put("destinations", jsonStrings(names(stack)))
            shots[phase] = saveShot(out, "nav", mutation, "compose", width, phase, bitmap, cropped, meta)
        }
        read("initial")
        composeRule.runOnIdle { nav.navigate("${command.destination}/${command.from}") }
        pump()
        read("push")
        composeRule.runOnIdle { nav.popBackStack() }
        pump()
        read("pop")
        composeRule.runOnIdle { nav.navigate("${command.destination}/${command.from}") }
        pump()
        read("repeat")
        shots.getValue("repeat").meta.put("againstPush", shotDiff(shots.getValue("push"), shots.getValue("repeat")))
        shots.getValue("repeat").meta.put("stackMatchesPush", structural(shots.getValue("push").meta.getJSONArray("backStack")) == structural(shots.getValue("repeat").meta.getJSONArray("backStack")))
        return shots
    }

    private fun viewNav(out: File, width: Int, height: Int, density: Float, mutation: String, command: NavCommand): Map<String, Shot> {
        if (command.source == "authored") throw IllegalArgumentException("view nav read authored")
        if (command.source != "plan.fields" && command.source != "paint-probe") throw IllegalArgumentException(command.source)
        val session = ViewNavSession(density, width, height)
        val shots = linkedMapOf<String, Shot>()
        fun read(phase: String) {
            val bitmap = session.draw()
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(160.0, density), px(90.0, density))
            val stack = trace(session.nav)
            val meta = JSONObject()
                .put("kind", "view-canvas-draw")
                .put("input", navInput(command))
                .put("backStack", stack)
                .put("destinations", jsonStrings(names(stack)))
                .put("fragmentArguments", session.fragmentArguments())
                .put("mark", session.markBounds())
            shots[phase] = saveShot(out, "nav", mutation, "view", width, phase, bitmap, cropped, meta)
        }
        read("initial")
        session.go(command.destination, command.from)
        read("push")
        session.pop()
        read("pop")
        session.go(command.destination, command.from)
        read("repeat")
        shots.getValue("repeat").meta.put("againstPush", shotDiff(shots.getValue("push"), shots.getValue("repeat")))
        shots.getValue("repeat").meta.put("stackMatchesPush", structural(shots.getValue("push").meta.getJSONArray("backStack")) == structural(shots.getValue("repeat").meta.getJSONArray("backStack")))
        return shots
    }

    private fun installComposeOnce() {
        if (composeInstalled) return
        stage.rows = mutableStateListOf()
        composeRule.setContent { MeasureHost(stage) }
        composeInstalled = true
    }

    private fun openList(width: Int, height: Int, items: List<Item>) {
        installComposeOnce()
        val session = stage.session + 1
        stage.nav = null
        stage.listState = null
        stage.seen = emptyList()
        stage.placed.clear()
        stage.mode = "list"
        stage.logicalW = width
        stage.logicalH = height
        stage.rows.clear()
        stage.rows.addAll(items)
        stage.session = session
        repeat(6) {
            pump()
            if (stage.listState != null && (stage.seen.isNotEmpty() || items.isEmpty())) return
        }
    }

    private fun scrollCompose(key: String) {
        val index = stage.rows.indexOfFirst { it.key == key }
        if (index < 0) return
        composeRule.runOnIdle { stage.listState?.requestScrollToItem(index) }
        repeat(6) {
            pump()
            if (stage.seen.any { it.key == key }) return
        }
    }

    private fun openNav(width: Int, height: Int): NavHostController {
        installComposeOnce()
        val session = stage.session + 1
        stage.listState = null
        stage.nav = null
        stage.navSession = -1
        stage.mode = "nav"
        stage.logicalW = width
        stage.logicalH = height
        stage.session = session
        repeat(8) {
            pump()
            val nav = stage.nav
            if (nav != null && stage.navSession == session) return nav
        }
        throw IllegalStateException("NavHost did not publish a controller for session $session")
    }

    private fun captureCompose(expectedW: Int, expectedH: Int): Pair<Bitmap, String> {
        val density = composeRule.density.density
        val widthPx = px(expectedW.toDouble(), density)
        val heightPx = px(expectedH.toDouble(), density)
        val prior = composeCaptureFailure
        if (prior != null) return drawComposeContent(widthPx, heightPx) to "compose-view-draw-after-prior-$prior"
        return try {
            val image = composeRule.onRoot().captureToImage().asAndroidBitmap().copy(Bitmap.Config.ARGB_8888, false)
            if (image.width == widthPx && image.height == heightPx) image to "compose-captureToImage"
            else drawComposeContent(widthPx, heightPx) to "compose-view-draw-after-capture-${image.width}x${image.height}"
        } catch (thrown: Throwable) {
            composeCaptureFailure = thrown.javaClass.simpleName
            drawComposeContent(widthPx, heightPx) to "compose-view-draw-after-${thrown.javaClass.simpleName}"
        }
    }

    private fun drawComposeContent(widthPx: Int, heightPx: Int): Bitmap {
        val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
        val composeView = content.getChildAt(0)
        val widthSpec = View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY)
        val heightSpec = View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY)
        composeView.measure(widthSpec, heightSpec)
        composeView.layout(0, 0, widthPx, heightPx)
        composeRule.waitForIdle()
        val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(AndroidColor.WHITE)
        composeView.draw(canvas)
        return bitmap
    }

    private fun pump() {
        composeRule.waitForIdle()
        ShadowLooper.idleMainLooper()
        composeRule.waitForIdle()
    }

    private fun saveShot(out: File, row: String, mutation: String, arm: String, width: Int, phase: String, whole: Bitmap, cropped: Bitmap, meta: JSONObject): Shot {
        val wholeFile = File(out, "frames/$row-$mutation-$arm-$width-$phase.png")
        val cropFile = File(out, "frames/$row-$mutation-$arm-$width-$phase-crop.png")
        val wholeSha = writeAndHash(whole, wholeFile)
        val cropSha = writeAndHash(cropped, cropFile)
        meta.put("whole", fileJson(out, wholeFile, wholeSha, whole))
        meta.put("crop", fileJson(out, cropFile, cropSha, cropped))
        meta.put("center", sample(cropped, cropped.width / 2, cropped.height / 2))
        return Shot(wholeSha, cropSha, wholeFile.name, cropFile.name, meta, whole, cropped)
    }

    private class ViewNavSession(private val density: Float, private val width: Int, private val height: Int) {
        val root: FrameLayout
        private val host: NavHostFragment
        val nav: NavController

        init {
            val activity = Robolectric.buildActivity(FragmentActivity::class.java).setup().get()
            root = FrameLayout(activity)
            root.setBackgroundColor(AndroidColor.WHITE)
            val slot = FrameLayout(activity)
            slot.id = R.id.nav_slot
            val params = FrameLayout.LayoutParams(px(160.0, density), px(90.0, density))
            params.leftMargin = px(8.0, density)
            params.topMargin = px(8.0, density)
            root.addView(slot, params)
            activity.setContentView(root)
            host = NavHostFragment.create(R.navigation.routes)
            activity.supportFragmentManager.beginTransaction().replace(R.id.nav_slot, host).commitNow()
            ShadowLooper.idleMainLooper()
            nav = host.navController
        }

        fun go(destination: String, from: String) {
            val id = destinationId(nav, destination)
            val bundle = Bundle()
            bundle.putString("from", from)
            val options = NavOptions.Builder().setEnterAnim(0).setExitAnim(0).setPopEnterAnim(0).setPopExitAnim(0).build()
            nav.navigate(id, bundle, options)
            ShadowLooper.idleMainLooper()
        }

        fun pop() {
            nav.popBackStack()
            ShadowLooper.idleMainLooper()
        }

        fun draw(): Bitmap = render(root, px(width.toDouble(), density), px(height.toDouble(), density))

        fun fragmentArguments(): JSONArray {
            val array = JSONArray()
            for (fragment in host.childFragmentManager.fragments) {
                val args = JSONObject()
                val bundle = fragment.arguments
                if (bundle != null) {
                    for (key in bundle.keySet()) {
                        if (key.startsWith("android-support-nav:")) continue
                        args.put(key, bundle.get(key)?.toString() ?: JSONObject.NULL)
                    }
                }
                val label = fragment.view?.getTag(R.id.route_label)
                array.put(JSONObject().put("class", fragment.javaClass.name).put("viewLabel", label ?: JSONObject.NULL).put("arguments", args))
            }
            return array
        }

        fun markBounds(): JSONObject {
            for (fragment in host.childFragmentManager.fragments) {
                val view = fragment.view as? FrameLayout ?: continue
                if (view.childCount == 0) continue
                val mark = view.getChildAt(0)
                val params = mark.layoutParams as? FrameLayout.LayoutParams
                val background = (mark.background as? ColorDrawable)?.color
                return JSONObject()
                    .put("present", true)
                    .put("space", "route-fragment")
                    .put("fragmentWidth", view.width)
                    .put("fragmentHeight", view.height)
                    .put("left", mark.left)
                    .put("top", mark.top)
                    .put("width", mark.width)
                    .put("height", mark.height)
                    .put("leftMargin", params?.leftMargin ?: JSONObject.NULL)
                    .put("topMargin", params?.topMargin ?: JSONObject.NULL)
                    .put("rightMargin", params?.rightMargin ?: JSONObject.NULL)
                    .put("bottomMargin", params?.bottomMargin ?: JSONObject.NULL)
                    .put("gravity", params?.gravity ?: JSONObject.NULL)
                    .put("background", if (background == null) JSONObject.NULL else String.format("#%08x", background))
            }
            return JSONObject().put("present", false)
        }
    }
}

private class Shot(
    val wholeSha: String,
    val cropSha: String,
    val wholeFile: String,
    val cropFile: String,
    val meta: JSONObject,
    val whole: Bitmap,
    val crop: Bitmap,
)

private data class ListCommand(
    val items: List<Item>,
    val insertion: Item,
    val insertionIndex: Int,
    val source: String,
    val insertionSource: String,
    val captions: List<String>,
)

private data class NavCommand(val destination: String, val from: String, val source: String)

private fun authoredList(plan: JSONObject): ListCommand {
    val list = plan.getJSONObject("authored").getJSONObject("list")
    val insertion = list.getJSONObject("insertion")
    return ListCommand(
        zipItems(list.getJSONArray("keys"), list.getJSONArray("items")),
        Item(insertion.getString("key"), insertion.getString("caption")),
        insertion.getInt("index"),
        "authored",
        "authored",
        strings(list.getJSONArray("items")),
    )
}

private fun planList(plan: JSONObject, arm: String): ListCommand {
    val node = plan.getJSONObject("arms").getJSONObject(arm).getJSONObject("list")
    val fields = node.getJSONObject("view").getJSONObject("plan").getJSONObject("fields")
    val insertion = node.getJSONObject("viewInsertion")
    return ListCommand(
        zipItems(fields.getJSONArray("keys"), fields.getJSONArray("items")),
        Item(insertion.getString("key"), insertion.getString("caption")),
        insertion.getInt("index"),
        "plan.fields",
        insertion.getString("source"),
        strings(fields.getJSONArray("items")),
    )
}

private fun authoredNav(plan: JSONObject): NavCommand {
    val nav = plan.getJSONObject("authored").getJSONObject("navigation")
    return NavCommand(nav.getString("destination"), nav.getJSONObject("arguments").getString("from"), "authored")
}

private fun planNav(plan: JSONObject, arm: String): NavCommand {
    val fields = plan.getJSONObject("arms").getJSONObject(arm).getJSONObject("navigation").getJSONObject("view").getJSONObject("plan").getJSONObject("fields")
    return NavCommand(fields.getString("destination"), fields.getJSONObject("arguments").getString("from"), "plan.fields")
}

private fun zipItems(keys: JSONArray, labels: JSONArray): List<Item> {
    return List(keys.length()) { index -> Item(keys.getString(index), labels.getString(index)) }
}

private fun syntheticOracle(): JSONObject {
    val white = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
    white.eraseColor(AndroidColor.WHITE)
    val black = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
    black.eraseColor(AndroidColor.BLACK)
    val whiteCount = nonblank(white)
    val blackCount = nonblank(black)
    return JSONObject()
        .put("whiteNonblank", whiteCount)
        .put("blackNonblank", blackCount)
        .put("passed", whiteCount == 0 && blackCount == 1)
        .put("definition", "any RGB channel below 250, bitmap only")
}

private fun inputJson(command: ListCommand) = JSONObject()
    .put("source", command.source)
    .put("insertionSource", command.insertionSource)
    .put("keys", jsonStrings(command.items.map { it.key }))
    .put("captions", jsonStrings(command.captions))
    .put("insertionKey", command.insertion.key)
    .put("insertionCaption", command.insertion.label)
    .put("paint", "itemColor(key)")
    .put("captionDrawn", false)

private fun navInput(command: NavCommand) = JSONObject()
    .put("source", command.source)
    .put("destination", command.destination)
    .put("from", command.from)
    .put("argumentDrawn", false)

private fun phaseJson(kind: String, realized: JSONArray, placed: JSONObject, command: ListCommand) = JSONObject()
    .put("kind", kind)
    .put("input", inputJson(command))
    .put("realized", realized)
    .put("placed", placed)

private fun fileJson(out: File, file: File, sha: String, bitmap: Bitmap) = JSONObject()
    .put("file", out.toPath().relativize(file.toPath()).toString())
    .put("sha256", sha)
    .put("width", bitmap.width)
    .put("height", bitmap.height)
    .put("nonblank", nonblank(bitmap))

private fun writeAndHash(bitmap: Bitmap, file: File): String {
    writePng(bitmap, file)
    val digest = java.security.MessageDigest.getInstance("SHA-256")
    file.inputStream().use { input ->
        val buffer = ByteArray(8192)
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            digest.update(buffer, 0, read)
        }
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

private fun diffReport(left: Bitmap, right: Bitmap): JSONObject {
    var any = 0
    var over20 = 0
    var maxDelta = 0
    var minX = left.width
    var minY = left.height
    var maxX = -1
    var maxY = -1
    val width = min(left.width, right.width)
    val height = min(left.height, right.height)
    for (y in 0 until height) {
        for (x in 0 until width) {
            val delta = channelDelta(left.getPixel(x, y), right.getPixel(x, y))
            if (delta > 0) {
                any += 1
                if (x < minX) minX = x
                if (y < minY) minY = y
                if (x > maxX) maxX = x
                if (y > maxY) maxY = y
            }
            if (delta > 20) over20 += 1
            if (delta > maxDelta) maxDelta = delta
        }
    }
    val json = JSONObject().put("pixels", width * height).put("deltaOver0", any).put("deltaOver20", over20).put("maxDelta", maxDelta)
    if (any > 0) json.put("box", JSONArray(listOf(minX, minY, maxX, maxY)))
    return json
}

private fun paintBounds(bitmap: Bitmap): JSONObject {
    var count = 0
    var minX = bitmap.width
    var minY = bitmap.height
    var maxX = -1
    var maxY = -1
    for (y in 0 until bitmap.height) {
        for (x in 0 until bitmap.width) {
            val pixel = bitmap.getPixel(x, y)
            if (AndroidColor.red(pixel) == 255 && AndroidColor.green(pixel) == 255 && AndroidColor.blue(pixel) == 255) {
                count += 1
                if (x < minX) minX = x
                if (y < minY) minY = y
                if (x > maxX) maxX = x
                if (y > maxY) maxY = y
            }
        }
    }
    val json = JSONObject().put("count", count)
    if (count > 0) json.put("x", minX).put("y", minY).put("width", maxX - minX + 1).put("height", maxY - minY + 1)
    return json
}

private fun shotDiff(left: Shot, right: Shot) = JSONObject()
    .put("whole", diffReport(left.whole, right.whole))
    .put("crop", diffReport(left.crop, right.crop))
    .put("wholeShaEqual", left.wholeSha == right.wholeSha)
    .put("cropShaEqual", left.cropSha == right.cropSha)

private fun phaseDiffs(left: Map<String, Shot>, right: Map<String, Shot>): JSONObject {
    val json = JSONObject()
    for (phase in left.keys) {
        val other = right[phase] ?: continue
        json.put(phase, shotDiff(left.getValue(phase), other))
    }
    return json
}

private fun armJson(shots: Map<String, Shot>): JSONObject {
    val phases = JSONObject()
    for ((name, shot) in shots) phases.put(name, shot.meta)
    return JSONObject().put("phases", phases)
}

private fun markerReport(compose: Shot, view: Shot) = JSONObject()
    .put("crop", diffReport(compose.crop, view.crop))
    .put("whole", diffReport(compose.whole, view.whole))
    .put("composeWhite", paintBounds(compose.crop))
    .put("viewWhite", paintBounds(view.crop))
    .put("viewLayout", view.meta.opt("mark") ?: JSONObject.NULL)
    .put("composeSha256", compose.cropSha)
    .put("viewSha256", view.cropSha)

private class StableAdapter(private val rows: MutableList<Item>, private val itemHeight: Int) : RecyclerView.Adapter<StableAdapter.Holder>() {
    val binds = mutableListOf<String>()

    init { setHasStableIds(true) }

    class Holder(view: View) : RecyclerView.ViewHolder(view)

    override fun getItemCount(): Int = rows.size

    override fun getItemId(position: Int): Long = stableId(rows[position].key)

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
        val view = View(parent.context)
        view.layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, itemHeight)
        return Holder(view)
    }

    override fun onBindViewHolder(holder: Holder, position: Int) {
        val key = rows[position].key
        holder.itemView.setTag(R.id.item_key, key)
        holder.itemView.setBackgroundColor(itemColor(key))
        binds.add(key)
    }
}

private fun scrollRecycler(recycler: RecyclerView, index: Int, itemHeight: Int) {
    val target = index * itemHeight
    recycler.scrollBy(0, target - recycler.computeVerticalScrollOffset())
    ShadowLooper.idleMainLooper()
}

private fun adapterSnapshot(adapter: StableAdapter, rows: List<Item>): JSONArray {
    val array = JSONArray()
    for (index in rows.indices) {
        array.put(JSONObject()
            .put("key", rows[index].key)
            .put("caption", rows[index].label)
            .put("position", index)
            .put("itemId", adapter.getItemId(index))
            .put("idMatchesKey", adapter.getItemId(index) == stableId(rows[index].key)))
    }
    return array
}

private fun visibleSnapshot(recycler: RecyclerView, rows: List<Item>): JSONArray {
    val array = JSONArray()
    for (index in 0 until recycler.childCount) {
        val child = recycler.getChildAt(index)
        val holder = recycler.getChildViewHolder(child)
        val position = holder.bindingAdapterPosition
        val key = child.getTag(R.id.item_key) as? String ?: ""
        array.put(JSONObject()
            .put("key", key)
            .put("caption", if (position in rows.indices) rows[position].label else JSONObject.NULL)
            .put("position", position)
            .put("itemId", holder.itemId)
            .put("idMatchesKey", key.isNotEmpty() && holder.itemId == stableId(key))
            .put("top", child.top)
            .put("height", child.height))
    }
    return array
}

private fun jsonStrings(values: List<String>): JSONArray {
    val array = JSONArray()
    for (value in values) array.put(value)
    return array
}

private fun seenJson(seen: List<Seen>): JSONArray {
    val array = JSONArray()
    for (item in seen) array.put(JSONObject().put("key", item.key).put("index", item.index).put("offset", item.offset).put("size", item.size))
    return array
}

private fun placedJson(placed: Map<String, IntArray>): JSONObject {
    val json = JSONObject()
    for ((name, rect) in placed) json.put(name, JSONObject().put("x", rect[0]).put("y", rect[1]).put("width", rect[2]).put("height", rect[3]))
    return json
}

private fun trace(nav: NavController): JSONArray {
    val array = JSONArray()
    for (entry in nav.currentBackStack.value) {
        val args = JSONObject()
        val bundle = entry.arguments
        if (bundle != null) {
            for (key in bundle.keySet()) args.put(key, bundle.get(key)?.toString() ?: JSONObject.NULL)
        }
        val destination = entry.destination
        array.put(JSONObject()
            .put("entryId", entry.id)
            .put("graph", destination is NavGraph)
            .put("route", destination.route ?: JSONObject.NULL)
            .put("label", destination.label?.toString() ?: JSONObject.NULL)
            .put("arguments", args))
    }
    return array
}

private fun text(node: JSONObject, key: String): String {
    if (!node.has(key) || node.isNull(key)) return ""
    return node.optString(key)
}

private fun names(stack: JSONArray): List<String> {
    val result = mutableListOf<String>()
    for (index in 0 until stack.length()) {
        val entry = stack.getJSONObject(index)
        if (entry.optBoolean("graph")) continue
        val label = text(entry, "label")
        val route = text(entry, "route")
        val name = when {
            label.isNotEmpty() -> label
            route.isNotEmpty() -> route.substringBefore('/').substringBefore('{').substringBefore('?')
            else -> ""
        }
        if (name.isNotEmpty()) result.add(name)
    }
    return result
}

private fun argumentFrom(stack: JSONArray, destination: String): String? {
    for (index in 0 until stack.length()) {
        val entry = stack.getJSONObject(index)
        if (entry.optBoolean("graph")) continue
        val label = text(entry, "label")
        val route = text(entry, "route")
        val name = if (label.isNotEmpty()) label else route.substringBefore('/').substringBefore('{')
        if (name != destination) continue
        val args = entry.optJSONObject("arguments") ?: continue
        if (args.has("from") && !args.isNull("from")) return args.optString("from")
    }
    return null
}

private fun structural(stack: JSONArray): String {
    val copy = JSONArray(stack.toString())
    for (index in 0 until copy.length()) copy.getJSONObject(index).remove("entryId")
    return copy.toString()
}

private fun destinationId(nav: NavController, name: String): Int {
    for (destination in nav.graph) {
        if (destination.label?.toString() == name) return destination.id
    }
    throw IllegalStateException("no destination labeled $name")
}

private fun keysOf(phase: JSONObject, field: String): List<String> {
    val array = phase.optJSONArray(field) ?: return emptyList()
    return List(array.length()) { array.getJSONObject(it).optString("key") }
}

private fun phase(shots: Map<String, Shot>, name: String) = shots.getValue(name).meta

private fun listChecks(
    authored: ListCommand,
    baselineView: ListCommand,
    mutatedView: ListCommand,
    baselineCompose: Map<String, Shot>,
    baselineEngine: Map<String, Shot>,
    mutatedCompose: Map<String, Shot>,
    mutatedEngine: Map<String, Shot>,
): JSONObject {
    val first = authored.items.first().key
    val last = authored.items.last().key
    val viewFirst = mutatedView.items.first().key
    val viewLast = mutatedView.items.last().key
    val composeBefore = keysOf(phase(baselineCompose, "before"), "realized")
    val composeScrolled = keysOf(phase(baselineCompose, "scrolled"), "realized")
    val viewBefore = keysOf(phase(baselineEngine, "before"), "visible")
    val viewAdapter = keysOf(phase(baselineEngine, "before"), "adapter")
    val mutatedComposeBefore = keysOf(phase(mutatedCompose, "before"), "realized")
    val mutatedViewBefore = keysOf(phase(mutatedEngine, "before"), "visible")
    val mutatedViewAdapter = keysOf(phase(mutatedEngine, "before"), "adapter")
    val repeatCrop = phase(baselineCompose, "repeat").getJSONObject("againstBefore").getJSONObject("crop").getInt("deltaOver20")
    val viewRepeatCrop = phase(baselineEngine, "repeat").getJSONObject("againstBefore").getJSONObject("crop").getInt("deltaOver20")
    val checks = JSONObject()
        .put("composeReadsAuthored", phase(baselineCompose, "before").getJSONObject("input").getString("source") == "authored")
        .put("viewReadsPlanFields", phase(baselineEngine, "before").getJSONObject("input").getString("source") == "plan.fields")
        .put("captionsConstant", authored.captions == mutatedView.captions && authored.insertion.label == mutatedView.insertion.label)
        .put("baselineComposeFirst", first in composeBefore && last !in composeBefore)
        .put("baselineComposeScrolledToLast", last in composeScrolled && first !in composeScrolled)
        .put("baselineViewFirst", baselineView.items.first().key in viewBefore)
        .put("baselineViewLastOffscreen", last !in viewBefore && last in viewAdapter)
        .put("baselineViewStable", phase(baselineEngine, "before").optBoolean("hasStableIds"))
        .put("planKeysComposeUnmoved", first in mutatedComposeBefore && phase(mutatedCompose, "before").getJSONObject("whole").getString("sha256") == phase(baselineCompose, "before").getJSONObject("whole").getString("sha256"))
        .put("planKeysViewMoved", viewFirst in mutatedViewBefore && viewLast in mutatedViewAdapter && viewLast !in mutatedViewBefore && phase(mutatedEngine, "before").getJSONObject("whole").getString("sha256") != phase(baselineEngine, "before").getJSONObject("whole").getString("sha256"))
        .put("composeRepeatCropDeltaOver20", repeatCrop)
        .put("viewRepeatCropDeltaOver20", viewRepeatCrop)
        .put("composeRepeatWholeDeltaOver20", phase(baselineCompose, "repeat").getJSONObject("againstBefore").getJSONObject("whole").getInt("deltaOver20"))
        .put("viewRepeatWholeDeltaOver20", phase(baselineEngine, "repeat").getJSONObject("againstBefore").getJSONObject("whole").getInt("deltaOver20"))
    val identity = checks.optBoolean("baselineComposeFirst") && checks.optBoolean("baselineComposeScrolledToLast") &&
        checks.optBoolean("baselineViewFirst") && checks.optBoolean("baselineViewLastOffscreen") && checks.optBoolean("baselineViewStable")
    return checks.put("identity", identity).put("pixelsAreIdentity", false)
}

private fun navChecks(
    authored: NavCommand,
    baselineView: NavCommand,
    mutatedView: NavCommand,
    baselineCompose: Map<String, Shot>,
    baselineEngine: Map<String, Shot>,
    mutatedCompose: Map<String, Shot>,
    mutatedEngine: Map<String, Shot>,
): JSONObject {
    fun dest(shots: Map<String, Shot>, phaseName: String) = strings(phase(shots, phaseName).getJSONArray("destinations")).lastOrNull()
    fun from(shots: Map<String, Shot>, phaseName: String, destination: String) = argumentFrom(phase(shots, phaseName).getJSONArray("backStack"), destination)
    val checks = JSONObject()
        .put("composeReadsAuthored", phase(baselineCompose, "push").getJSONObject("input").getString("source") == "authored")
        .put("viewReadsPlanFields", phase(baselineEngine, "push").getJSONObject("input").getString("source") == "plan.fields")
        .put("authoredReferenceFixed", phase(mutatedCompose, "push").getJSONObject("input").getString("destination") == authored.destination)
        .put("baselineComposePush", dest(baselineCompose, "push") == authored.destination && from(baselineCompose, "push", authored.destination) == authored.from)
        .put("baselineComposePop", dest(baselineCompose, "pop") == "inbox" && authored.destination !in strings(phase(baselineCompose, "pop").getJSONArray("destinations")))
        .put("baselineViewPush", dest(baselineEngine, "push") == baselineView.destination && from(baselineEngine, "push", baselineView.destination) == baselineView.from)
        .put("baselineViewPop", dest(baselineEngine, "pop") == "inbox")
        .put("planDestinationComposeUnmoved", dest(mutatedCompose, "push") == authored.destination && from(mutatedCompose, "push", authored.destination) == authored.from && phase(mutatedCompose, "push").getJSONObject("whole").getString("sha256") == phase(baselineCompose, "push").getJSONObject("whole").getString("sha256"))
        .put("planDestinationViewMoved", dest(mutatedEngine, "push") == mutatedView.destination && from(mutatedEngine, "push", mutatedView.destination) == mutatedView.from && phase(mutatedEngine, "push").getJSONObject("whole").getString("sha256") != phase(baselineEngine, "push").getJSONObject("whole").getString("sha256"))
        .put("composeRepeatCropDeltaOver20", phase(baselineCompose, "repeat").getJSONObject("againstPush").getJSONObject("crop").getInt("deltaOver20"))
        .put("viewRepeatCropDeltaOver20", phase(baselineEngine, "repeat").getJSONObject("againstPush").getJSONObject("crop").getInt("deltaOver20"))
        .put("composeRepeatWholeDeltaOver20", phase(baselineCompose, "repeat").getJSONObject("againstPush").getJSONObject("whole").getInt("deltaOver20"))
        .put("viewRepeatWholeDeltaOver20", phase(baselineEngine, "repeat").getJSONObject("againstPush").getJSONObject("whole").getInt("deltaOver20"))
        .put("composeRepeatStack", phase(baselineCompose, "repeat").optBoolean("stackMatchesPush"))
        .put("viewRepeatStack", phase(baselineEngine, "repeat").optBoolean("stackMatchesPush"))
    val history = checks.optBoolean("baselineComposePush") && checks.optBoolean("baselineComposePop") &&
        checks.optBoolean("baselineViewPush") && checks.optBoolean("baselineViewPop") &&
        checks.optBoolean("composeRepeatStack") && checks.optBoolean("viewRepeatStack")
    return checks.put("history", history).put("pixelsAreHistory", false)
}
