# Engineering notes

These are the working notes from bringing this fork through Zpix, arqGBA, HDMI and the
automatic core updates, up to `v1.16.0-majirefy.9`. They are not a changelog: the
[release notes](RELEASE_NOTES.md) say what changed, and [DEVELOPMENT.md](DEVELOPMENT.md) says how
to build and test. This file says which decisions and device checks the next change must not
undo, and why some of the code looks stranger than it ought to.

## Getting a useful answer from the tests

- Run the focused suite for the code you touch before running everything. The whole workspace
  mixes host, device and DS builds; `DEVELOPMENT.md` lists the commands that are expected to
  pass on a development machine. A bare `cargo test` on macOS also builds the `input` target,
  which needs a host feature its tests do not ask for.
- Some failures belong to the machine, not the change. Before blaming a font or a layout, run
  the same test in a clean worktree at the parent commit. On this host, `header_index`,
  `render_clock`, `render_native`, `link_ui`, `sfx` and `studio_state` were among the tests
  failing or timing out. Check the baseline before changing tests.
- When a UI change fails a golden test, first render it and look. The helpful switches are
  `SLOT_RECORD_GOLDEN=1` for `render_layout_golden` and `UPDATE_SHOTS=1` for mute's
  `mute-view --test shots`. Only record after reading the picture; a screenshot update that
  hides a real overflow is worse than a red test.
- Layout tests that count pixels are useful, but they describe an old font's geometry too.
  Derive the new expectation from the typeface's metrics and the purpose of the test, not from
  the current output. The Zpix pass changed real expectations: a centred pointer landed on a
  half pixel, the board names picked a different shared size, and a spacer had to be measured
  from the new font.
- `render_*` tests write their frames, so a contact sheet of the new shots is quick to inspect
  with the image tools on the host. While working on HDMI, an ASCII-number check of the pixel
  rows was the fastest way to tell an uneven grid from an even one; the eye missed the period
  that the row counts made obvious.

## Zpix and text geometry

- Zpix lives in two places for display on both surfaces: `crates/slot-ui/assets/label.ttf` and
  `web/public/fonts/label.ttf`. They are the same file; replace both together. The licence is
  beside the asset and in `licenses/zpix.txt`, which the card packer and credits use.
- Slot's UI uses `fontdue`. Zpix has wide CJK coverage and different ascent, descent and cap
  boxes from the old face. That changes what centres text and what a "fits" test means even
  when the drawing code is untouched. Centre by the glyph's ink, not by its line box, where
  the centre has to look right: see `cap_centre` in `slot-ui/src/quick_menu.rs` and
  `draw_centred_on_ink` in mute's `mute-ui/src/chrome.rs`.
- In mute, all key-cap names (A, B, X, Y, L1, R1, L2, R2, START, SELECT) and the two arrow
  glyphs now share that ink-centred drawing. `every_key_name_is_centred_in_its_cap_by_its_ink`
  in `crates/mute-ui/src/chrome.rs` asserts exact symmetry; keep it there when a hint gains a
  new key. A line-box centring can look close and be a pixel low; the screenshot magnifier is
  not a substitute for measuring both edges.
- A font swap is not finished when the build passes. Recapture the layout golden file and all
  104 mute screenshots, inspect the light and dark sets (especially long CJK titles, help and
  the book screens), then run the suites again without the update switches.

## arqGBA, the other cores, and the automatic updater

- arqGBA is the renamed armGBA at a new upstream home. The name changes in more places than
  the enum: the core id stays `arqgba`, its dylib is `arq_gba_libretro.so`, and its libretro
  option prefix is `arq_gba_`. `Core::as_str()` cannot supply the library stem; that exception
  is in `crates/slot/src/core.rs::dylib_name`, and the updater's `REQUIRED` list, the packer,
  the option tests and the RTC paths all depend on it.
- Do not stop at the compile errors after such a rename. A player may have saved
  `selected_core=armgba` and may have states under `States/<platform>/armgba/`. The store
  accepts the old name for the core choice; `crates/slot/src/root.rs` moves old state folders
  to `arqgba`, merging without overwriting a file that already exists; the state server uses
  `Core::parse`. The tests named after armGBA cover those old-card cases.
- arqGBA needs its Arqulators submodule, but a plain GitHub source tarball does not contain it.
  The task downloads both archives, moves the matching Arqulators tree into
  `arqGBA-<pin>/arqulators`, and records the pair in the single `vendor/arqgba-src.tar.gz` (with
  hash and `.meta`) that `cores/arqgba/build.sh` and the card use. `ARQGBA_COMMIT` and
  `ARQULATORS_COMMIT` in `taskfile.yml` are the pins; CMake fails if the submodule is missing.
  Keep the source check and the card check on this one tarball.
