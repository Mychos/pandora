# AGENTS.md

Pandora uses one GPUI interface under `src/` across Linux, macOS,
Windows and Android. The platform entries share `pandora::run` in `src/lib.rs`.
Keep the vault and platform services in `src/core/` free of UI dependencies.

A Linux build needs the ALSA and Fontconfig headers the audio preview and text
stack link against (`libasound2-dev libfontconfig1-dev` on Debian/Ubuntu,
`alsa-lib-devel fontconfig-devel` on Fedora).

## Commands

The compiler is pinned in `rust-toolchain.toml` (1.100.0, with rustfmt and clippy):
two builds of the same commit have to be the same build, and the release job names
the same version. Bump it on purpose, with the whole suite run.

```bash
cargo run                        # GPUI desktop, needs a display
cargo test --locked              # GPUI and native host
cargo test --locked -p pandora-core  # shared vault and services
cargo test -p pandora-core vault::store
cargo fmt
cargo clippy

# The Windows half, typechecked here: `check` never links, so the C compiler the
# yubikey crate asks for can be a no-op and a mingw toolchain is not needed. This
# catches what `check.yml` would otherwise only report ten minutes later — running
# the pipe tests still takes a Windows runner.
CC_x86_64_pc_windows_gnu=/bin/true AR_x86_64_pc_windows_gnu=/bin/true \
  cargo check --target x86_64-pc-windows-gnu --all-targets

# Linux AppImage; needs the ALSA headers above. `release.yml` builds every
# platform and attaches the artifacts to a `vX.Y.Z` release.
scripts/appimage.sh

# macOS only: universal .app, .dmg and .zip (macOS's own lipo/codesign/hdiutil).
scripts/package-macos.sh

# Android: the Rust half, then the release APK — the one command
# (android/README.md has the details). Needs ANDROID_HOME and JAVA_HOME on a
# JDK 17-25; the wrapper is Gradle 9.3.1 and refuses anything newer.
scripts/android-apk.sh install

# The Linux release job locally, through act + Podman (## Releases below has the
# socket setup).
act workflow_dispatch -W .github/workflows/release.yml -j linux \
  -P ubuntu-22.04=catthehacker/ubuntu:act-22.04 \
  -P ubuntu-latest=catthehacker/ubuntu:act-latest

# Advisories in the dependency tree; a finding is a bump or a documented ignore. Not
# in CI: what it reports changes with the calendar, not with the diff.
cargo audit

# The parsers that take bytes from a stranger. Nightly, with a C++ toolchain:
# `libfuzzer-sys` and the sanitizer are not on stable, and `fuzz/rust-toolchain.toml`
# pins which one. One target at a time. This is never a gate and nothing runs it on a
# timer: keep `fuzz/corpus` between runs, which is the only thing that makes a minute
# per target worth it. `check.yml` is the same bargain: a pull request, a tag, or a
# hand-run, never a push to a branch.
cd fuzz
cargo fuzz run codec -- -max_total_time=60
cargo fuzz run csv   -- -max_total_time=60
cargo fuzz run import -- -max_total_time=60
cargo fuzz run share -- -max_total_time=60

# The box without a window: list, get, otp, generate, export. The master password comes
# from a file, an askpass program or the environment — never from argv.
cargo run -p pandora --bin pandora-cli -- --box FILE list
cargo run -p pandora --bin pandora-cli -- --help

# Browser extension lives next to the crate: ../extension (see its README)
../extension/install.sh          # builds the host + writes the native-messaging manifest
```

## Releases

`.github/workflows/release.yml` builds every shipped platform:

| Platform | Artifact |
| --- | --- |
| Linux | `Pandora-<version>-x86_64.AppImage` |
| Windows | `Pandora-<version>-windows-x86_64.zip` (portable, unsigned) and the bare `.exe` the in-app update replaces |
| macOS | `Pandora-<version>-macos-universal.dmg` and `.zip` (Developer ID signed, notarized and stapled when the Apple secrets are set; ad-hoc otherwise) |
| Android | `Pandora-<version>-android-arm64.apk` (signed with the release key) |

The Linux job runs on Ubuntu 22.04 on purpose: the AppImage inherits the runner's
glibc floor, and 2.35 still opens on Debian 12 and Ubuntu 22.04.

