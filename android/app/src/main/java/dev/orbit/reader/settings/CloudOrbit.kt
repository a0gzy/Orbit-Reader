package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReportQuery
import dev.orbit.reader.core.ReportSpan
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.localDay
import dev.orbit.reader.data.named
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Weighty
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.deviceNames
import kotlin.math.PI
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// The picture of the exchange: the cloud in the middle, and the devices that read together hang like planets on its orbit.

/** A device on the orbit: this one, or one whose reading came through a cloud. */
@Immutable
internal data class Device(val name: String, val sign: String, val own: Boolean)

private const val DESK = "M5.5 5.5H18.5V15.5H5.5ZM3 19H21"
private const val TABLET = "M5.5 4H18.5V20H5.5ZM10.8 17H13.2"
private const val PHONE = "M8 3.5H16V20.5H8ZM11.2 17.5H12.8"

/** The devices by their ids, this one first; more than fit on the orbit are left out. */
internal fun devicesOf(ids: List<Pair<String, Boolean>>, tablet: Boolean): List<Device> {
    val names = deviceNames(ids)
    val own = Device(if (tablet) t("app.cloud.this.tablet") else t("app.cloud.this.phone"), if (tablet) TABLET else PHONE, own = true)
    // Of another Android nobody knows whether it is a phone: beside a tablet it mostly is one.
    val others = ids.filter { !it.second }.map { (id, _) ->
        Device(names[id].orEmpty().replaceFirstChar { it.lowercase() }, if (id.startsWith("desktop")) DESK else if (tablet) PHONE else TABLET, own = false)
    }
    return (listOf(own) + others).take(5)
}

@Composable
internal fun rememberDevices(library: OrbitLibrary, news: Int): List<Device> {
    // The smallest width counts the bars of the system, too: without them a small tablet would be taken for a phone.
    val tablet = LocalConfiguration.current.let { maxOf(minOf(it.screenWidthDp, it.screenHeightDp), it.smallestScreenWidthDp) >= 600 }
    val devices by produceState(devicesOf(emptyList(), tablet), library, news, tablet) {
        value = devicesOf(withContext(Dispatchers.IO) {
            val day = localDay()
            runCatching { library.readingReport(ReportQuery(ReportSpan.ALL, day, day, null, false)).devices.map { it.device to it.own } }.getOrDefault(emptyList())
        }, tablet)
    }
    return devices
}

/** Where a device hangs, as a part of the turn: this one at the left below, as on the PC, the others in equal steps after it. */
internal fun devicePlace(at: Int, count: Int): Float = (0.695f + at / count.toFloat()) % 1f

/**
 * The orbit is dashed as long as nothing is connected, and while something is exchanged the lamp goes round it. After a round that went wrong the
 * disc is dark. A press sends an exchange off.
 */