- Upstream changes can make a local patch unnecessary or impossible. During the first refresh,
  mGBA no longer needed the FIFO DMA source-offset patch, while gpSP's `aw-session-reset.patch`
  had to be rewritten and now has its own focused test. Keep an eye on `git apply --check` and
  patch files; the updater deliberately treats a failed patch as a failure, not as a reason to
  update the pin. The mGBA libretro test's `dlopen` check is a host check and does not apply to
  the device's stripped `.so`; run only the checks that match the built artifact.
- The latest "stable" rule is intentionally simple. A core with a GitHub stable release uses
  it. libretro/mgba, libretro/gpsp and gambatte-libretro publish no GitHub releases, so the
  updater follows their default branch. libretro/mgba's 0.1.x tags are not mGBA's 0.10.x
  upstream releases and must not be mistaken for stable tags. Upstream can pin an arqGBA
  commit newer than the latest stable release (`v1.16.0-majirefy.9` carries 83fe after release
  v2.4 at 57068); the updater keeps the current pin when it descends from the stable commit
  instead of walking back. A newer stable release still wins, and diverged history stops the
  updater rather than choosing silently.
- `.github/scripts/update-core-pins.sh` only edits pins; the [workflow](.github/workflows/update-cores.yml)
  does the work. After a release it is started with `workflow_run`, not with the `release`
  event: events from a push made with the repository token do not start another workflow.
  The workflow creates a draft pull request, builds all five cores and runs the compatibility
  checks, and only marks it ready when they pass.
- Lessons from making that Linux job run: the runner must trust the checkout before `git`
  works (`safe.directory`); under `set -o pipefail`, `tar -tzf ... | grep -q` can fail with
  SIGPIPE when `grep` exits early, so test the archive without `-q` and redirect the output;
  DSperate's device shim needs `-DCMAKE_CXX_STANDARD=17`; it also needs Bookworm's Vulkan
  headers, so its job uses `rust:1-bookworm` instead of the release's Bullseye image. Do not
  add a Bullseye `sources.list` edit: that image uses a different apt source filename.
- The workflow's pull request is created by `GITHUB_TOKEN`. The repository setting Actions ›
  General › Workflow permissions must allow creating and approving pull requests. A pull
  request from that token can also wait for a manual approval before its own `pull_request`
  checks start; the build and compatibility checks inside the updater are the gate that
  matters for marking it ready.

## The fork's update channel

- The version has two naming generations: `1.16.0-bphenriques.N` is the old fork suffix and
  `1.16.0-majirefy.N` is this fork's. `fork_version` in `crates/slot/src/update.rs` keeps both
  readable and ranks the new suffix above the old for the same upstream version. An *old
  build* only knows the old suffix, so it cannot see a new-named release; that is why a card
  coming from the old channel needs one manual copy of `System/` before OTA takes over.
  Changing the suffix is therefore a compatibility change, not just text.
- `LATEST` and `RELEASES` point at `Majirefy/slot`; `BASEOS_RELEASES` still points at
  pvaibhav's BaseOS releases because BaseOS remains the other half of the update. The
  release workflow builds `versions.json` with `SLOT_REPO=github.repository`, so the same
  workflow publishes the right file for any repository. Keep these two ideas separate.
- Fork release tags must be annotated and carry the `Checked: <commit>` trailer that
  `task tag` writes; the release workflow refuses a tag whose commit did not get that check.
  The releases are ordinary GitHub Releases with a zip, `versions.json`, and the optional
  artwork pack — not only Git tags.
- The nightly thing that looks like a release is a draft PR from the core updater. It stays
  draft until its builds and checks pass; merging it only changes the pins. Publish a new
  `majirefy.N` tag afterwards for those pins to reach a card, as was done for `.8`.

## HDMI on the RG SP

- BaseOS mounts the sunxi display engine's debugfs at `/sys/kernel/debug/dispdbg` on the H700.
  The frontend owns the switch because it owns the framebuffer: before EGL opens a new size the
  display engine has to switch output and the framebuffer geometry and DE layer have to be
  changed. BaseOS also runs on KMS boards; `crates/slot/src/hdmi.rs` only acts for H700
  targets with a known panel size. Do not enable it blindly for RK3568.
- Hotplug is detected from extcon (`/sys/class/extcon/hdmi...`) and checked against
  `/sys/class/disp/disp/attr/sys`, which contains `"hdmi output"` while the TV drives the
  screen. `device_app.rs` compares the state every 500 ms only when the node is readable and
  asks `frontend.relaunch()` on a change. The restart is deliberate: the audio thread and the
  EGL surface must be made again for the new size; a resize in place would keep a surface and
  an ALSA writer for the old output. An unplug that returns while `frontend.relaunch()` is
  settling is picked up on the next start.
