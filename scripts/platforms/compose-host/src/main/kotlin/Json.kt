// A small JSON writer for the facts: maps, lists, strings, numbers and booleans.

private fun quote(text: String) = buildString {
    append('"')
    for (char in text) {
        when {
            char == '"' -> append("\\\"")
            char == '\\' -> append("\\\\")
            char < ' ' -> append("\\u%04x".format(char.code))
            else -> append(char)
        }
    }
    append('"')
}

fun json(value: Any?, indent: String = ""): String {
    val inner = "$indent "
    return when (value) {
        null -> "null"
        is String -> quote(value)
        is Boolean -> value.toString()
        is Int, is Long -> value.toString()
        is Number -> value.toDouble().let { if (it == Math.floor(it) && !it.isInfinite()) it.toLong().toString() else it.toString() }
        is Map<*, *> -> if (value.isEmpty()) "{}" else value.entries.joinToString(",\n", "{\n", "\n$indent}") {
            "$inner${quote(it.key.toString())}: ${json(it.value, inner)}"
        }
        is List<*> -> if (value.isEmpty()) "[]" else value.joinToString(",\n", "[\n", "\n$indent]") { "$inner${json(it, inner)}" }
        else -> error("no JSON for ${value::class}")
    }
}