@Composable
internal fun CloudOrbit(cloud: Cloud, devices: List<Device>, wide: Dp, high: Dp) {
    val look = LocalLook.current
    val on = cloud.signedIn && !cloud.refused
    val wrong = on && !cloud.syncing && exchangeWrong(cloud.failed, cloud.went)
    val way = remember { Animatable(0f) }
    LaunchedEffect(cloud.syncing, look.still) {
        if (cloud.syncing && !look.still) while (true) {
            way.snapTo(0f)
            way.animateTo(1f, tween(1900, easing = LinearEasing))
        } else if (way.value > 0f) {
            // The round that has begun is finished: the lamp comes home.
            way.animateTo(1f, tween(((1f - way.value) * 1100).toInt().coerceAtLeast(1), easing = Weighty))
            way.snapTo(0f)
        }
    }
    val light = remember { Animatable(if (on && !wrong) 1f else 0f) }
    LaunchedEffect(on && !wrong) { (if (on && !wrong) 1f else 0f).let { if (look.still) light.snapTo(it) else light.animateTo(it, tween(420)) } }
    val sign = when {
        !cloud.signedIn || cloud.syncing -> Signs.CLOUD
        cloud.refused || wrong -> Signs.CLOUD_WRONG
        else -> Signs.SYNCED
    }
    val shown = if (cloud.signedIn) devices else devices.take(1)
    val measurer = rememberTextMeasurer(8)
    val density = LocalDensity.current
    // On a phone the devices are smaller, so that the orbit between them is still seen.
    val body = if (wide >= 420.dp) 24f else 20f
    val radius = minOf(high / 2 - body.dp - 10.dp, wide / 2 - 124.dp).coerceIn(56.dp, 92.dp)
    val names = remember(shown, density, measurer, wide, radius) {
        val room = with(density) { (wide / 2 - radius * 0.75f - body.dp - 9.dp).roundToPx() }.coerceAtLeast(1)
        // Large letters on a small phone: a little smaller rather than a broken word.
        val words = shown.flatMap { it.name.split(' ') }
        val size = NAME_LETTERS.firstOrNull { size -> words.all { measurer.measure(it, sayLetters(size), softWrap = false).size.width <= room } } ?: NAME_LETTERS.last()
        shown.mapIndexed { at, it ->
            // Two lines stand close to their planet, too.
            val letters = sayLetters(size).copy(textAlign = if (rightOf(devicePlace(at, shown.size))) TextAlign.Start else TextAlign.End)
            measurer.measure(it.name, letters, TextOverflow.Ellipsis, maxLines = 2, constraints = Constraints(maxWidth = room))
        }
    }
    val press = if (on) Modifier.clickable(remember { MutableInteractionSource() }, null, enabled = !cloud.syncing, onClickLabel = t("app.cloud.now")) { cloud.syncNow() } else Modifier
    val one = cloud.connected.singleOrNull()
    val told = when {
        !cloud.signedIn -> t("cloud.none")
        wrong || !on -> t("app.cloud.orbit.wrong")
        one != null -> t("cloud.journal.in", *named(one.kind))
        else -> t("app.cloud.both.in")
    }
    Spacer(Modifier.size(wide, high).then(press).semantics { contentDescription = told + ". " + t("app.cloud.orbit.devices", "names" to shown.joinToString { it.name }) }.drawBehind {
        val c = look.now
        val dp = 1.dp.toPx()
        val r = radius.toPx()
        if (light.value > 0f) {
            drawAura(c, center, r, 30 * dp, 0.5f * light.value)
            drawMoon(c, center, r, light.value)
        }
        if (on && light.value < 1f && !c.eink) drawCircle(c.rest(1).copy(alpha = 0.5f * (1f - light.value)), r, center)
        drawCircle(c.faint(if (on) 0.55f else 0.7f), r, center, style = Stroke(dp * 1.2f, pathEffect = if (on) null else PathEffect.dashPathEffect(floatArrayOf(5 * dp, 6 * dp))))
        drawSign(sign, if (!on || wrong) c.quiet else c.title, center, r * 0.8f, 1.7f)
        val turn = way.value
        if (turn > 0f) {
            val home = devicePlace(0, shown.size)
            if (!c.eink) for ((tail, strength) in TAIL) drawRing(c.lamp.copy(alpha = strength), center, r, home + (turn - tail).coerceAtLeast(0f), home + turn, 3 * dp)
            drawLampAt(onCircle(center, r, home + turn), 0f, dp * 0.8f, c)
        }
        for ((at, device) in shown.withIndex()) {
            val share = devicePlace(at, shown.size)
            val spot = onCircle(center, r, share)
            val size = body * dp
            val lit = device.own && on && !wrong
            drawCircle(if (c.eink) c.room else mix(c.skyTop, c.skyLow, 0.5f), size + 1.5f * dp, spot)
            drawCircle(if (c.eink) c.room else if (lit) c.well else mix(c.landTop, c.well, if (c.dark) 0.25f else 0.7f), size, spot)
            drawCircle(if (c.eink) c.text else c.quiet.copy(alpha = if (lit) 0.7f else 0.35f), size, spot, style = Stroke(if (c.eink && device.own) 2.4f * dp else dp))
            drawSign(device.sign, if (c.eink) c.text else if (lit) c.title else c.quiet, spot, size * 0.96f, 1.8f)
            val name = names[at]
            val x = if (rightOf(share)) spot.x + size + 9 * dp else spot.x - size - 9 * dp - name.size.width
            drawText(name, if (device.own) c.text else c.quiet, Offset(x, spot.y - name.size.height / 2f))
        }
    })
}

private val NAME_LETTERS = listOf(14f, 13f, 12f, 11f, 10f)

/** On which side of its planet a name has room. */
private fun rightOf(share: Float): Boolean = sin(share * 2 * PI) >= 0

/** The way behind the lamp while it goes round: pieces of it, the nearer the brighter. */
private val TAIL = listOf(0.22f to 0.12f, 0.14f to 0.2f, 0.07f to 0.35f)
