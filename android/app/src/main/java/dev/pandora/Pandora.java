package dev.pandora;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.util.Log;

import androidx.core.content.FileProvider;

import androidx.biometric.BiometricManager;
import androidx.biometric.BiometricPrompt;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.fragment.app.FragmentActivity;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.Key;
import java.security.KeyStore;
import java.util.Arrays;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicBoolean;

import javax.crypto.AEADBadTagException;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Everything the Rust side cannot do for itself: the keystore key a fingerprint
 * unlocks, the file picker, Storage Access Framework folder mirrors, and the
 * GitHub token.
 *
 * <p>Static, strings in and strings out, so `src/core/shared/android.rs` reaches
 * each of these with one JNI signature. All the platform work happens here, and
 * none of it touches the vault: what comes back to Rust is a path, a base64 blob
 * or a document tree answer.
 *
 * <p>The fingerprint itself never reaches the native side. A fingerprint is not
 * key material — the only thing it can do is let the keystore use a key, and that
 * key never leaves the keystore either. What crosses this boundary is the
 * ciphertext of a box's derived key, going in and coming out.
 */
public final class Pandora {

    private Pandora() {
    }

    /** The keystore key every box's seal is wrapped in. One per device, not per box. */
    private static final String KEY = "pandora.vault";

    /** The keystore key the GitHub token is wrapped in. Needs no finger, so it comes back at boot. */
    private static final String TOKEN_KEY = "pandora.github";

    /** Where the token's ciphertext lives, in the app's own private preferences. */
    private static final String PREFS = "pandora";

    /// The tag `adb logcat -s pandora` filters on: the Rust side's
    /// `android_logger` writes under it, and so does everything here.
    private static final String TAG = "pandora";

    private static final String TOKEN = "github";

    private static final String CIPHER = "AES/GCM/NoPadding";

    private static final int REQUEST_PICK = 1;
    private static final int REQUEST_TREE = 4;

    /** The mime every version file is created as: nothing here is for a viewer. */
    private static final String BLOB = "application/octet-stream";

