package sh.dui.listnav

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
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
class ListNavTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()
    private val stage = Holder()
    private var composeInstalled = false
    private var composeCaptureFailure: String? = null

    @Test fun listAndNavigation() {
        val out = File(System.getProperty("listnav.out") ?: "evidence")
        out.mkdirs()
        val report = JSONObject()
        val rows = JSONArray()
        report.put("rows", rows)
        try {
            val plan = JSONObject(File(System.getProperty("listnav.plan") ?: "evidence/plan.json").readText())
            report.put("oracle", oracle())
            report.put("pins", plan.getJSONObject("pins"))
            report.put("registry", plan.getString("registry"))
            report.put(
                "classpath",
                JSONObject()
                    .put("recyclerView", classProbe("androidx.recyclerview.widget.RecyclerView"))
                    .put("navController", classProbe("androidx.navigation.NavController"))
                    .put("navHostFragment", classProbe("androidx.navigation.fragment.NavHostFragment"))
                    .put("composeNavigator", classProbe("androidx.navigation.compose.ComposeNavigator")),
            )
            report.put("identityOracle", "LazyListItemInfo.key and RecyclerView.Adapter.getItemId. Crops are not key identity.")
            report.put("historyOracle", "NavController.currentBackStack route, label, and arguments. Crops are not a back stack.")
            rows.put(listRow(out, plan))
            rows.put(navigationRow(out, plan))
            val failed = report.toString().contains("\"harnessError\"") || report.toString().contains("\"stack\"")
            report.put("status", if (failed) "recorded-with-harness-error" else "recorded")
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("listnav status=${report.optString("status")} rows=${rows.length()}")
        }
    }

    private fun listRow(out: File, plan: JSONObject): JSONObject {
        val neutral = planRow(plan, "neutral", "list.items")
        val negative = planRow(plan, "negative", "list.items")
        val row = baseRow(neutral, negative)
        row.put("probe", JSONObject().put("key", PROBE.key).put("item", PROBE.label).put("index", 1).put("inConsumedPlan", false))
        return try {
            val items = itemsOf(neutral.getJSONObject("plan").getJSONObject("fields"))
            val negativeItems = itemsOf(negative.getJSONObject("plan").getJSONObject("fields"))
            val viewports = plan.getJSONArray("viewports")
            val notes = JSONArray()
            val composeBefore = linkedMapOf<Int, Bitmap>()
            val viewBefore = linkedMapOf<Int, Bitmap>()
            for (index in 0 until viewports.length()) {
                val viewport = viewports.getJSONObject(index)
                val width = viewport.getInt("width")
                val height = viewport.getInt("height")
                val density = composeRule.density.density
                val compose = attempt("compose-list") { composeList(out, width, height, density, items, negativeItems) }
                val view = attempt("view-list") { viewList(out, width, height, density, items, negativeItems) }
                compose.crops["before"]?.let { composeBefore[width] = it }
                view.crops["before"]?.let { viewBefore[width] = it }
                plate(out, "plate-list-$width.png", listOfNotNull(compose.crops["before"], view.crops["before"], compose.crops["scrolled"], view.crops["inserted"]))
                notes.put(
                    JSONObject()
                        .put("width", width)
                        .put("height", height)
                        .put("density", density.toDouble())
                        .put("crop", JSONObject().put("xDp", 8).put("yDp", 8).put("widthDp", 100).put("heightDp", 30))
                        .put("compose", compose.json)
                        .put("view", view.json)
                        .put("checks", listChecks(items, compose.json, view.json)),
                )
            }
            row.put("viewports", notes)
            row.put("cropAcrossWidths", across(composeBefore, viewBefore))
            row
        } catch (thrown: Throwable) {
            row.put("harnessError", "${thrown.javaClass.name}: ${thrown.message}")
            row.put("stack", thrown.stackTraceToString())
            row
        }
    }

    private fun navigationRow(out: File, plan: JSONObject): JSONObject {
        val neutral = planRow(plan, "neutral", "navigation.destination")
        val negative = planRow(plan, "negative", "navigation.destination")
        val row = baseRow(neutral, negative)
        return try {
            val destination = neutral.getJSONObject("plan").getJSONObject("fields").getString("destination")
            val arguments = neutral.getJSONObject("plan").getJSONObject("fields").getJSONObject("arguments")
            val alternate = negative.getJSONObject("plan").getJSONObject("fields").getString("destination")
            val alternateArguments = negative.getJSONObject("plan").getJSONObject("fields").getJSONObject("arguments")
            val viewports = plan.getJSONArray("viewports")
            val notes = JSONArray()
            val composeNavigated = linkedMapOf<Int, Bitmap>()
            val viewNavigated = linkedMapOf<Int, Bitmap>()
            for (index in 0 until viewports.length()) {
                val viewport = viewports.getJSONObject(index)
                val width = viewport.getInt("width")
                val height = viewport.getInt("height")
                val density = composeRule.density.density
                val compose = attempt("compose-nav") { composeNav(out, width, height, density, destination, arguments, alternate, alternateArguments) }
                val view = attempt("view-nav") { viewNav(out, width, height, density, destination, arguments, alternate, alternateArguments) }
                compose.crops["navigated"]?.let { composeNavigated[width] = it }
                view.crops["navigated"]?.let { viewNavigated[width] = it }
                plate(out, "plate-nav-$width.png", listOfNotNull(compose.crops["initial"], compose.crops["navigated"], compose.crops["popped"], view.crops["navigated"], view.crops["alternate"]))
                notes.put(
                    JSONObject()
                        .put("width", width)
                        .put("height", height)
                        .put("density", density.toDouble())
                        .put("crop", JSONObject().put("xDp", 8).put("yDp", 8).put("widthDp", 160).put("heightDp", 90))
                        .put("argumentDrawn", false)
                        .put("compose", compose.json)
                        .put("view", view.json)
                        .put("checks", navChecks(destination, arguments, alternate, alternateArguments, compose.json, view.json)),
                )
            }
            row.put("viewports", notes)
            row.put("cropAcrossWidths", across(composeNavigated, viewNavigated))
            row
        } catch (thrown: Throwable) {
            row.put("harnessError", "${thrown.javaClass.name}: ${thrown.message}")
            row.put("stack", thrown.stackTraceToString())
            row
        }
    }

    private fun composeList(out: File, width: Int, height: Int, density: Float, items: List<Item>, negativeItems: List<Item>): Captured {
        openList(width, height, items)
        val crops = linkedMapOf<String, Bitmap>()
        val phases = JSONObject()
        fun read(phase: String) {
            val (bitmap, kind) = captureCompose(width, height)
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(100.0, density), px(30.0, density))
            writePng(cropped, File(out, "list-compose-$width-$phase.png"))
            crops[phase] = cropped
            phases.put(phase, phaseJson(kind, cropped, seenJson(stage.seen), placedJson(stage.placed), jsonStrings(stage.rows.map { it.key })))
        }
        read("before")
        stage.tick += 1
        pump()
        read("repeat")
        phases.getJSONObject("repeat").put("againstBefore", diffJson(compare(crops.getValue("before"), crops.getValue("repeat"))))
        stage.placed.clear()
        scrollCompose(items.last().key)
        read("scrolled")
        stage.placed.clear()
        scrollCompose(items.first().key)
        if (items.isNotEmpty()) stage.rows.add(1.coerceAtMost(stage.rows.size), PROBE)
        pump()
        read("inserted")
        stage.placed.clear()
        scrollCompose(items.last().key)
        read("insertedScrolled")
        stage.placed.clear()
        stage.rows.clear()
        stage.rows.addAll(negativeItems)
        repeat(4) { pump() }
        read("negative")
        return Captured(JSONObject().put("phases", phases).put("kind", phases.getJSONObject("before").getString("kind")), crops)
    }

    private fun viewList(out: File, width: Int, height: Int, density: Float, items: List<Item>, negativeItems: List<Item>): Captured {
        val context = composeRule.activity
        val rows = items.map { it.copy() }.toMutableList()
        val itemHeight = px(28.0, density)
        val adapter = StableAdapter(rows, itemHeight)
        val recycler = RecyclerView(context)
        recycler.layoutManager = LinearLayoutManager(context)
        recycler.setItemViewCacheSize(0)
        recycler.itemAnimator = null
        recycler.adapter = adapter
        recycler.setBackgroundColor(AndroidColor.WHITE)
        val root = FrameLayout(context)
        root.setBackgroundColor(AndroidColor.WHITE)
        val params = FrameLayout.LayoutParams(px(100.0, density), px(30.0, density))
        params.leftMargin = px(8.0, density)
        params.topMargin = px(8.0, density)
        root.addView(recycler, params)
        val crops = linkedMapOf<String, Bitmap>()
        val phases = JSONObject()
        fun read(phase: String) {
            ShadowLooper.idleMainLooper()
            val bitmap = render(root, px(width.toDouble(), density), px(height.toDouble(), density))
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(100.0, density), px(30.0, density))
            writePng(cropped, File(out, "list-view-$width-$phase.png"))
            crops[phase] = cropped
            phases.put(
                phase,
                JSONObject()
                    .put("kind", "view-canvas-draw")
                    .put("nonblank", nonblank(cropped))
                    .put("center", sample(cropped, cropped.width / 2, cropped.height / 2))
                    .put("hasStableIds", adapter.hasStableIds())
                    .put("adapter", adapterSnapshot(adapter, rows))
                    .put("visible", visibleSnapshot(recycler, rows))
                    .put("binds", jsonStrings(adapter.binds.toList()))
                    .put("recycled", jsonStrings(adapter.recycled.toList()))
                    .put("scrollOffset", recycler.computeVerticalScrollOffset())
                    .put("hierarchy", hierarchy(root)),
            )
            adapter.binds.clear()
        }
        read("before")
        read("repeat")
        phases.getJSONObject("repeat").put("againstBefore", diffJson(compare(crops.getValue("before"), crops.getValue("repeat"))))
        adapter.recycled.clear()
        scrollRecycler(recycler, rows.indexOfFirst { it.key == items.last().key }.coerceAtLeast(0), itemHeight)
        read("scrolled")
        scrollRecycler(recycler, 0, itemHeight)
        val insertAt = 1.coerceAtMost(rows.size)
        rows.add(insertAt, PROBE)
        adapter.notifyItemInserted(insertAt)
        read("inserted")
        adapter.recycled.clear()
        scrollRecycler(recycler, rows.indexOfFirst { it.key == items.last().key }.coerceAtLeast(0), itemHeight)
        read("insertedScrolled")
        val removed = rows.size
        rows.clear()
        rows.addAll(negativeItems)
        adapter.notifyDataSetChanged()
        root.forceLayout()
        recycler.forceLayout()
        scrollRecycler(recycler, 0, itemHeight)
        read("negative")
        phases.getJSONObject("negative").put("removedFromNeutral", removed)
        return Captured(JSONObject().put("phases", phases), crops)
    }

    private fun composeNav(
        out: File,
        width: Int,
        height: Int,
        density: Float,
        destination: String,
        arguments: JSONObject,
        alternate: String,
        alternateArguments: JSONObject,
    ): Captured {
        val crops = linkedMapOf<String, Bitmap>()
        val phases = JSONObject()
        val nav = openNav(width, height)
        fun read(phase: String) {
            val (bitmap, kind) = captureCompose(width, height)
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(160.0, density), px(90.0, density))
            writePng(cropped, File(out, "nav-compose-$width-$phase.png"))
            crops[phase] = cropped
            phases.put(
                phase,
                JSONObject()
                    .put("kind", kind)
                    .put("nonblank", nonblank(cropped))
                    .put("center", sample(cropped, cropped.width / 2, cropped.height / 2))
                    .put("backStack", trace(nav))
                    .put("destinations", jsonStrings(names(trace(nav)))),
            )
        }
        read("initial")
        composeRule.runOnIdle { nav.navigate(routeOf(destination, arguments)) }
        pump()
        read("navigated")
        composeRule.runOnIdle { nav.popBackStack() }
        pump()
        read("popped")
        composeRule.runOnIdle { nav.navigate(routeOf(destination, arguments)) }
        pump()
        read("repeat")
        phases.getJSONObject("repeat").put("againstNavigated", diffJson(compare(crops.getValue("navigated"), crops.getValue("repeat"))))
        phases.getJSONObject("repeat").put("stackMatchesNavigated", structural(phases.getJSONObject("navigated").getJSONArray("backStack")) == structural(phases.getJSONObject("repeat").getJSONArray("backStack")))
        val alternateNav = openNav(width, height)
        composeRule.runOnIdle { alternateNav.navigate(routeOf(alternate, alternateArguments)) }
        pump()
        val (bitmap, kind) = captureCompose(width, height)
        val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(160.0, density), px(90.0, density))
        writePng(cropped, File(out, "nav-compose-$width-alternate.png"))
        crops["alternate"] = cropped
        phases.put(
            "alternate",
            JSONObject()
                .put("kind", kind)
                .put("nonblank", nonblank(cropped))
                .put("center", sample(cropped, cropped.width / 2, cropped.height / 2))
                .put("route", routeOf(alternate, alternateArguments))
                .put("backStack", trace(alternateNav))
                .put("destinations", jsonStrings(names(trace(alternateNav)))),
        )
        return Captured(JSONObject().put("phases", phases), crops)
    }

    private fun viewNav(
        out: File,
        width: Int,
        height: Int,
        density: Float,
        destination: String,
        arguments: JSONObject,
        alternate: String,
        alternateArguments: JSONObject,
    ): Captured {
        val session = ViewNavSession(density, width, height)
        val crops = linkedMapOf<String, Bitmap>()
        val phases = JSONObject()
        fun read(phase: String, current: ViewNavSession) {
            val bitmap = current.draw()
            val cropped = crop(bitmap, px(8.0, density), px(8.0, density), px(160.0, density), px(90.0, density))
            writePng(cropped, File(out, "nav-view-$width-$phase.png"))
            crops[phase] = cropped
            phases.put(
                phase,
                JSONObject()
                    .put("kind", "view-canvas-draw")
                    .put("nonblank", nonblank(cropped))
                    .put("center", sample(cropped, cropped.width / 2, cropped.height / 2))
                    .put("backStack", trace(current.nav))
                    .put("destinations", jsonStrings(names(trace(current.nav))))
                    .put("fragmentArguments", current.fragmentArguments())
                    .put("hierarchy", hierarchy(current.root)),
            )
        }
        read("initial", session)
        session.go(destination, arguments)
        read("navigated", session)
        session.pop()
        read("popped", session)
        session.go(destination, arguments)
        read("repeat", session)
        phases.getJSONObject("repeat").put("againstNavigated", diffJson(compare(crops.getValue("navigated"), crops.getValue("repeat"))))
        phases.getJSONObject("repeat").put("stackMatchesNavigated", structural(phases.getJSONObject("navigated").getJSONArray("backStack")) == structural(phases.getJSONObject("repeat").getJSONArray("backStack")))
        val other = ViewNavSession(density, width, height)
        other.go(alternate, alternateArguments)
        read("alternate", other)
        return Captured(JSONObject().put("phases", phases), crops)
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
        if (prior != null) {
            return drawComposeContent(widthPx, heightPx) to "compose-view-draw-after-prior-$prior"
        }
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

    private fun attempt(engine: String, block: () -> Captured): Captured {
        return try {
            block()
        } catch (thrown: Throwable) {
            Captured(
                JSONObject()
                    .put("engine", engine)
                    .put("error", "${thrown.javaClass.name}: ${thrown.message}")
                    .put("stack", thrown.stackTraceToString()),
                emptyMap(),
            )
        }
    }

    private fun pump() {
        composeRule.waitForIdle()
        ShadowLooper.idleMainLooper()
        composeRule.waitForIdle()
    }

    private class Captured(val json: JSONObject, val crops: Map<String, Bitmap>)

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

        fun go(destination: String, arguments: JSONObject) {
            val id = destinationId(nav, destination)
            val bundle = Bundle()
            if (arguments.has("from") && !arguments.isNull("from")) bundle.putString("from", arguments.getString("from"))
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
                array.put(
                    JSONObject()
                        .put("class", fragment.javaClass.name)
                        .put("viewLabel", label ?: JSONObject.NULL)
                        .put("arguments", args),
                )
            }
            return array
        }
    }

    companion object {
        private val PROBE = Item("e", "Epsilon")
    }
}