- The switch sequence is the H700 BSP's: blank fb0, write `dispdbg` command `switch` with the
  HDMI or LCD parameter, wait for the output sysfs to report the expected state, set fb0's
  `xres/yres` to 1280×720 with a double-height virtual buffer, commit the fb0 layer, then
  unblank. Success depends on setting the layer request's `channel = 1` and `layer_id = 0`:
  GET and SET address the layer through those fields, so a zeroed request reads and writes
  layer 0 on channel 0 and leaves the framebuffer layer untouched. That was the black screen
  in `.1`. The constants and the `#[repr(C)]` structures are byte-for-byte checked by tests;
  the hardware calls cannot be.
- When the TV is active, ALSA picks the `ahubhdmi` card first. `crates/slot/src/audio/usb.rs`
  takes the HDMI flag before the USB flag, then the ordinary fallbacks. The flag comes from
  the display sysfs, not from the cable alone, so it is not chosen during the switch. Leaving
  HDMI reopens the default output in the relaunched frontend.

### Why a 720p TV draws an 864×486 canvas

- 1280×720 was far too many pixels for the H700's GPU alongside emulation, and the first
  reductions were not enough. 960×540 was still audible as stutter; 854×480 fixed the work
  cost but made the grid and dot shaders worse. 854 does not divide into 1280 evenly:
  `1280/854 = 1.4988…`, so one screen pixel in the middle breaks the otherwise alternating
  sampling and looks like a vertical line. Correct-looking aspect ratio is not enough.
- The canvas now keeps both axes at 864×486 (16:9), gets a 4/3 viewport of 1152×648 at
  (64, 36), and leaves the rest black. The game area stays at 3× before the viewport, so every
  three canvas pixels become four screen pixels; the grid and dot patterns stay even across
  the picture. `drawing_pixels`, `tv_rect`, `Overlay frame`, `frame_size_for`, the game layout
  and the placeholder all have to agree on this size. Change them together, and never
  regress to "just scale to the whole panel".
- 640×360 was also tried; it is 16:9 but the 640×480 UI's `inset_y` goes negative, and the
  quick-menu/status rows overlap or disappear. It is not a free win. If that path is ever
  wanted, the UI layout has to be made to work at that height first.
- The placeholder bezel is green (`app.rs`'s `PLACEHOLDER_BEZEL`) for a missing native bezel.
  A TV is not a handheld panel and has no bezel to fill, so `placeholder_bezel` returns none
  while the drawing size differs from the panel size; the uncovered part stays black.
- Use the existing `render_canvas_fill`/`render_shelf` test harness at 1280×720 to look at the
  TV layout before an SD card is involved. Measure the row/column runs as well as looking:
  the eye saw "mostly fine" on 864×486 when the sampling at a few horizontal boundaries was
  still worth checking.

## More than one repository: mute

- The player is pinned by revision in `crates/slot/Cargo.toml`. A player fix belongs in
  [Majirefy/mute-player](https://github.com/Majirefy/mute-player); push it there, move the
  `rev`, and update `Cargo.lock`. To try it before pushing, use the local `[patch]` in the
  ignored `.cargo/config.toml` — never commit that file. Its paths must be absolute here:
  the task extracts the music folder with `cargo metadata` and a relative path containing a
  space is torn apart by xargs. (That is why `MUTE_MUSIC` in the task is quoted now.)
- Keys in slot and mute describe the same device but have separate text and colour rules.
  Mute's screenshot tour is its source of truth for looks; `mute/tests/rules.rs` enforces its
  own word, colour, motion and thread rules. slot's screenshot tour is the host's.

## Release checks that are easy to forget

- `task check:music` must pass with the new slot `Cargo.toml` revision; when working against
  a local mute checkout, `task footprint` needs an upstream remote reference for pvaibhav
  (we fetched `pvaibhav/slot`'s `pvaibhav-improvements` branch as a remote-tracking ref).
- `task lint`, `task lint:device`, `task lint:nds` and `task test:card` checked the last
  release. `tools/check-card-tree.sh` must know every license file and every `.so` name,
  including `arq_gba_libretro.so`, or a card can boot while the package check says it is
  fine and later fail on a missing core.
- Bump all three places that name the release (`RELEASE_NOTES.md` heading, README and
  DEVELOPMENT's current version), then run the release tag helper. A tag whose commit hasn't
  passed the check is refused by the workflow. Pushing the tag publishes the Release; verify
  that the GitHub Release page has assets, that `versions.json` points at the new zip and the
  zip's SHA-256 matches the asset digest before telling a tester to download it.

The display, font and input changes were exercised on an RG SP running BaseOS; the core
updater and its Linux builds run in GitHub Actions. The parts that cannot be tested in CI
are the ones to test again on the next device: actual HDMI modes on the TV, the extcon node
names on another H700 model, and the audio route with a headphone or USB adapter also present.
