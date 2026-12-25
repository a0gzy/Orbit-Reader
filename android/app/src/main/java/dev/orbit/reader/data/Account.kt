package dev.orbit.reader.data

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.Door
import java.security.KeyStore
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The refresh token of a cloud, encrypted with a key that never leaves the Android Keystore. A copy of the app data on another device (a
 * backup) holds only ciphertext it cannot read; the reader then simply signs in again. Every cloud has a key of its own (`alias`): a new sign-in
 * makes a new one, and must not take away what the other cloud is sealed with.
 */
internal class TokenVault(context: Context, private val alias: String, private val name: String) {
    private val prefs = context.getSharedPreferences("cloud_secret", Context.MODE_PRIVATE)

    /** `getKey` and not `getEntry`: the latter hides every trouble behind a null. */
    private fun existing(): SecretKey? =
        KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.getKey(alias, null) as? SecretKey

    /** For a new sign-in, in place of the old key: that may be lost, or there and no longer working. */
    private fun freshKey(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        )
        return generator.generateKey()
    }

    /** A sign-in is kept here, whether or not this device can read it. */
    val holds: Boolean get() = prefs.contains(name)

    /**
     * Null when there is nothing this device can ever read. Throws while the Keystore
     * does not answer: that passes, and must not look like a sign-out.
     */
    fun read(): String? {
        val stored = prefs.getString(name, null) ?: return null
        // Never a new key here: it would take the place of the one the token is sealed with.
        val key = existing() ?: return null
        return try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, raw, 0, 12))
            String(cipher.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8)
        } catch (_: AEADBadTagException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }
    }

    fun write(token: String?) {
        if (token == null) {
            prefs.edit().remove(name).apply()
            return
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, freshKey())
        val sealed = cipher.iv + cipher.doFinal(token.toByteArray(Charsets.UTF_8))
        prefs.edit().putString(name, Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
    }
}

/** What the screens and the exchange know of one cloud: whether somebody is signed in to it here, and how the last round with it went. */
interface CloudState {
    val kind: CloudKind
    /** Somebody is signed in here, also when the cloud wants a new sign-in. */
    val signedIn: Boolean
    /** The cloud no longer accepts the sign-in of this device: only a new one helps. */
    val refused: Boolean
    /** Null as long as there was no round. */
    val went: Went?
    /** Its last round did not work as it should. Only since the start of the program: before that [went] tells. */
    val failed: Boolean
}

/** One cloud on this device. */
@Stable
class Account internal constructor(
    override val kind: CloudKind, private val prefs: SharedPreferences, private val vault: TokenVault, private val wentKey: String, private val open: (refresh: String) -> Door,
) : CloudState {
    override var signedIn by mutableStateOf(readable())
        private set
    override var refused by mutableStateOf(false)
        private set
    override var failed by mutableStateOf(false)
        private set
    override var went by mutableStateOf(Went.read(prefs.getString(wentKey, null)))
        internal set

    /** Whether there is a sign-in to use; also while the Keystore does not answer. */
    private fun readable() = runCatching { vault.read() }.fold({ it != null }, { true })

    /** A sign-in is kept that this device cannot read: the app data came from another one. */
    internal val unreadable: Boolean get() = !signedIn && vault.holds

    /** One bad moment of the Keystore at the start must not last as long as the app. */
    internal fun lookAgain() {
        if (!signedIn && vault.holds) signedIn = readable()
    }

    /** The way in, for one call of the core. Null when nothing is kept; throws while the Keystore does not answer. */
    internal fun door(): Door? = vault.read()?.takeIf { it.isNotEmpty() }?.let(open)

    /** The Keystore may refuse to keep it: whoever signs in has to hear that. */
    internal fun enter(refresh: String) {
        vault.write(refresh)
        signedIn = true
        refused = false
        failed = false
    }

    internal fun leave() {
        vault.write(null)
        signedIn = false
        refused = false
        failed = false
        went = null
        prefs.edit().remove(wentKey).apply()
    }

    /** A round is over. */
    internal fun ended(how: Went.How, at: Long) {
        // Somebody has signed out meanwhile: nobody wants to know any more.
        if (!signedIn) return
        went = Went(how, at)
        refused = how == Went.How.SignedOut
        failed = how != Went.How.Done
        prefs.edit().putString(wentKey, went?.kept()).apply()
    }
}