private class StableAdapter(private val rows: MutableList<Item>, private val itemHeight: Int) : RecyclerView.Adapter<StableAdapter.Holder>() {
    val binds = mutableListOf<String>()
    val recycled = mutableListOf<String>()

    init { setHasStableIds(true) }

    class Holder(view: View) : RecyclerView.ViewHolder(view) {
        var key: String = ""
    }

    override fun getItemCount(): Int = rows.size

    override fun getItemId(position: Int): Long = stableId(rows[position].key)

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
        val view = View(parent.context)
        view.layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, itemHeight)
        return Holder(view)
    }

    override fun onBindViewHolder(holder: Holder, position: Int) {
        val key = rows[position].key
        holder.key = key
        holder.itemView.setTag(R.id.item_key, key)
        holder.itemView.setBackgroundColor(itemColor(key))
        binds.add(key)
    }

    override fun onViewRecycled(holder: Holder) {
        if (holder.key.isNotEmpty()) recycled.add(holder.key)
        holder.key = ""
    }
}

private fun scrollRecycler(recycler: RecyclerView, index: Int, itemHeight: Int) {
    val target = index * itemHeight
    val delta = target - recycler.computeVerticalScrollOffset()
    recycler.scrollBy(0, delta)
    ShadowLooper.idleMainLooper()
}

