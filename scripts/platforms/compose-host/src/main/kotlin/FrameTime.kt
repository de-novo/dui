// The time that a scene's coroutines wait in. A picture is drawn at made-up frame times, faster
// or slower than a clock. With `Dispatchers.Unconfined` a `delay` waits on the machine's clock
// instead, and resumes on another thread: how much of it a picture shows then depends on how
// busy the machine is. Here a delay ends with the frame whose time it has reached.
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Delay
import kotlinx.coroutines.DisposableHandle
import kotlinx.coroutines.InternalCoroutinesApi
import kotlin.coroutines.CoroutineContext

private const val NANOS_PER_MS = 1_000_000L

/** Runs coroutines at once on the thread that draws, and their delays by the frames' time. */
@OptIn(InternalCoroutinesApi::class)
class FrameTime : CoroutineDispatcher(), Delay {
    private class Wait(val until: Long, val resume: () -> Unit)

    private var now = 0L
    private val waits = mutableListOf<Wait>()

    override fun isDispatchNeeded(context: CoroutineContext) = false

    override fun dispatch(context: CoroutineContext, block: Runnable) = block.run()

    override fun scheduleResumeAfterDelay(timeMillis: Long, continuation: CancellableContinuation<Unit>) {
        val handle = wait(timeMillis) { with(continuation) { resumeUndispatched(Unit) } }
        continuation.invokeOnCancellation { handle.dispose() }
    }

    override fun invokeOnTimeout(timeMillis: Long, block: Runnable, context: CoroutineContext) =
        wait(timeMillis) { block.run() }

    private fun wait(timeMillis: Long, resume: () -> Unit): DisposableHandle {
        val wait = Wait(now + timeMillis.coerceAtMost(Long.MAX_VALUE / NANOS_PER_MS / 2) * NANOS_PER_MS, resume)
        waits.add(wait)
        return DisposableHandle { waits.remove(wait) }
    }

    /** Moves on to the time of a frame and ends the delays it has reached, the earliest first. */
    fun moveTo(nanos: Long) {
        now = nanos
        while (true) {
            val due = waits.filter { it.until <= nanos }.minByOrNull { it.until } ?: return
            waits.remove(due)
            due.resume()
        }
    }
}