    private static volatile Activity activity;
    private static final AtomicBoolean SYSTEM_LOCK = new AtomicBoolean();
    private static final AtomicBoolean PAUSED = new AtomicBoolean();
    private static boolean screenReceiver;
    private static final BroadcastReceiver SCREEN = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (Intent.ACTION_SCREEN_OFF.equals(intent.getAction())) {
                SYSTEM_LOCK.set(true);
                // The box locks on the next frame, which a phone in a pocket may
                // never paint; the autofill copy must not outlive the screen.
                Autofill.nativeForget();
            }
        }
    };

    /** Why the last answer is missing, when it was a fault and not the user backing out. */
    private static volatile String failure;

    /** Set while a picker is up, so the answer knows where to land. */
    private static volatile CountDownLatch picking;

    private static volatile String picked;

    /** The same latch for the folder picker: a tree, not a copied file. */
    private static volatile CountDownLatch choosing;

    private static volatile String chosen;

    static void attach(Activity current) {
        activity = current;
        IntentFilter filter = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        if (Build.VERSION.SDK_INT >= 33) {
            current.registerReceiver(SCREEN, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            current.registerReceiver(SCREEN, filter);
        }
        screenReceiver = true;
    }

    static void detach(Activity leaving) {
        if (activity == leaving) {
            if (screenReceiver) {
                leaving.unregisterReceiver(SCREEN);
                screenReceiver = false;
            }
            activity = null;
        }
    }

    static void resumed() {
        Activity current = activity;
        if (current != null) {
            KeyguardManager keyguard = (KeyguardManager) current.getSystemService(Context.KEYGUARD_SERVICE);
            if (keyguard != null && keyguard.isKeyguardLocked()) {
                SYSTEM_LOCK.set(true);
            }
        }
    }

    static void paused() {
        PAUSED.set(true);
    }

    static boolean takeSystemLock() {
        return SYSTEM_LOCK.getAndSet(false);
    }

    /** True once per pause: the first frame after it is where the box is written. */
    static boolean takePaused() {
        return PAUSED.getAndSet(false);
    }

    /** Is there a fingerprint reader this app is allowed to use? */
    static boolean available() {
        Activity current = activity;
        if (current == null) {
            return false;
        }
        return BiometricManager.from(current)
                .canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                == BiometricManager.BIOMETRIC_SUCCESS;
    }

    /**
     * The phone's own navigation bar at the bottom, in dp — the app's bar stands
     * on top of it instead of under it.
     *
     * <p>The activity draws edge to edge, so the framework does not inset the
     * window for the system bars and keeping clear of them is the app's own job.
     * The *visible* insets: that bar is never hidden, so what it reports is what is
     * really there — and it moves with the phone, which is why this is asked for
     * again rather than remembered.
     */
    static float footer() {
        Activity current = activity;
        if (current == null) {
            return 0f;
        }
        WindowInsetsCompat insets =
                ViewCompat.getRootWindowInsets(current.getWindow().getDecorView());
        if (insets == null) {
            return 0f;
        }
        int bottom = insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom;
        return bottom / current.getResources().getDisplayMetrics().density;
    }

    /**
     * Wrap a box's derived key under the keystore key. A finger is asked for here
     * as well: this is a symmetric key, so the keystore will not let it encrypt
     * without authentication either, and no seal can be made behind the user's
     * back. This is the moment the finger is assigned to the box — null when the
     * user backs out of the prompt, a fault throws so Rust can tell the two apart.
     */
    static String seal(String plain) {
        byte[] raw = Base64.decode(plain, Base64.NO_WRAP);
        try {
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.ENCRYPT_MODE, key());
            byte[] sealed = authenticate(cipher, raw,
                    "Set up fingerprint unlock",
                    "Confirm your fingerprint to keep this box's key");
            if (sealed == null) {
                return null;
            }
            byte[] iv = cipher.getIV();
            byte[] blob = new byte[1 + iv.length + sealed.length];
            blob[0] = (byte) iv.length;
            System.arraycopy(iv, 0, blob, 1, iv.length);
            System.arraycopy(sealed, 0, blob, 1 + iv.length, sealed.length);
            Arrays.fill(sealed, (byte) 0);
            return Base64.encodeToString(blob, Base64.NO_WRAP);
        } catch (Exception e) {
            throw new IllegalStateException("the keystore would not seal the key: " + e, e);
        } finally {
            Arrays.fill(raw, (byte) 0);
        }
    }

    /**
     * The box's derived key, released by a fingerprint. Null when the user backed
     * out of the prompt; a fault throws, so Rust can tell the two apart.
     */
    static String unseal(String blob) {
        byte[] raw = Base64.decode(blob, Base64.NO_WRAP);
        if (raw.length < 2) {
            return null;
        }
        int ivLength = raw[0] & 0xFF;
        if (ivLength == 0 || raw.length <= 1 + ivLength) {
            return null;
        }
        byte[] iv = Arrays.copyOfRange(raw, 1, 1 + ivLength);
        byte[] sealed = Arrays.copyOfRange(raw, 1 + ivLength, raw.length);
        Cipher cipher;
        try {
            cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, iv));
        } catch (Exception e) {
            throw new IllegalStateException("the keystore key is gone: " + e, e);
        }
        try {
            // The ciphertext goes through the prompt with the cipher: a GCM tag is
            // only checked by the operation that authenticates it.
            byte[] opened = authenticate(cipher, sealed,
                    "Unlock this box",
                    "Pandora keeps this box's key behind your fingerprint");
            return opened == null ? null : Base64.encodeToString(opened, Base64.NO_WRAP);
        } finally {
            Arrays.fill(sealed, (byte) 0);
        }
    }

    /**
     * Ask the picker for a file of `mime` — a box, or the picture a QR is in —
     * and copy it into the app's own directory: a `content://` URI is not a path
     * the vault could reopen tomorrow, so what the caller gets is that copy.
     * Blocks this thread; the prompt and the picker run on the UI thread, which
     * is why the callers are workers.
     */
    static String pick(String mime) {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        CountDownLatch done = new CountDownLatch(1);
        picking = done;
        picked = null;
        failure = null;
        current.runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType(mime == null || mime.isEmpty() ? "*/*" : mime);
            current.startActivityForResult(intent, REQUEST_PICK);
        });
        await(done);
        picking = null;
        String path = picked;
        picked = null;
        if (path == null && failure != null) {
            String why = failure;
            failure = null;
            throw new IllegalStateException(why);
        }
        return path;
    }

    /**
     * Ask for a folder — a tree the vault keeps versions in — and keep the
     * grant across restarts. What comes back is the tree's uri, which is what
     * every later write needs; null when the user backed out. Blocks this
     * thread; the picker runs on the UI thread.
     */
    static String treeOpen() {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        CountDownLatch done = new CountDownLatch(1);
        choosing = done;
        chosen = null;
        failure = null;
        current.runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION
                            | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                            | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            current.startActivityForResult(intent, REQUEST_TREE);
        });
        await(done);
        choosing = null;
        String tree = chosen;
        chosen = null;
        if (tree == null && failure != null) {
            String why = failure;
            failure = null;
            throw new IllegalStateException(why);
        }
        return tree;
    }

    /**
     * The names in a tree, one per line, or null when it cannot be listed. An
     * empty tree is an empty answer, which is not the same as a refusal.
     */
    static String treeList(String tree) {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        Uri uri = Uri.parse(tree);
        try (Cursor cursor = current.getContentResolver().query(
                children(uri),
                new String[] {DocumentsContract.Document.COLUMN_DISPLAY_NAME},
                null, null, null)) {
            if (cursor == null) {
                return null;
            }
            StringBuilder names = new StringBuilder();
            while (cursor.moveToNext()) {
                String name = cursor.getString(0);
                if (name == null) {
                    continue;
                }
                // The answer is newline-separated, so a name may not hold one.
                if (names.length() > 0) {
                    names.append('\n');
                }
                names.append(name.replace('\n', ' '));
            }
            return names.toString();
        } catch (Exception e) {
            Log.w(TAG, "treeList: " + e);
            return null;
        }
    }

    /** The file's bytes, or null when the tree cannot hand them over. */
    static byte[] treeRead(String arg) {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        try {
            Uri tree = treeOf(arg);
            Uri file = find(current, tree, filed(arg));
            return file == null ? null : readAll(current, file);
        } catch (Exception e) {
            Log.w(TAG, "treeRead: " + e);
            return null;
        }
    }

    /**
     * Write the file in place, answering null, `moved` when the stamp is not the
     * expected one, or the sentence saying why it would not. The arg carries the
     * tree, the name and the expected stamp, joined by newlines; `-1` means the
     * folder held no file when this write was prepared, and `-2` means the
     * provider cannot stamp, so the write is unguarded.
     */
    static String treeWrite(String arg, byte[] bytes) {
        Activity current = activity;
        if (current == null) {
            return "the app has no activity";
        }
        try {
            Uri tree = treeOf(arg);
            String name = filed(arg);
            long expected = Long.parseLong(expected(arg));
            Uri existing = find(current, tree, name);
            if (existing != null) {
                if (expected == -1) {
                    return "moved";
                }
                // A provider that cannot stamp cannot be guarded; the bytes are
                // the only check left, and the probe already compared them.
                if (expected >= 0) {
                    long now = modified(current, existing);
                    if (now >= 0 && now != expected) {
                        return "moved";
                    }
                }
                try (OutputStream out = current.getContentResolver().openOutputStream(existing, "wt")) {
                    if (out == null) {
                        throw new IOException("the provider opened no stream");
                    }
                    out.write(bytes);
                }
                return null;
            }
            if (expected >= 0) {
                // The file was there when this write was prepared and is gone now:
                // another device moved it, so this write has to look again.
                return "moved";
            }
            Uri created = DocumentsContract.createDocument(
                    current.getContentResolver(), treeRoot(tree), BLOB, name);
            if (created == null) {
                return "this provider does not let the app create the file";
            }
            try (OutputStream out = current.getContentResolver().openOutputStream(created, "wt")) {
                if (out == null) {
                    throw new IOException("the provider opened no stream");
                }
                out.write(bytes);
            } catch (Exception e) {
                // A half-written file must not stay as the mirror's only copy.
                try {
                    DocumentsContract.deleteDocument(current.getContentResolver(), created);
                } catch (Exception ignored) {
                    // Nothing more can be done about it here.
                }
                throw e;
            }
            // A provider that files it under another name — Drive appends " (1)" when
            // the name is taken — leaves a file no probe can read back.
            String landed = nameOf(created);
            if (!landed.equals(name) && !landed.equals("imported")) {
                try {
                    DocumentsContract.deleteDocument(current.getContentResolver(), created);
                } catch (Exception ignored) {
                    // Nothing more can be done about it here.
                }
                return "the provider filed it as " + landed + " instead of " + name;
            }
            return null;
        } catch (Exception e) {
            return "the file could not be written: " + e;
        }
    }

    /** When the file was last written, in epoch milliseconds; null when the provider cannot say. */
    static String treeStamp(String arg) {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        try {
            Uri tree = treeOf(arg);
            Uri file = find(current, tree, filed(arg));
            if (file == null) {
                return null;
            }
            long stamp = modified(current, file);
            return stamp < 0 ? null : Long.toString(stamp);
        } catch (Exception e) {
            Log.w(TAG, "treeStamp: " + e);
            return null;
        }
    }

    /**
     * Whether the tree lets this app write. `1` and `0` are answers; null means
     * the provider did not say, which is read as writable and settled by a write.
     */
    static String treeWritable(String tree) {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        Uri uri = Uri.parse(tree);
        try {
            Uri file = find(current, uri, "vault.pandora");
            Uri target = file != null ? file : treeRoot(uri);
            try (Cursor cursor = current.getContentResolver().query(
                    target,
                    new String[] {DocumentsContract.Document.COLUMN_FLAGS},
                    null, null, null)) {
                if (cursor == null || !cursor.moveToFirst() || cursor.isNull(0)) {
                    return "1";
                }
                int flags = cursor.getInt(0);
                if (flags == 0) {
                    return "1";
                }
                int need = file != null
                        ? DocumentsContract.Document.FLAG_SUPPORTS_WRITE
                        : DocumentsContract.Document.FLAG_DIR_SUPPORTS_CREATE;
                return (flags & need) != 0 ? "1" : "0";
            }
        } catch (Exception e) {
            Log.w(TAG, "treeWritable: " + e);
            return null;
        }
    }

    /** Drop a version; one that is already gone is already dropped. */
    static String treeDelete(String arg) {
        Activity current = activity;
        if (current == null) {
            return "the app has no activity";
        }
        try {
            Uri tree = treeOf(arg);
            Uri file = find(current, tree, filed(arg));
            if (file == null) {
                return null;
            }
            if (!DocumentsContract.deleteDocument(current.getContentResolver(), file)) {
                return "this provider does not let the app delete the file";
            }
            return null;
        } catch (Exception e) {
            return "this provider does not let the app delete the file: " + e;
        }
    }

    /** The picker's answer, from the activity's `onActivityResult` (UI thread). */
    static void picked(int requestCode, int resultCode, Intent data) {
        if (requestCode == REQUEST_TREE) {
            treePicked(resultCode, data);
            return;
        }
        CountDownLatch waiting = picking;
        if (requestCode != REQUEST_PICK || waiting == null) {
            return;
        }
        try {
            if (resultCode == Activity.RESULT_OK && data != null && data.getData() != null) {
                Uri uri = data.getData();
                picked = importTo(uri);
            }
        } catch (Exception e) {
            failure = "the picked file could not be copied: " + e;
        }
        waiting.countDown();
    }

    /** The folder picker's answer, and the grant that has to outlive the process. */
    private static void treePicked(int resultCode, Intent data) {
        CountDownLatch waiting = choosing;
        if (waiting == null) {
            return;
        }
        try {
            Activity current = activity;
            if (current != null && resultCode == Activity.RESULT_OK && data != null
                    && data.getData() != null) {
                Uri tree = data.getData();
                int granted = data.getFlags()
                        & (Intent.FLAG_GRANT_READ_URI_PERMISSION
                        | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
                current.getContentResolver().takePersistableUriPermission(tree, granted);
                chosen = tree.toString();
            }
        } catch (Exception e) {
            failure = "the folder could not be kept: " + e;
        }
        waiting.countDown();
    }

    /**
     * Hand the staged APK to the system's package installer. The file sits under
     * `filesDir/updates`, which `res/xml/file_paths.xml` declares: a private file
     * reaches another process only as a `content://` URI. From Android 8 the user
     * also has to allow "install unknown apps" for Pandora, so when that is still
     * off this opens the screen that turns it on instead.
     */
    static void installApk(String path) {
        Activity current = activity;
        if (current == null) {
            return;
        }
        File apk = new File(path);
        current.runOnUiThread(() -> {
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                        && !current.getPackageManager().canRequestPackageInstalls()) {
                    current.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES)
                            .setData(Uri.parse("package:" + current.getPackageName()))
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                    return;
                }
                if (!apk.isFile()) {
                    Log.e(TAG, "installApk: the staged APK is gone: " + apk.getAbsolutePath());
                    return;
                }
                Uri uri = FileProvider.getUriForFile(
                        current, current.getPackageName() + ".fileprovider", apk);
                current.startActivity(new Intent(Intent.ACTION_VIEW)
                        .setDataAndType(uri, "application/vnd.android.package-archive")
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (Exception e) {
                Log.e(TAG, "installApk: the installer refused the APK", e);
            }
        });
    }

    /**
     * Keep the GitHub token: the keystore holds the key, the app writes down only
     * the ciphertext. No finger is asked for — this direction is the silent one,
     * which is the whole point of remembering a password.
     */
    static void keep(String token) {
        Activity current = activity;
        if (current == null) {
            throw new IllegalStateException("the app has no activity");
        }
        try {
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.ENCRYPT_MODE, tokenKey());
            byte[] sealed = cipher.doFinal(token.getBytes(StandardCharsets.UTF_8));
            byte[] iv = cipher.getIV();
            byte[] blob = new byte[1 + iv.length + sealed.length];
            blob[0] = (byte) iv.length;
            System.arraycopy(iv, 0, blob, 1, iv.length);
            System.arraycopy(sealed, 0, blob, 1 + iv.length, sealed.length);
            Arrays.fill(sealed, (byte) 0);
            current.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                    .edit()
                    .putString(TOKEN, Base64.encodeToString(blob, Base64.NO_WRAP))
                    .apply();
            Log.i(TAG, "keep: sealed the github token (" + blob.length + " bytes)");
        } catch (Exception e) {
            throw new IllegalStateException("the keystore would not keep the token: " + e, e);
        }
    }

    /**
     * The token a previous run kept. Null when there is none, or its key is gone.
     *
     * A blob is only thrown away when nothing could ever read it again: a
     * malformed one, or one the key genuinely no longer opens. Everything else —
     * a keystore that is not up yet just after a boot, a driver that says no once
     * — leaves the ciphertext where it is and answers null, because dropping it
     * costs the session and this file is the only copy.
     */
    static String recall() {
        Activity current = activity;
        if (current == null) {
            Log.w(TAG, "recall: no activity");
            return null;
        }
        String blob = current.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .getString(TOKEN, null);
        if (blob == null) {
            Log.i(TAG, "recall: nothing was kept");
            return null;
        }
        try {
            byte[] raw = Base64.decode(blob, Base64.NO_WRAP);
            if (raw.length < 2) {
                Log.w(TAG, "recall: the kept token is malformed (" + raw.length + " bytes)");
                drop();
                return null;
            }
            int ivLength = raw[0] & 0xFF;
            if (ivLength == 0 || raw.length <= 1 + ivLength) {
                Log.w(TAG, "recall: the kept token has no usable iv");
                drop();
                return null;
            }
            byte[] iv = Arrays.copyOfRange(raw, 1, 1 + ivLength);
            byte[] sealed = Arrays.copyOfRange(raw, 1 + ivLength, raw.length);
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.DECRYPT_MODE, tokenKey(), new GCMParameterSpec(128, iv));
            byte[] opened = cipher.doFinal(sealed);
            Arrays.fill(sealed, (byte) 0);
            return new String(opened, StandardCharsets.UTF_8);
        } catch (AEADBadTagException e) {
            // The key the token was sealed with is not the key this run has: it
            // was rotated or lost, and nothing will ever open this ciphertext.
            Log.w(TAG, "recall: the kept token no longer decrypts; dropping it", e);
            drop();
            return null;
        } catch (Exception e) {
            // Not an answer about the token. Keep the ciphertext and let the
            // next run try again — the user is asked to sign in either way, and
            // throwing it away here is what makes that permanent.
            Log.w(TAG, "recall: could not read the kept token: " + e, e);
            return null;
        }
    }

    /** The token the user asked to forget. */
    static void drop() {
        Activity current = activity;
        if (current != null) {
            current.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                    .edit()
                    .remove(TOKEN)
                    .apply();
        }
    }

    /**
     * Show the prompt on the UI thread and block until it answers. Only a live
     * finger may use the cipher's key — in either direction — so this call is what
     * performs the operation: `input` goes into the cipher the prompt authorized,
     * and what comes out is the result. Null when the user backed out; a fault
     * throws.
     */
    private static byte[] authenticate(final Cipher cipher, final byte[] input,
            final String title, final String subtitle) {
        final Activity current = activity;
        // NativeActivity cannot host the FragmentActivity dialog that the
        // androidx prompt asks for.
        if (!(current instanceof FragmentActivity)) {
            return null;
        }
        final FragmentActivity host = (FragmentActivity) current;
        final CountDownLatch done = new CountDownLatch(1);
        final byte[][] opened = new byte[1][];
        host.runOnUiThread(() -> {
            BiometricPrompt prompt = new BiometricPrompt(host, host.getMainExecutor(),
                    new BiometricPrompt.AuthenticationCallback() {
                        @Override
                        public void onAuthenticationSucceeded(
                                BiometricPrompt.AuthenticationResult result) {
                            try {
                                opened[0] =
                                        result.getCryptoObject().getCipher().doFinal(input);
                            } catch (Exception e) {
                                failure = "the keystore would not use the key: " + e;
                            } finally {
                                done.countDown();
                            }
                        }

                        @Override
                        public void onAuthenticationError(int code, CharSequence message) {
                            // Backing out is not a fault worth reporting.
                            if (code != BiometricPrompt.ERROR_USER_CANCELED
                                    && code != BiometricPrompt.ERROR_NEGATIVE_BUTTON
                                    && code != BiometricPrompt.ERROR_CANCELED) {
                                failure = message == null
                                        ? "the fingerprint reader refused" : message.toString();
                            }
                            done.countDown();
                        }

                        @Override
                        public void onAuthenticationFailed() {
                            // A finger that did not read: the prompt stays up.
                        }
                    });
            prompt.authenticate(new BiometricPrompt.PromptInfo.Builder()
                    .setTitle(title)
                    .setSubtitle(subtitle)
                    .setNegativeButtonText("Cancel")
                    // A real fingerprint, not the weak face check that a photo
                    // sometimes passes.
                    .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    .build(), new BiometricPrompt.CryptoObject(cipher));
        });
        await(done);
        if (opened[0] == null && failure != null) {
            String why = failure;
            failure = null;
            throw new IllegalStateException(why);
        }
        return opened[0];
    }

    /**
     * The keystore key, made the first time it is needed. It demands user
     * authentication for every use, and a new fingerprint enrolled on the phone
     * invalidates it — which is why a re-enrolled finger falls back to the
     * password once, and the reason the seal is worth anything.
     */
    private static SecretKey key() throws Exception {
        return keystoreKey(KEY, true);
    }

    /**
     * The key the GitHub token is wrapped in: a keystore key too, but one that
     * asks for nothing. It has to open with no prompt, or remembering the
     * session would mean a fingerprint at every launch.
     */
    private static SecretKey tokenKey() throws Exception {
        return keystoreKey(TOKEN_KEY, false);
    }

    private static SecretKey keystoreKey(String alias, boolean authentication) throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        Key existing = store.getKey(alias, null);
        if (existing instanceof SecretKey) {
            return (SecretKey) existing;
        }
        KeyGenParameterSpec.Builder spec = new KeyGenParameterSpec.Builder(alias,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE);
        if (authentication) {
            spec.setUserAuthenticationRequired(true)
                    .setUserAuthenticationValidityDurationSeconds(-1)
                    .setInvalidatedByBiometricEnrollment(true);
        }
        KeyGenerator generator =
                KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(spec.build());
        return generator.generateKey();
    }

    /** The tree in an arg: the uri and the file's name, joined by a newline. */
    private static Uri treeOf(String arg) {
        return Uri.parse(arg.substring(0, arg.indexOf('\n')));
    }

    private static String filed(String arg) {
        int start = arg.indexOf('\n') + 1;
        int end = arg.indexOf('\n', start);
        return end < 0 ? arg.substring(start) : arg.substring(start, end);
    }

    /** The guard a write carries: -1 expects no file, -2 cannot be stamped. */
    private static String expected(String arg) {
        int at = arg.indexOf('\n');
        if (at < 0) {
            return "-1";
        }
        at = arg.indexOf('\n', at + 1);
        return at < 0 ? "-1" : arg.substring(at + 1);
    }

    /** The provider's stamp in epoch milliseconds, or -1 when it cannot say. */
    private static long modified(Activity current, Uri uri) {
        try (Cursor cursor = current.getContentResolver().query(
                uri,
                new String[] {DocumentsContract.Document.COLUMN_LAST_MODIFIED},
                null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && !cursor.isNull(0)) {
                return cursor.getLong(0);
            }
        } catch (Exception e) {
            Log.w(TAG, "modified: " + e);
        }
        return -1;
    }

    private static Uri children(Uri tree) {
        return DocumentsContract.buildChildDocumentsUriUsingTree(
                tree, DocumentsContract.getTreeDocumentId(tree));
    }

    private static Uri treeRoot(Uri tree) {
        return DocumentsContract.buildDocumentUriUsingTree(
                tree, DocumentsContract.getTreeDocumentId(tree));
    }

    /** The document filed under `name` in the tree, or null when there is none. */
    private static Uri find(Activity current, Uri tree, String name) throws IOException {
        try (Cursor cursor = current.getContentResolver().query(
                children(tree),
                new String[] {DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                        DocumentsContract.Document.COLUMN_DISPLAY_NAME},
                null, null, null)) {
            if (cursor == null) {
                throw new IOException("the tree could not be listed");
            }
            while (cursor.moveToNext()) {
                String id = cursor.getString(0);
                if (id != null && name.equals(cursor.getString(1))) {
                    return DocumentsContract.buildDocumentUriUsingTree(tree, id);
                }
            }
        }
        return null;
    }

    private static byte[] readAll(Activity current, Uri uri) throws IOException {
        try (InputStream in = current.getContentResolver().openInputStream(uri)) {
            if (in == null) {
                throw new IOException("the provider opened no stream");
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            for (int read; (read = in.read(buffer)) > 0; ) {
                out.write(buffer, 0, read);
            }
            return out.toByteArray();
        }
    }

    private static String importTo(Uri uri) throws IOException {
        Activity current = activity;
        if (current == null) {
            return null;
        }
        File dir = new File(current.getFilesDir(), "imported");
        if (!dir.isDirectory() && !dir.mkdirs()) {
            throw new IOException("cannot make " + dir);
        }
        File out = new File(dir, safeName(nameOf(uri)));
        try (InputStream in = current.getContentResolver().openInputStream(uri);
             OutputStream to = new FileOutputStream(out)) {
            if (in == null) {
                throw new IOException("cannot read the picked file");
            }
            byte[] buffer = new byte[8192];
            for (int read; (read = in.read(buffer)) > 0; ) {
                to.write(buffer, 0, read);
            }
        }
        return out.getAbsolutePath();
    }

    /** What the provider calls the file, when it says. */
    private static String nameOf(Uri uri) {
        try (Cursor cursor =
                     activity.getContentResolver().query(uri, null, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                int at = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (at >= 0) {
                    String name = cursor.getString(at);
                    if (name != null && !name.isEmpty()) {
                        return name;
                    }
                }
            }
        } catch (Exception e) {
            // A provider that will not answer gets the default name below.
        }
        return "imported";
    }

    /**
     * The reported name is from outside the app, so it is cut down to what cannot
     * walk out of the directory the copy lands in.
     */
    private static String safeName(String name) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < name.length(); i++) {
            char c = name.charAt(i);
            if (Character.isLetterOrDigit(c) || c == '.' || c == '_' || c == '-') {
                out.append(c);
            }
        }
        String cleaned = out.toString();
        if (cleaned.isEmpty() || cleaned.chars().allMatch(c -> c == '.')) {
            return "imported";
        }
        return cleaned;
    }


    private static void await(CountDownLatch latch) {
        try {
            latch.await();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
