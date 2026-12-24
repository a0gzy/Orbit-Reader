package dev.orbit.reader.stats

// Arithmetic of the pile of books: how thick they are and how unevenly they lie. No Android here.

/**
 * Heights of the books that together fill `total`: in proportion to the time, but no book is thinner than its line of
 * text and none so thick that it is a wall. What the thin ones take and the thick ones leave goes to the others.
 */
fun spineHeights(times: List<Double>, total: Float, least: Float, most: Float): List<Float> {
    if (times.isEmpty()) return emptyList()
    val heights = FloatArray(times.size)
    var free = total
    var sum = times.sumOf { it.coerceAtLeast(0.0) }
    val open = times.indices.toMutableList()
    while (open.isNotEmpty()) {
        fun fair(index: Int) = if (sum <= 0) free / open.size else (times[index].coerceAtLeast(0.0) / sum * free).toFloat()
        // The thin ones first: they take from the rest, and only then it is known who is too thick.
        val thin = open.filter { fair(it) < least }
        val set = thin.ifEmpty { open.filter { fair(it) > most } }
        if (set.isEmpty()) {
            for (index in open) heights[index] = fair(index)
            break
        }
        val value = if (thin.isEmpty()) most else least
        for (index in set) {
            heights[index] = value
            free -= value
            sum -= times[index].coerceAtLeast(0.0)
        }
        open -= set.toSet()
        free = free.coerceAtLeast(0f)
    }
    return heights.toList()
}

/** A number that stays the same for a name on every device and after every start. */
fun spineHash(text: String): Int {
    var hash = -2128831035
    for (char in text) hash = (hash xor char.code) * 16777619
    hash = hash xor (hash ushr 15)
    hash *= -2048144789
    return (hash xor (hash ushr 13)) and Int.MAX_VALUE
}