**A macOS bundle carries everything it needs.** The binary loads nothing from
`/opt/homebrew` or `/usr/local` — `package-macos.sh` refuses a build that does, which is
how the YubiKey's libusb was caught: `rusb` is built with `vendored`, so libusb is
compiled in rather than found with pkg-config on whichever machine built it. Both slices
are checked with `lipo -archs` and the signature with `codesign --verify` before the
artifacts are written. Gatekeeper is the other half: a quarantined download opens on a
double-click only when the bundle is Developer ID signed, notarized and stapled, so
`package-macos.sh` imports `PANDORA_APPLE_CERT_P12` into a throwaway keychain, signs with
the hardened runtime and a timestamp, notarizes the app, staples it, then builds the dmg
(and signs, notarizes and staples that) before the zip is made from the stapled app.
The other four secrets are `PANDORA_APPLE_CERT_PASSWORD`, `PANDORA_APPLE_ID`,
`PANDORA_APPLE_TEAM_ID` and `PANDORA_APPLE_APP_PASSWORD`. A run without them still
builds — ad-hoc signed, which is the right-click → Open every Mac before this needed —
and `meta` warns about it on a tag, because a published dmg nobody can open on a click
is a release with a hole in it.

A `vX.Y.Z` tag runs every job and publishes the artifacts plus `SHA256SUMS` as a
GitHub Release. The Linux job also builds the AppImage a second time from a clean tree
and compares the two byte for byte (`scripts/repro.sh`); the line it prints is attached
to the release as `reproducible.txt`, and it is not part of `SHA256SUMS` — it is a
claim about the artifacts, not one of them. The recipe: pinned toolchain
(`rust-toolchain.toml`), `SOURCE_DATE_EPOCH` from the commit, `strip` in the release
profile, and `--remap-path-prefix` for the checkout, the cargo home and the target
directory. PRs do not build packages: `check.yml` is the PR gate, and it
typechecks Linux, Windows and macOS.

A manual `workflow_dispatch` accepts `jobs` (`all` or a comma-separated subset of
`linux,windows,macos,android`) and an optional `tag_name`. Without `tag_name` it
only builds artifacts; with it, it publishes that tag. The version comes from
`Cargo.toml`, and the workflow refuses a tag or Android `appVersion` that
disagrees.

Two more refusals, both in `meta`, before anything is built:

- **The repository.** A release is published in `update::model::REPO` and nowhere
  else. Every build asks that one repository for a newer version, so a tag pushed
  to a fork is a download nobody's app will ever look for; `meta` reads the
  constant and stops the run when `GITHUB_REPOSITORY` is something else.
- **The signature.** A build carrying `PANDORA_MINISIGN_PUBLIC_KEY` refuses a
  release whose `SHA256SUMS` is unsigned, so a tag needs
  `PANDORA_MINISIGN_SECRET_KEY` whenever that variable is set. The alternative is
  publishing a download every properly built app declines.

To cut a release, bump `version` in `Cargo.toml` and `appVersion` in
`android/app/build.gradle` (its `versionCode` is derived from that name, so it is
not a second thing to remember), commit, and push the tag:

```sh
git tag v0.1.0
git push origin v0.1.0
```

Two things the Android half carries that a release has to know about:

- **The manifest declares an autofill service** (`dev.pandora.AutofillService`, with
  `BIND_AUTOFILL_SERVICE` and `res/xml/autofill.xml`) since 0.1.1. It asks for no
  permission: the user picks Pandora in the phone's autofill settings, and the APK
  installs and updates like any other. A build without `AutofillService.java` fails
  at `aapt2 link` on the missing `@xml/autofill`, so a broken service is caught
  before the release, not after.
- **R8 keeps three classes by name**, not one: `Pandora`, `Autofill` and
  `AutofillService` (`android/app/proguard-rules.pro`). The middle one is the one
  nothing else would catch — the `Java_dev_pandora_Autofill_*` symbols carry the
  class name, and a renamed class leaves every `native` there unbound at runtime.

The build reads the public OAuth client id from the repository variable
`PANDORA_GITHUB_CLIENT_ID` (Settings → Secrets and variables → Actions →
Variables). Without it the build still succeeds, but the GitHub mirror is
unconfigured, exactly like a local build without `.cargo/config.toml`.

The Android APK is signed with the release key, which lives in four repository
secrets — `PANDORA_KEYSTORE_BASE64`, `PANDORA_KEYSTORE_PASSWORD`,
`PANDORA_KEY_ALIAS` and `PANDORA_KEY_PASSWORD` — and `release.yml` refuses a tag
without them, because an APK signed with another key is an APK no existing user
can install. Losing that key means every user uninstalls once; `android/README.md`
and `SECURITY.md` have the rest.

To run the Linux job locally with `act` and Podman, expose Podman's Docker API in
one terminal:

```sh
podman system service --time=0 "unix://${XDG_RUNTIME_DIR}/podman/podman.sock"
```

and run the workflow from another:

