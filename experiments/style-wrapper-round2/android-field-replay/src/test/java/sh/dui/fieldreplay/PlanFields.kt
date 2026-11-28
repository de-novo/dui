package sh.dui.fieldreplay

import org.json.JSONArray
import org.json.JSONObject

/** Records each top-level plan field the drawer actually reads. */
internal class PlanFields(private val raw: JSONObject) {
    val used: MutableList<String> = mutableListOf()

    fun keys(): List<String> = raw.keys().asSequence().toList()

    private fun mark(name: String) {
        if (name !in used) used += name
    }

    fun string(name: String): String {
        mark(name)
        return raw.getString(name)
    }

    fun int(name: String): Int {
        mark(name)
        return raw.getInt(name)
    }

    fun bool(name: String): Boolean {
        mark(name)
        return raw.getBoolean(name)
    }

    fun array(name: String): JSONArray {
        mark(name)
        return raw.getJSONArray(name)
    }

    fun obj(name: String): JSONObject {
        mark(name)
        return raw.getJSONObject(name)
    }
}
