# Pandora on Android

Two halves: Rust builds the app (`src/lib.rs` → `android_main`), Gradle packages
it. Nothing of the vault lives here — this directory is the platform's own side,
and its own Java files cover only what no crate can:

```
app/src/main/java/dev/pandora/MainActivity.java     the activity: loads the cdylib, draws edge to edge
app/src/main/java/dev/pandora/Pandora.java        keystore + prompt, file picker, folder mirrors, GitHub token, the phone's own bar
app/src/main/java/dev/pandora/Autofill.java       the native half of autofill: one string per answer
app/src/main/java/dev/pandora/AutofillService.java the phone's fill panel: fields, datasets, codes, saves
```

`src/core/shared/android.rs` is the Rust end of `Pandora.java`: strings in, strings
out, one JNI signature per method. `src/core/shared/autofill/jni.rs` is the Rust end of
`Autofill.java`, in the other direction: Java asks, the copy of the open box
answers. Renaming a method in one means renaming it in the other.

## Build

One command, from the repository root:

```bash
ANDROID_HOME=$HOME/Android/Sdk JAVA_HOME=/path/to/jdk-21 scripts/android-apk.sh
ANDROID_HOME=$HOME/Android/Sdk JAVA_HOME=/path/to/jdk-21 scripts/android-apk.sh install
```

It compiles the `.so`, drops it in `jniLibs` and packages the **release** APK (or
installs it over `adb`). It needs `JAVA_HOME` on a JDK **17 to 25** — the wrapper
is Gradle 9.3.1, and on JDK 26+ Groovy dies with `Unsupported class file major
version 71`, which reads like a broken build file rather than a wrong JVM — and
`ANDROID_HOME`, which also locates the NDK.

The two steps by hand, which is all the script does:

```bash
rustup target add aarch64-linux-android

# The .so the activity loads (see `android.app.lib_name` in the manifest).
# Not `cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release`:
# against NDK 26 that dies with `unable to find library -laaudio`, so the linker
# comes from the NDK's own variables instead.
export ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/<version>
env 'CC_aarch64-linux-android=aarch64-linux-android29-clang' \
    'CXX_aarch64-linux-android=aarch64-linux-android29-clang++' \
    'AR_aarch64-linux-android=llvm-ar' \
    'CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=aarch64-linux-android29-clang' \
    PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH" \
    cargo build -p pandora --lib --target aarch64-linux-android --release
cp target/aarch64-linux-android/release/libpandora.so \
    android/app/src/main/jniLibs/arm64-v8a/

# Package and install.
ANDROID_HOME=$HOME/Android/Sdk ./android/gradlew -p android :app:installRelease
```

Or open `android/` in Android Studio and Run. Either way the Rust half is built
by hand first: Gradle only packages what is already in `jniLibs`.

`arm64-v8a` is the only ABI built, and the only one worth packaging: every phone
that can run minSdk 29 has it, and each extra ABI adds an 11.5 MB `.so` to the APK.
An `x86_64` build is an emulator's, not a phone's, so nothing packages it:
`jniLibs/` is git-ignored and `scripts/android-apk.sh` leaves only the `arm64-v8a`
one behind. Another one is the same
build with another `-t` in `cargo ndk` or another target triple by hand
(`armeabi-v7a` → `armv7-linux-androideabi`, `x86_64` → `x86_64-linux-android`),
each with its own `rustup target add` — and it builds today: nothing in either half
assumes arm64.

## The release keystore

Android installs an APK as an update only when it carries the same signing key as
the copy already there. That key is one file, and whoever holds it can sign an APK
every existing user will accept as an update. It lives outside the repository, in
the user's own directory, and the checkout only points at it:

```bash
mkdir -p ~/.local/share/pandora-android-signing
keytool -genkeypair \
    -keystore ~/.local/share/pandora-android-signing/pandora-release.jks \
    -storetype PKCS12 -alias pandora -keyalg RSA -keysize 4096 -validity 10000 \
    -dname "CN=Pandora, O=Mychos, C=ES"
```

Outside the tree on purpose: `git clean -xdf` deletes what `.gitignore` protects,
and this file cannot be regenerated. The password is random, kept beside it in a
`credentials.env` only its owner can read, and backed up with the file — losing
both means every user uninstalls once.

A local build finds it through `android/keystore.properties` (gitignored, so a
password never rides in the environment of a shell):

```properties
storeFile=/home/you/.local/share/pandora-android-signing/pandora-release.jks
storePassword=…
keyAlias=pandora
keyPassword=…
```

The `PANDORA_*` variables win over that file, which is what makes CI and a laptop
sign with the same fingerprint. A release reads the key from four repository
secrets, and `release.yml` fails in `meta` — before anything builds — when a tag
run is missing one:

| Secret | What it is |
| --- | --- |
| `PANDORA_KEYSTORE_BASE64` | the whole file, `base64 -w0 ~/.local/share/pandora-android-signing/pandora-release.jks` |
| `PANDORA_KEYSTORE_PASSWORD` | the store's password |
| `PANDORA_KEY_ALIAS` | `pandora` |
| `PANDORA_KEY_PASSWORD` | the same string: PKCS12 keeps no second password |

The `android` job decodes the file into `$RUNNER_TEMP` (never into the
checkout), proves the bytes and the password open together with `keytool -list`,
and only then exports the path to Gradle.

With none of them set, `app/build.gradle` falls back to the debug key, so a local
build — and `scripts/android-apk.sh` on a machine that has no keystore — still
installs over `adb`. That APK cannot update a released install, and a released
APK cannot take its place: the signatures differ, and the installer refuses.

`versionCode` is derived from `appVersion` (`major * 10000 + minor * 100 + patch`),
so the only number to bump is `appVersion`; `meta` refuses a name that is not
`MAJOR.MINOR.PATCH`.

The key in use has the certificate fingerprint
`F7:93:60:11:A9:78:DB:1F:8C:15:1A:AD:FA:9F:95:2B:43:29:D1:BB:8E:77:65:D3:FC:0C:7E:E5:E9:BA:6A:DD`
(SHA-256); `keytool -list -v` on a copy checks it still matches before that copy
signs anything.

Losing it is not recoverable, only survivable: no update can replace a copy signed
with a different key, so every user uninstalls the app and installs it again once.
Their boxes are separate files and that uninstall does not touch them. Back it up
somewhere that is not the build machine, keep it out of logs, and treat it as what
it is — the ability to hand every user a build of someone else's choosing.

## GPUI Mobile

`MainActivity` inherits from `GpuiInputActivity` for NativeActivity and IME
support. Keep `FLAG_SECURE` and the JNI keep rules when changing the activity.
The Android entry sets the private data directory before starting the same
GPUI application as the desktop. The minimum API is 29.

Android uses the system picker for imports and Storage Access Framework
for folder mirrors. The autofill service reads the active vault snapshot
and the GPUI session clears it on lock. Enable Pandora in Android autofill
settings to test it on a device.

The previous fingerprint prompt required FragmentActivity. The current GPUI
entry uses NativeActivity and supports master-password unlock. Test keyboard
input, screen locking, opening a vault, editing and reopening it on a device
before publishing an APK.