```sh
export DOCKER_HOST="unix://${XDG_RUNTIME_DIR}/podman/podman.sock"
act workflow_dispatch -W .github/workflows/release.yml -j linux \
  -P ubuntu-22.04=catthehacker/ubuntu:act-22.04 \
  -P ubuntu-latest=catthehacker/ubuntu:act-latest \
  --container-architecture linux/amd64 \
  --artifact-server-path /tmp/act-artifacts \
  --var PANDORA_GITHUB_CLIENT_ID=your-client-id
```

`act` only runs the Linux job: Windows and macOS need their own runners, and the
Android job wants the SDK/NDK. `-j linux` stops before `publish`, which needs a
`GITHUB_TOKEN` with `contents: write`. The uploaded artifact is left under
`/tmp/act-artifacts`; the action's working tree is discarded with the container.

## Architecture

GPUI features live in `src/<capability>/` with `domain/`, `app/`
and `views/`. The shell owns the window and navigation. Shared GPUI controls,
assets and theme live under `src/shared/`. Use pandora-core for
vault operations and platform services.

Desktop starts in `src/main.rs`. Android starts in `android_main` and uses
the vendored GPUI Mobile platform with NativeActivity. Both create the same
`shell::views::App`. Put OS-specific file selection behind `shared::picker`.
The Android JNI bridge lives in `src/core/shared/android.rs`.

**The phone's autofill.** `shared/autofill/` is where the app leaves the copy of the
open box that Android's `AutofillService` reads, since a fill request can start the
process with no activity and therefore no `android_main`. `shared/autofill/jni.rs`
is the Java-facing end (one string per answer, `Android/README.md` has the rest); the
service itself is `android/…/AutofillService.java`, and it only ever knows where a
form keeps its fields.

**Beside the box.** `prefs.json` (settings, sources, remotes, failed-unlock counters),
`recent.json` (the boxes the Unlock screen offers) and `biometric.json` (the sealed
keys) live in the app data dir, never inside a box. `store::data_dir` owns that path —
Android hands it over from `internal_data_path` — and one `pandora.lock` holds it
against a second instance, because prefs and the vault are single-writer resources.

None of them writes down what a box holds, and none of them names a box: a key in any
of those files is `box_key`, a **digest** of the box's canonical path (`crypto::digest`,
128 bits of BLAKE2b), so a mirror or a wait is found again without the file listing
where somebody keeps their boxes. A file from before that spells a path there is
re-keyed on the first read and written back. `recent.json` does keep the path — that
list is the way back into a box — but nothing else: what a row is called is the file's
name, never the box's (`Recent::label`). The working copies live in
`sources/<digest>/`, not `sources/<kind>/<owner>/<repo>/`, and the folder an older build
left there is moved over once. A copy outlives the source that made it: the digest is
matched against the private repos an answer lists, and a folder nobody follows any more
is readopted into `sources` — unless the user stopped that repo, which `Prefs::stopped`
remembers so the same copy is never taken back twice. The account's own repo list is
asked for on its own, once a run, while such a folder is on disk: the picker is what
the user opens to add a repo, never what names a copy.

**One pane per shape of record.** The strip holds `Passwords` (`features/entries`, a
login), `Files` (`features/drive`, a note or a document), `Codes` (`features/codes`, a
one-time seed), `Review` (`features/health`) and `Settings`. A shape is a form, not a
pane: the login draws the row, the search, the head, the notes and the tail, and only
the fields it owns (`editor::body_login`), chosen by `Kind`; the list is
`entries::ui::list`, with the folders view, the generated tree and the drag order. The
drive is the one pane that holds
two types: `vault::model::Entry` is the tagged enum, so a note cannot carry a document
and a file cannot carry text. `Kind` is only what the screen, the CSV and the pane map
(`Tab::of` / `Tab::kind`) call a row.
A seed can also be read out of a QR, which lands the text in the same parser a pasted
one goes through: on a desktop, from the picture a screenshot leaves on the clipboard
or from a file; on a phone, from the photo picker or from the live full-screen scanner
(`codes::grab_code` / `scan_code` / `poll_scan`). The reading is ZXing's (`rxing`),
because the hard case is a photograph of a screen: it finds the corners *and* corrects
the modules the panel's own pixel grid smudges. It runs on its own thread, one frame at
a time, so the preview never waits for a read.