private fun adapterSnapshot(adapter: StableAdapter, rows: List<Item>): JSONArray {
    val array = JSONArray()
    for (index in rows.indices) {
        array.put(
            JSONObject()
                .put("key", rows[index].key)
                .put("position", index)
                .put("itemId", adapter.getItemId(index))
                .put("idMatchesKey", adapter.getItemId(index) == stableId(rows[index].key)),
        )
    }
    return array
}

private fun visibleSnapshot(recycler: RecyclerView, rows: List<Item>): JSONArray {
    val array = JSONArray()
    for (index in 0 until recycler.childCount) {
        val child = recycler.getChildAt(index)
        val holder = recycler.getChildViewHolder(child)
        val position = holder.bindingAdapterPosition
        val key = child.getTag(R.id.item_key) as? String ?: if (position in rows.indices) rows[position].key else ""
        array.put(
            JSONObject()
                .put("key", key)
                .put("position", position)
                .put("itemId", holder.itemId)
                .put("idMatchesKey", key.isNotEmpty() && holder.itemId == stableId(key))
                .put("top", child.top)
                .put("height", child.height)
                .put("holderIdentity", System.identityHashCode(holder)),
        )
    }
    return array
}

private fun planRow(plan: JSONObject, arm: String, id: String): JSONObject {
    val rows = plan.getJSONObject(arm).getJSONArray("rows")
    for (index in 0 until rows.length()) {
        val row = rows.getJSONObject(index)
        if (row.getString("id") == id) return row
    }
    throw IllegalArgumentException("missing $arm $id")
}

