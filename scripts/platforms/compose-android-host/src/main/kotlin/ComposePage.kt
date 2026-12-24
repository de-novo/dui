package dui.host

import android.content.Context
import android.view.View
import android.widget.FrameLayout
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.AndroidUiDispatcher
import androidx.compose.ui.platform.ComposeView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.findViewTreeLifecycleOwner
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import kotlin.coroutines.ContinuationInterceptor

/** What an activity gives its views: a life that has begun, and a place for their state. */
private class Life : SavedStateRegistryOwner {
    private val registry = LifecycleRegistry.createUnsafe(this)
    private val controller = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = registry
    override val savedStateRegistry: SavedStateRegistry get() = controller.savedStateRegistry

    init {
        controller.performRestore(null)
        registry.currentState = Lifecycle.State.RESUMED
    }
}

/**
 * Compose has one dispatcher for the process. A page that closes takes its messages with it, and
 * the dispatcher would wait for them: no effect of a later page would start.
 */
private fun awakenEffects() {
    val dispatcher = checkNotNull(AndroidUiDispatcher.Main[ContinuationInterceptor])
    for (waiting in listOf("scheduledTrampolineDispatch", "scheduledFrameDispatch")) Hidden.write(dispatcher, waiting, false)
}

/** The room of a composable. The page around it gets its life before the first one starts. */
private class Room(context: Context) : FrameLayout(context) {
    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (rootView.findViewTreeLifecycleOwner() != null) return
        awakenEffects()
        val life = Life()
        rootView.setViewTreeLifecycleOwner(life)
        rootView.setViewTreeSavedStateRegistryOwner(life)
    }
}

/** A view that holds a composable. */
internal fun composed(context: Context, content: @Composable () -> Unit): View =
    Room(context).apply { addView(ComposeView(context).apply { setContent(content) }) }

object ComposeCases {
    /** The cases of StyleCases.kt, each in its states. */
    @JvmStatic
    fun all(): List<Any> = styleCases.map { case ->
        Spec("style", case.source) { context, _ -> composed(context, case.build) }
            .variant(case.name)
            .states(case.states.joinToString(","))
            .tree(case.tree)
    }
}