**Beside the box, on the same key.** Three features keep secrets that are not records:
`features/agent` serves the box's Ed25519 keys on a user-private local channel — a 0600
socket, a named pipe on Windows, both owned by `shared::socket` (only the keys
marked `allowed`, only while a box is unlocked — `Agent::poll` empties the snapshot the
moment the session goes), `features/share` seals one record for somebody else
(`vault::share`, age-shaped: X25519 to a key or Argon2id to a passphrase, header in the
AAD), and `features/autotype` types a login into the focused window through `xdotool`,
`wtype` or `ydotool`. `features/health` is the review pane: `vault::health::report` is
offline and pure, and the one network lookup (breach ranges) is opt-in, in
`features/health/hibp.rs`.

**Platform split.** The desktop starts in `src/main.rs`. Android
starts in `src/lib.rs` through `android_main`. Keep platform details outside
`src/core/vault/`. Android hands it a directory through `store::set_data_dir`.
Platform calls live behind `shared/android.rs`,
the Rust end of one Java class:
`android/app/src/main/java/dev/pandora/Pandora.java`. One JNI signature per method, so a
rename on either side is a rename on both.

Linux desktop uses GPUI Fast with X11 or XWayland. The renderer and
component patches in `vendor/` are selected in the workspace manifest.

## GitHub mirror

A box can be mirrored to a GitHub repo; the local file is the source and the repo a
copy — and only ever a **private** repo, because the file names, their sizes and the
dates they change are readable by whoever the repo is. The picker lists a public one
and will not offer it, and `sync::put` asks GitHub for `private` before it writes, so
a repo made public after it was picked is refused on the next push.
`features/sync/github.rs` is the whole network surface: no git, just the Contents
API moving one opaque encrypted blob. The OAuth device flow mints a session (`repo
read:org`), and the client id is build-time (`PANDORA_GITHUB_CLIENT_ID`,
`.cargo/config.toml`, not the repo); without it sign-in is refused as an unconfigured
build. A token is a credential: it is `Zeroizing`, and the system credential store
keeps it by default (`Prefs::remember`); turning that off takes it back out. A
session GitHub gives a refresh token comes back with one and is renewed on a worker
thread before it runs out — a device-flow token renews with the client id alone, no
client secret — and the pair is what the store keeps, so a restart renews instead of
asking again. A token minted without an expiry has nothing to renew: a 401 on that
one means the session is gone, and the sign-in is asked for again.

**The sign-in opens its own page.** The frame that lands the code copies it and hands
GitHub's address — `verification_uri_complete` when GitHub sends one, so the code is
already inside — to the platform's opener (`App::open_page` → `browse`), because a
browser landing on top of the app must never hide the one value the user may have to
carry. Nothing waits on that browser: the opener is spawned and its child reaped on a
thread of its own, and on Linux the chain is `xdg-open` → `gio open` → `$BROWSER`,
since no single one is guaranteed to be there. The card keeps the code and its own
**Open GitHub** button, so a window that was closed, covered or never came up is a
retry and not a dead end.

**Rotation and the repo.** A password change cannot reach what the repo already holds:
every blob it was ever sent stays in that repository's history, and each of those
copies still opens with the password being replaced. The master-password card says so
before the button is pressed, and offers the one thing the app can do — take the box
out of the repo (`github::erase`, a delete that names the blob) so the next push starts
the file again from nothing. The commits behind it are the user's to rewrite; nothing
in the Contents API does that, and no code here pretends otherwise.

Every call blocks, so each runs on a worker thread and lands in `App::pump_sync`: the
UI thread never waits on the network. A pull remembers the blob sha and a push names
it, so a version this box never read comes back `Conflict` rather than being
overwritten. A read is one Contents API call, except past 1 MB: there the response
carries the `sha` and no `content`, so the bytes come from the Git Blobs API under that
same sha (`github::get_at` → `blob_at`). The ceiling was always the JSON reply, never
the file, which is why `sync::MAX_FILE` is GitHub's own 100 MB blob limit and nothing
smaller. A **pull names the generation** this
box is on (`Vault::seq`), and `store::adopt` refuses a copy older than that with
`store::ROLLED_BACK`: a repo can be rewound to an old blob, an old blob is a valid blob,
and the sha this box holds says nothing about a rewind. The restore from the stash is
the one copy that passes no floor — going back is what it is for. A commit subject is
plaintext in the repo, read by whoever holds it, so it is one fixed line
(`Fingerprint::SUBJECT`) and
never a name, a count or which record moved: `Fingerprint` records only *that* a
version went out. Automatic pushes wait `PUSH_QUIET` after the last
edit and are paced against the hourly write budget (`Quota`); reads are paced by
`STALE`. A fetched copy goes through `store::adopt`, and the working copy it replaces
is stashed, so a fetch is never what loses an edit that had not reached the repo.

## Updates