private fun baseRow(neutral: JSONObject, negative: JSONObject) = JSONObject()
    .put("id", neutral.getString("id"))
    .put("operation", neutral.getJSONObject("plan").getString("operation"))
    .put("assertion", neutral.getString("assertion"))
    .put("negativeTwin", neutral.getString("negative"))
    .put("source", neutral.getJSONObject("fact").getJSONObject("source"))
    .put("consumed", neutral.getJSONObject("plan").getJSONObject("fields"))
    .put("loss", neutral.getJSONObject("plan").getJSONArray("diagnostics"))
    .put("negativePlan", JSONObject()
        .put("operation", negative.getJSONObject("plan").getString("operation"))
        .put("consumed", negative.getJSONObject("plan").getJSONObject("fields"))
        .put("assertion", negative.getString("assertion")))

private fun itemsOf(fields: JSONObject): List<Item> {
    val keys = strings(fields.getJSONArray("keys"))
    val labels = strings(fields.getJSONArray("items"))
    return keys.zip(labels).map { Item(it.first, it.second) }
}

private fun jsonStrings(values: List<String>): JSONArray {
    val array = JSONArray()
    for (value in values) array.put(value)
    return array
}

private fun seenJson(seen: List<Seen>): JSONArray {
    val array = JSONArray()
    for (item in seen) {
        array.put(JSONObject().put("key", item.key).put("index", item.index).put("offset", item.offset).put("size", item.size))
    }
    return array
}

