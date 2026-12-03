package sh.dui.render

import android.app.Application
import org.json.JSONObject
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.charset.StandardCharsets
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

class DuiRenderApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        AndroidMeasureServer.ensureStarted()
    }
}

/** Loopback JSON-lines measurement server bridged by adb forward. It is explicit
 * verification tooling and performs no work in the production dui path. */
object AndroidMeasureServer {
    private const val Port = 38172
    private val started = AtomicBoolean(false)

    fun ensureStarted() {
        if (!started.compareAndSet(false, true)) return
        thread(name = "dui-android-measurer", isDaemon = true) {
            val server = ServerSocket(Port, 16, InetAddress.getByName("127.0.0.1"))
            while (true) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                thread(name = "dui-android-measurer-client", isDaemon = true) {
                    runCatching { handle(socket) }
                    runCatching { socket.close() }
                }
            }
        }
    }

    private fun optionalDouble(json: JSONObject, name: String): Double? =
        if (json.has(name) && !json.isNull(name)) json.optDouble(name) else null

    private fun handle(socket: Socket) {
        val reader = BufferedReader(InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8))
        val writer = BufferedWriter(OutputStreamWriter(socket.getOutputStream(), StandardCharsets.UTF_8))
        while (true) {
            val line = reader.readLine() ?: break
            val response = runCatching {
                val request = JSONObject(line)
                val style = request.optJSONObject("style") ?: JSONObject()
                val font = style.optJSONObject("font") ?: JSONObject()
                val measured = AndroidTextMeasure.measureLayoutText(
                    input = request.optString("text"),
                    family = font.optString("family", "sans-serif"),
                    size = font.optDouble("size", 16.0),
                    weight = font.optDouble("weight", 400.0),
                    italic = font.optBoolean("italic", false),
                    letterSpacing = font.optDouble("letterSpacing", 0.0),
                    explicitLineHeight = optionalDouble(style, "lineHeight"),
                    whiteSpace = style.optString("whiteSpace", "normal"),
                    availableWidth = optionalDouble(request, "availableWidth"),
                )
                JSONObject()
                    .put("width", measured.width)
                    .put("height", measured.height)
                    .put("ascent", measured.ascent)
                    .put("missingGlyphs", measured.missingGlyphs)
            }.getOrElse {
                JSONObject().put("width", 0.0).put("height", 0.0).put("ascent", 0.0).put("missingGlyphs", 0)
            }
            writer.write(response.toString())
            writer.newLine()
            writer.flush()
        }
    }
}