`features/update/` is the one place that asks the network without an account:
GitHub's public release list, and the download that follows a click. `model`
holds the version comparison (`parse`, `newer`, two-digit strides, a prerelease
suffix ignored), the `Channel` a build sits on — `$APPIMAGE`, Windows, macOS,
Android, or `External` for a binary a package manager owns — and the worker
state. `github` reads the list, picks the newest *published* release, matches the
artifact to the channel by name (`Pandora-<version>-…`), and hashes what arrives
against the release's `SHA256SUMS` with `sha2`. `install` is the only platform
split, and every variant swaps the file the process is running from: a rename for
an AppImage and an `.exe`, `ditto` plus a bundle swap on macOS, and an APK staged
under `data_dir()/updates` for Android, where the system installer takes over
through the FileProvider. `logic` owns the threads and the single worker slot;
`ui` owns the strip and the settings row.

Rules this module lives by, in the same spirit as the rest of the app:

- **No install without a click.** The check only ever produces a notice.
- **Never downgrade.** A re-uploaded release is not an update; `newer` says no.
- **The open box is written first.** `App::install_update` flushes every session
  and refuses on a conflict or a failed save, because the install ends the process.
- **The check is off-switchable.** `prefs.update_check` gates the startup look and
the one on focus regain; `prefs.skip` remembers a version the user said "Later" to.
- **The repository is `model::REPO`.** Renaming it is one constant, a URL in
  `github`'s doc comment, and nothing else.

## Browser extension

A Chrome/Firefox WebExtension that autofills logins lives next to the crate, in
`../extension/` (own folder, not built by cargo). It never reads the vault and never
runs the crypto: it speaks native messaging to `pandora-native-host` (`src/bin/`),
implemented in `src/bridge/host.rs`. The host opens the box through `vault/` and holds the
derived key; the extension is handed a site's entries, and one password only after the
user picks one — a listing or a match can never carry one (`serve::Candidate` has no
password field, by construction). `host/` is a driver like `app`: it composes `vault/`,
`bridge/` and the recents list, and draws nothing. What a browser can reach is
`vault.logins` and nothing else: `serve::entries`, `serve::matches` and `serve::reveal`,
plus the host's own create/update, never look at a note or a code.

**Any box, not just the one on screen.** The app answers the browser from the boxes
it has open, and it may have several: `ListBoxes` names them (`Boxes::open`, the one on
screen first, a parked tab still knowing its own name) and `Select` says which one to
read from, kept in `Bridge::picked`. A pick whose tab closed falls back to the box on
screen, so a request is never answered by a box the panel does not name. A page's
listing (`Entries`, `Match`) is not one box's: `Boxes::scan` decrypts every parked tab
for the look and parks it again, and each `Candidate` carries `box_path`/`box_name`, so
the panel can say which box a row came from and hand the path back with `reveal` or
`update`. `ListBoxes` also carries the recents as closed (`open: false`) when
`unlock_from_browser` is on, so the popup can open one. With no app listening the host
keeps a session per box it opened and answers `Select` and `box_path` the same way.

**Matching** is `vault/matching.rs`, shared by `host/` and the passwords pane. `parse`
reduces any host or URL to a `Site` (canonical host + registrable domain via the Public
Suffix List, IDN folded to punycode). Each of an entry's URLs carries a `Rule`: `Domain`
(the eTLD+1, the default), `Host` (that exact host), `Prefix` (normalised URL prefix) or
`Never` (an exclusion, exact host, that drops the whole entry). `rank` returns the most
specific rule that accepts the page — and it takes a `Login`, so a note or a code cannot
claim a page even by mistake. The stored address is trusted and the page is not, so every
rule asks *does the entry accept this page*, never the reverse. Rules that carry a public
suffix (`github.io`, `co.uk`) have no registrable domain, so they can only match by
`Host`; that is what keeps tenants of a shared suffix apart.

`Request::Match` (`bridge/protocol.rs`) takes `url` (the whole address) and still accepts
the older `host`-only form.