private fun placedJson(placed: Map<String, IntArray>): JSONObject {
    val json = JSONObject()
    for ((name, rect) in placed) {
        json.put(name, JSONObject().put("x", rect[0]).put("y", rect[1]).put("width", rect[2]).put("height", rect[3]))
    }
    return json
}

private fun phaseJson(kind: String, cropped: Bitmap, realized: JSONArray, placed: JSONObject, modelKeys: JSONArray) = JSONObject()
    .put("kind", kind)
    .put("nonblank", nonblank(cropped))
    .put("center", sample(cropped, cropped.width / 2, cropped.height / 2))
    .put("realized", realized)
    .put("placed", placed)
    .put("modelKeys", modelKeys)
    .put("modelKeysRole", "input")

private fun trace(nav: NavController): JSONArray {
    val array = JSONArray()
    for (entry in nav.currentBackStack.value) {
        val args = JSONObject()
        val bundle = entry.arguments
        if (bundle != null) {
            for (key in bundle.keySet()) args.put(key, bundle.get(key)?.toString() ?: JSONObject.NULL)
        }
        val destination = entry.destination
        array.put(
            JSONObject()
                .put("entryId", entry.id)
                .put("destinationId", destination.id)
                .put("graph", destination is NavGraph)
                .put("route", destination.route ?: JSONObject.NULL)
                .put("label", destination.label?.toString() ?: JSONObject.NULL)
                .put("displayName", destination.displayName)
                .put("arguments", args),
        )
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

private fun argument(stack: JSONArray, destination: String, key: String): String? {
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
        if (name != destination) continue
        val args = entry.optJSONObject("arguments") ?: continue
        if (args.has(key) && !args.isNull(key)) return args.optString(key)
    }
    return null
}

private fun structural(stack: JSONArray): String {
    val copy = JSONArray(stack.toString())
    for (index in 0 until copy.length()) copy.getJSONObject(index).remove("entryId")
    return copy.toString()
}

private fun routeOf(destination: String, arguments: JSONObject): String {
    if (arguments.has("from") && !arguments.isNull("from") && arguments.optString("from").isNotEmpty()) {
        return "$destination/${arguments.getString("from")}"
    }
    return destination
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

private fun indexOfKey(phase: JSONObject, field: String, key: String): Int? {
    val array = phase.optJSONArray(field) ?: return null
    for (index in 0 until array.length()) {
        val item = array.getJSONObject(index)
        if (item.optString("key") == key) return if (item.has("index")) item.getInt("index") else item.optInt("position")
    }
    return null
}

private fun idOfKey(phase: JSONObject, key: String): Long? {
    val array = phase.optJSONArray("adapter") ?: return null
    for (index in 0 until array.length()) {
        val item = array.getJSONObject(index)
        if (item.optString("key") == key) return item.getLong("itemId")
    }
    return null
}

private fun listChecks(items: List<Item>, compose: JSONObject, view: JSONObject): JSONObject {
    val checks = JSONObject()
    if (!compose.has("phases") || !view.has("phases")) {
        return checks.put("identity", false).put("reason", "missing phases")
    }
    val first = items.first().key
    val last = items.last().key
    val composePhases = compose.getJSONObject("phases")
    val viewPhases = view.getJSONObject("phases")
    val composeBefore = keysOf(composePhases.getJSONObject("before"), "realized")
    val composeScrolled = keysOf(composePhases.getJSONObject("scrolled"), "realized")
    val composeInsertedScroll = keysOf(composePhases.getJSONObject("insertedScrolled"), "realized")
    val composeNegative = keysOf(composePhases.getJSONObject("negative"), "realized")
    val viewBefore = keysOf(viewPhases.getJSONObject("before"), "visible")
    val viewScrolled = keysOf(viewPhases.getJSONObject("scrolled"), "visible")
    val viewInsertedScroll = keysOf(viewPhases.getJSONObject("insertedScrolled"), "visible")
    val viewNegative = keysOf(viewPhases.getJSONObject("negative"), "visible")
    val beforeIds = items.associate { it.key to idOfKey(viewPhases.getJSONObject("before"), it.key) }
    val insertedIds = items.associate { it.key to idOfKey(viewPhases.getJSONObject("inserted"), it.key) }
    val idsStable = items.all { beforeIds[it.key] != null && beforeIds[it.key] == insertedIds[it.key] }
    val composeLastBefore = indexOfKey(composePhases.getJSONObject("scrolled"), "realized", last)
    val composeLastAfter = indexOfKey(composePhases.getJSONObject("insertedScrolled"), "realized", last)
    val viewLastBefore = indexOfKey(viewPhases.getJSONObject("scrolled"), "adapter", last)
    val viewLastAfter = indexOfKey(viewPhases.getJSONObject("insertedScrolled"), "adapter", last)
    val offscreenViewId = idOfKey(viewPhases.getJSONObject("before"), last)
    val repeat = composePhases.getJSONObject("repeat").getJSONObject("againstBefore").getInt("deltaOver20")
    val viewRepeat = viewPhases.getJSONObject("repeat").getJSONObject("againstBefore").getInt("deltaOver20")
    checks.put("composeFirstRealizedBefore", first in composeBefore)
    checks.put("composeLastUnrealizedBefore", last !in composeBefore)
    checks.put("composeLastRealizedAfterScroll", last in composeScrolled && first !in composeScrolled)
    checks.put("composeLastKeySurvivesInsert", last in composeInsertedScroll && composeLastBefore != null && composeLastAfter != null && composeLastAfter > composeLastBefore)
    checks.put("composeNegativeEmpty", composeNegative.isEmpty())
    checks.put("viewFirstVisibleBefore", first in viewBefore)
    checks.put("viewLastNotVisibleBefore", last !in viewBefore)
    checks.put("viewLastIdKnownWhileOffscreen", offscreenViewId == stableId(last))
    checks.put("viewLastVisibleAfterScroll", last in viewScrolled)
    checks.put("viewStableIdsUnchanged", idsStable && viewPhases.getJSONObject("before").optBoolean("hasStableIds"))
    checks.put("viewLastPositionIncreases", viewLastBefore != null && viewLastAfter != null && viewLastAfter > viewLastBefore)
    checks.put("viewInsertedKey", idOfKey(viewPhases.getJSONObject("inserted"), PROBE_KEY) == stableId(PROBE_KEY))
    checks.put("viewNegativeEmpty", viewNegative.isEmpty() && viewPhases.getJSONObject("negative").getJSONArray("adapter").length() == 0)
    checks.put("composeRepeatDeltaOver20", repeat)
    checks.put("viewRepeatDeltaOver20", viewRepeat)
    val identity = checks.optBoolean("composeFirstRealizedBefore") &&
        checks.optBoolean("composeLastUnrealizedBefore") &&
        checks.optBoolean("composeLastRealizedAfterScroll") &&
        checks.optBoolean("composeLastKeySurvivesInsert") &&
        checks.optBoolean("composeNegativeEmpty") &&
        checks.optBoolean("viewFirstVisibleBefore") &&
        checks.optBoolean("viewLastNotVisibleBefore") &&
        checks.optBoolean("viewLastIdKnownWhileOffscreen") &&
        checks.optBoolean("viewLastVisibleAfterScroll") &&
        checks.optBoolean("viewStableIdsUnchanged") &&
        checks.optBoolean("viewLastPositionIncreases") &&
        checks.optBoolean("viewInsertedKey") &&
        checks.optBoolean("viewNegativeEmpty")
    return checks.put("identity", identity).put("pixelsAreIdentity", false)
}

private const val PROBE_KEY = "e"

private fun navChecks(
    destination: String,
    arguments: JSONObject,
    alternate: String,
    alternateArguments: JSONObject,
    compose: JSONObject,
    view: JSONObject,
): JSONObject {
    val checks = JSONObject()
    if (!compose.has("phases") || !view.has("phases")) return checks.put("history", false)
    val from = arguments.optString("from")
    val alternateFrom = alternateArguments.optString("from")
    fun phase(engine: JSONObject, name: String) = engine.getJSONObject("phases").getJSONObject(name)
    fun dests(engine: JSONObject, name: String) = strings(phase(engine, name).getJSONArray("destinations"))
    checks.put("composeInitial", dests(compose, "initial").lastOrNull())
    checks.put("composeNavigated", dests(compose, "navigated").lastOrNull())
    checks.put("composePopped", dests(compose, "popped").lastOrNull())
    checks.put("composeArgument", argument(phase(compose, "navigated").getJSONArray("backStack"), destination, "from"))
    checks.put("composeRepeatStack", phase(compose, "repeat").optBoolean("stackMatchesNavigated"))
    checks.put("composeAlternate", dests(compose, "alternate").lastOrNull())
    checks.put("composeAlternateArgument", argument(phase(compose, "alternate").getJSONArray("backStack"), alternate, "from"))
    checks.put("viewInitial", dests(view, "initial").lastOrNull())
    checks.put("viewNavigated", dests(view, "navigated").lastOrNull())
    checks.put("viewPopped", dests(view, "popped").lastOrNull())
    checks.put("viewArgument", argument(phase(view, "navigated").getJSONArray("backStack"), destination, "from"))
    checks.put("viewRepeatStack", phase(view, "repeat").optBoolean("stackMatchesNavigated"))
    checks.put("viewAlternate", dests(view, "alternate").lastOrNull())
    checks.put("viewAlternateArgument", argument(phase(view, "alternate").getJSONArray("backStack"), alternate, "from"))
    checks.put("composeRepeatDeltaOver20", phase(compose, "repeat").getJSONObject("againstNavigated").getInt("deltaOver20"))
    checks.put("viewRepeatDeltaOver20", phase(view, "repeat").getJSONObject("againstNavigated").getInt("deltaOver20"))
    val history = checks.optString("composeInitial") == "inbox" &&
        checks.optString("composeNavigated") == destination &&
        checks.optString("composeArgument") == from &&
        checks.optString("composePopped") == "inbox" &&
        destination !in dests(compose, "popped") &&
        checks.optBoolean("composeRepeatStack") &&
        checks.optString("composeAlternate") == alternate &&
        checks.optString("composeAlternateArgument") == alternateFrom &&
        checks.optString("viewInitial") == "inbox" &&
        checks.optString("viewNavigated") == destination &&
        checks.optString("viewArgument") == from &&
        checks.optString("viewPopped") == "inbox" &&
        destination !in dests(view, "popped") &&
        checks.optBoolean("viewRepeatStack") &&
        checks.optString("viewAlternate") == alternate &&
        checks.optString("viewAlternateArgument") == alternateFrom
    return checks.put("history", history).put("pixelsAreHistory", false)
}

private fun across(compose: Map<Int, Bitmap>, view: Map<Int, Bitmap>): JSONObject {
    val json = JSONObject()
    val widths = compose.keys.sorted()
    if (widths.size >= 2 && view.containsKey(widths[0]) && view.containsKey(widths[1])) {
        json.put("compose", diffJson(compare(compose.getValue(widths[0]), compose.getValue(widths[1]))))
        json.put("view", diffJson(compare(view.getValue(widths[0]), view.getValue(widths[1]))))
        json.put("widths", JSONArray(listOf(widths[0], widths[1])))
    }
    if (widths.isNotEmpty() && view.containsKey(widths[0])) {
        json.put("viewAgainstCompose", diffJson(compare(compose.getValue(widths[0]), view.getValue(widths[0]))))
    }
    return json
}

private fun plate(out: File, name: String, bitmaps: List<Bitmap>) {
    if (bitmaps.isEmpty()) return
    val height = bitmaps.maxOf { it.height }
    val width = bitmaps.sumOf { it.width }
    val image = Bitmap.createBitmap(width.coerceAtLeast(1), height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
    image.eraseColor(AndroidColor.WHITE)
    val canvas = Canvas(image)
    var left = 0
    for (bitmap in bitmaps) {
        canvas.drawBitmap(bitmap, left.toFloat(), 0f, null)
        left += bitmap.width
    }
    writePng(image, File(out, name))
}