**The bridge, and why the extension stops asking for a password.** When the app is
running it listens on a local channel — a Unix domain socket at
`$XDG_RUNTIME_DIR/pandora/bridge.sock`, a named pipe at
`\\.\pipe\pandora-bridge-<digest>` on Windows; `PANDORA_BRIDGE_SOCKET` overrides the
path both platforms derive their channel from — and the host relays to it instead of
opening the file — the app already holds the key for the box on screen, which is the
KeePassXC shape. On unix the socket sits in a directory of its own, and a flatpak
browser is granted that directory. Granting the socket file instead bind-mounts one
inode: the app recreates the socket on every restart, the sandbox keeps the deleted
inode (`//deleted` in `/proc/<pid>/mountinfo`), and the host inside the sandbox talks
to a dead file and answers "no box open" while a box is open. Native browsers have no
mount and never saw this.
The browser names the caller: Chromium puts the extension origin in the host's `argv[1]`,
Firefox the add-on id in `argv[2]`, and the host passes it along as `caller` because the
app cannot see the browser's process table. A caller the user has not approved waits on a
modal, remembered in `Prefs::browsers`, and gives up after 30 s. `launch` never leaves
the host: it is only `host::launch` starting the app when nothing is listening so the
panel that asked can wait on `status` instead of sending the user to another window
and making them click again. `unlock` is relayed while the app is listening — the app
opens the box on a worker thread, parks or enters it, marks it picked, and so stays
**the only writer** — and falls back to the host when nothing answers.
`Prefs::unlock_from_browser`, off by default, is the only thing that lets a browser open
a box itself; `list_boxes` names open boxes and, with that setting on, recents marked
closed. Reads are answered by `bridge::serve`, shared by both peers; writes change the
app's live session and mark it dirty, so there is no mtime conflict to detect. The channel is protected by being user-private — the socket
by its mode and directory, the pipe by `PIPE_REJECT_REMOTE_CLIENTS` and the creator's
DACL — not by the modal: same-user malware can claim any caller id, exactly as it can
against KeePassXC.
With no app listening the host starts one (`host/launch.rs`: `PANDORA_APP`, then the
binary next to its own, then `PATH`) and answers nothing else unless
`unlock_from_browser` is on, in which case the popup can open a recent box itself. That
is what `tests/native_host.rs` pins down: the extension's `status` stays locked until
the user opens a box in the window that just came up, or opens one from the popup. Inside a flatpak the app is on the other
side of the sandbox, so that same module goes through `flatpak-spawn --host` — which is
why the Zen override carries `PANDORA_APP` (a host-side path) and the
`org.freedesktop.Flatpak` talk name, and why that grant is described as what it is in
`SECURITY.md`.

**Writing.** `Create`, `Update` and `Generate` are the only requests that change
anything. They are unlocked-only, they name fields rather than a path, and they write
through `store::save` *after* a `refresh()`, so an edit the app made while the panel was
open survives. Nothing is ever written without the user clicking the panel's own button —
the content script has no auto-save path, and a wrong match cannot write. `Generate` is
pure: a password rides straight back to the page and the host stores nothing. A
`Candidate` is the only shape a listing, a match or a save reply takes, so none of them
can carry a password; `CodeInfo` is the same bargain for a seed. Only `reveal`,
`generate` and `code` ever return a secret, and the first two are picked by id: `reveal`
for the login and `code` for the seed the user chose — both derived on the spot, and
neither repeating what the box stores.

A flatpak browser is sealed off from the repo and from the real data dir. For Zen,
`install.sh` drops a copy of the host and the manifest inside the sandbox prefix, grants
the Pandora data dir read-only, and names it for the host through `PANDORA_DATA_DIR`
(applied by `host::run`, so the crate's `store::data_dir` contract is untouched). Zen
patched Gecko to honour `xpinstall.signatures.required=false`, so the installer also
sideloads the unsigned xpi into the profile with that pref set.

## Fingerprint unlock

The Android Java keystore helpers remain available, but the GPUI activity
uses NativeActivity and has no FragmentActivity prompt. Use master-password
unlock until the prompt has been ported and tested on a device.

## Vault format

A vault is one portable file. v7 is an immutable 16 KiB header, two 4 KiB commit slots,
1 MiB encrypted chunks and an encrypted compressed manifest appended to the data area.
v4, v5 and v6 still open and are lifted to v7 on the next save; an older container is
refused.

- `CURRENT_VERSION` is 7. Block 0 is `PANDORA7\n` plus the immutable JSON header
  (`box_id`, random `key_id`, up to 16 access slots and any v4-v6 recovery slot still
  being carried). The two 4 KiB commit slots after it carry generation, manifest
  offset/length/nonce and a checksum. The manifest's AEAD tag authenticates the header
  fields and every access slot, so they cannot be changed under the ciphertext. A torn
  slot fails its checksum and the other slot still opens the box. Changing what the
  header covers means a new version, not an edit; v4-v6 keep their frozen AAD.
- **An access slot is an X25519 keypair.** The private key is wrapped with Argon2id
  over the person's password (or a recovery code), and the box key is sealed to the
  public key (`vault/store/access.rs`). `store::open` tries every password slot;
  `store::add_password` adds one without touching chunks. `store::rotate` changes the
  active password, and `store::revoke` removes another slot; both generate a fresh
  random box key, re-encrypt every chunk, and reseal the box key to every remaining
  slot (recovery included), so the remaining passwords keep working and old copies
  stop opening the new bytes. A password change still drops the stash and clears the
  old commit slot; the mirror history caveat remains. Labels live in the encrypted
  payload (`Vault::access`), never in the header. A v6 box gets a password slot from
  its old KDF and box key on open, so its password still opens the lifted box.
- A file or note body lives in one or more chunks outside the manifest. Each chunk is
  XChaCha20-Poly1305 with its own random nonce; its AAD binds the box id, the record
  id and kind, the chunk index, the chunk count and the plaintext length, so a chunk
  cannot be moved to another record or position. Those AAD strings are frozen
  (`pandora4-chunk|…`). The manifest carries the index and is the only thing decrypted
  on open: `File.data` and `Note.body` are read on demand (`Vault::read_file`,
  `note_text`, `copy_file_to`).
- Saves are incremental: chunks that did not change stay where they are, new or edited
  chunks and a fresh manifest are appended, aligned to a block boundary and fsynced,
  then one commit slot is rewritten and fsynced. The other slot keeps the previous
  version for free. The file is compacted with a temp-file rewrite when garbage passes
  half the live bytes (or on a rekey); the manifest is compact CBOR deflated before
  sealing.
- A file picked or dropped on the desktop stays where it is as a pending path until the save chunks it; a phone picker copy is moved to the app's staging
  folder, chunked on save and then removed. Nothing is read into memory whole.
- Password rotation and revocation re-encrypt every chunk: the writer notices the
  `key_id` changed and reads the old records through the old reader before writing
  with the new key. A header-only slot change (add password, new recovery code) is a
  full rewrite with the same key, copying chunks instead of decrypting them.
- The plaintext payload is **four collections**: `folders`, `logins`, `drive` and
  `otps` — plus `trash`, the records deleted but not erased. `trash` holds `Trashed`,
  the owned mirror of `Any` with the place each record held, so a restore puts a drive
  entry back where it was. Nothing blind to the kind reads it: not `records()`, not
  `any()`, not the CSV, not a `Fingerprint`. `Vault::take` is the delete and
  `Vault::remove` the permanent erase; only emptying the trash drops a file's bytes.
  `drive` holds `Entry`, a tagged enum of `note` or `file`, so a document is a
  type and not a field — a note cannot hold a password, a code cannot be handed to a
  login form, and a note cannot carry bytes. `Kind` is a projection of that for the
  screen and the interchange file, never a field.
- A file's bytes travel inside the box as chunks, never as a separate clear file: a
  phone's picker copy is staged, chunked on save and deleted. A document is read only
  when it is previewed or exported; `MAX_PREVIEW` (64 MiB) is a preview ceiling, not a
  storage limit.
- **Leaving the box is never silent.** Both ways out — the CSV of the whole box
  (`export_csv`) and one document's bytes (`export_file`) — go through a `Confirm` that
  says it lands unencrypted in Downloads, names the exact file, and offers
  `Use a neutral file name`: `pandora-export.csv`, or `pandora-<digest>.pdf` with the
  extension kept so the file still opens. A file called after the record tells the
  folder — and the backup service watching it — what the box was keeping.
- Operations blind to the kind — select, drag, move, delete, commit, export — go through
  `Vault::any` / `Vault::any_mut` (`model::Any`), which is why a click carries an id and
  never a collection.
- `Vault::seq` is the box's **generation**: `store::save` bumps it, and it is the only
  thing that tells a copy older than the one on screen apart from a newer one. It rides
  inside the payload, so it is ciphertext like the rest, and it reads as absent (0) in a
  box written before it existed.
- **The payload grows additively.** A new collection or field is additive:
  `#[serde(default)]` + `skip_serializing_if`, read as empty or absent when it is not
  there, and never a rename or a drop of one that is. `url_match` on a login is the
  pattern: a vault nobody gave a rule to writes the payload it always did, and
  `an_empty_box_writes_no_empty_collection` guards the rest.
- **The container header and its AAD are versioned.** Changing `KdfHeader`, `box_id`,
  the commit fields or anything `aad` covers means a new version, not an edit. A
  payload-only change never bumps the version. The old recovery slot (`recovery`: salt
  + nonce + wrapped box key) still rides in a v6 commit or a v7 header until a new
  code is made or the key rotates; v7 recovery codes are normal access slots and
  survive rotation. The v4-v6 headers and AADs stay frozen so old boxes still open.
- **A second factor is not a header field.** The keyfile slot already is one: a
  secret handed to `crypto::material` before derivation, with the AEAD tag deciding
  which secret opened the box. A YubiKey's challenge-response goes in that slot beside
  the keyfile, never as a header flag the plaintext announces.
- Full rewrites (new box, rekey, migration, compaction) are atomic (`.tmp` + `fsync` +
  rename). Incremental saves append chunks/manifests, fsync, then rewrite one 4 KiB
  commit slot and fsync; the other slot still holds the previous version. Chunks pad
  their last plaintext block to 4 KiB, and the file is rounded to a 4 KiB block with a
  64 KiB floor (`PAD_FLOOR`), so a small box is never its own few hundred bytes.
- A full rewrite, adopt or restore keeps the version it displaced in one stash file
  under `data_dir/backups/` (hard-linked when the filesystem and mode allow, otherwise
  copied through `private_file`, never `fs::copy` so a box somebody left at 0644 does
  not get a second world-readable copy). It is reused by the next full rewrite; an
  incremental save deletes it because the older commit slot already holds the previous
  version. `store::restore` prefers the stash, then the older commit slot, and
  commits it so a restore can be taken back. A **password change drops that copy**
  (`store::forget_stash`), because what it holds is sealed with the key the change just
  replaced. Rotation does not reach further than this machine: see the mirror section
  for the repo's own history.
- A keyfile is an optional second factor. Losing it loses the vault, so its path is
  never stored inside the vault — and the box does not say whether one was used
  either: `store::open` derives with the keyfile when one is handed over and then
  with the password alone, and the AEAD tag says which key the box owns. One derivation
  in the usual case, two for a box that has a keyfile. A keyfile box opened without it
  answers with the same `crypto::WRONG` a bad password does, which is why the unlock
  form offers the keyfile field every time.
- Argon2id (64 MiB / 3 / 4) takes seconds: derive on the worker thread, never the UI
  thread, and show a spinner.
- Nothing that only lives in memory may die with the process. A finished change (create,
  delete, move) is written by the next tick (`mark_now`); anything else, an open editor
  included, `AUTOSAVE` after its last change — a debounce, so typing writes nothing until
  it stops and nothing is ever a second old. The editor exception was removed on purpose:
  an editor open for an hour used to mean an hour with nothing on disk. The exits write
  too: `on_exit` (`flush_all`) for a closed window, and SIGTERM/SIGINT (`shared::stop`)
  for a logout or a `kill`, where the frame reads the flag, flushes and only then closes.
  A write waits for a save already in flight (`Boxes::drain`), because the worker writes
  the file itself with an older snapshot and would otherwise land last. A save is skipped
  while a sync conflict is pending, and refuses when the file changed under it: external
  edits are detected by the file's own bytes (`store::prefix_digest`, the header and
  commit slots, which carry a fresh manifest nonce and generation on every save), never by its mtime — a cloud mount freezes
  the stamp for hours and a sync service moves it without the bytes changing, so the
  stamp is a record and not a test. `Session::seen` is what re-bases that print after a
  write, an adopt or a merge, and a different box on disk asks the user instead of
  replacing the vault. What is left is a `kill -9` or a power cut inside one debounce.

## Secrets

The threat model and the reporting channel live in [`SECURITY.md`](SECURITY.md). It is
the long form of "what this does not protect against"; when a boundary moves, that
file moves with it.

The master password is used only for derivation. Keys and secret fields are `Zeroizing`.
Keep secret material out of logs, status text and `Debug` output — the record types
hand-write their `Debug` so a panic cannot print one. No error repeats what a caller
sent either: a request the bridge does not serve is answered with one fixed sentence,
because an unknown shape can carry a password and the caller's own words are the last
thing that should come back out of a log or a panel.

- The clipboard countdown keeps a BLAKE2 fingerprint of what it copied, not the text,
  and clears only while reading the clipboard back still matches: something the user
  copied afterwards stays. `Prefs::clip_clear = 0` never clears.
- `Prefs::lock_after` locks on system idle (and on the OS locking or suspending) after
  flushing every open box; `0` disables it.

## UI

GPUI controls and palette live in `src/shared/`. Use the same feature views
at compact widths and on Android. Exercise changes with `cargo test --test flows`
and `cargo test --test accessibility`.

## Assets

PNGs under `assets/**` are embedded at compile time, so changing an icon is never just
the image: regenerate it, then wire the loader (and for a brand, its enum + `ALL`).
`scripts/*.sh` generate assets, not part of the build. The README banner is not made
here: it is `../generate-banner/projects/pandora/`, which keeps its own copy of the icon
and of the app shot, and `generate.sh` there writes `assets/banner.png`. The accent
colour is duplicated in code, in `build-logo.sh` and in that project's `content.yaml`;
the test guards the first two.
