---
name: slot-fork-changes
description: Use when changing this fork's RG SP display or HDMI, Zpix and UI text geometry, arqGBA or other emulator core pins, automatic core updates, or the Majirefy update channel; also use when a device symptom contradicts the tests.
---

# Fork changes on the RG SP

Read [`ENGINEERING-NOTES.md`](../../../ENGINEERING-NOTES.md) first, then the rules in
[`AGENTS.md`](../../../AGENTS.md) and the build guide in
[`DEVELOPMENT.md`](../../../DEVELOPMENT.md). The notes explain why; this is the order to work
in and the checks not to drop.

## Find the real baseline

1. Run the focused tests, then render the affected screen. A failing golden is a picture to
   inspect, not a file to overwrite. On an ambiguous failure, run the same test in a clean
   worktree at the parent commit.
2. Use `UPDATE_SHOTS=1 cargo test -q -p mute-view --test shots` only after reading mute's
   `target/shots/` contact sheet. Use `SLOT_RECORD_GOLDEN=1` only after checking the four changed
   layout frames. Re-run both without the switch.
3. The RG SP's HDMI modes, audio card and extcon nodes are not in CI. Say what was seen on the
   device separately from what a test proves.
4. Host-only input tests need the host feature; they are not broken by a device change.

## Zpix and alignment

- The same font is in `crates/slot-ui/assets/label.ttf` and `web/public/fonts/label.ttf`; move
  both and keep `licenses/zpix.txt` and the asset notice current.
- Centre glyphs by ink when the result is judged visually: the quick-menu pointer/cap and
  mute's key caps. Keep mute's `every_key_name_is_centred_in_its_cap_by_its_ink` passing.
- After text or font changes, regenerate slot's layout golden and all 104 mute screenshots,
  look at light and dark screens (long CJK titles, help, books), then run the suites clean.
  `task check:music` is the gate.

## Cores and their updater

- `armgba` → `arqgba` is not a blind rename: the core id is `arqgba`, the library is
  `arq_gba_libretro.so`, and libretro options are `arq_gba_*`. Check `dylib_name` in
  `crates/slot/src/core.rs`, the updater's `REQUIRED`, packer, option tests and RTC paths.
- Keep an old card working: accept `selected_core=armgba`, migrate `States/**/armgba/` to
  `arqgba` without overwriting files, and resolve the old state-server name through
  `Core::parse`.
- arqGBA needs the Arqulators submodule, but it is not inside a plain GitHub tarball. The task
  plugs it into one `vendor/arqgba-src.tar.gz`; don't bring back the old separate
  `arqulators-src` archive. `ARQGBA_COMMIT` and `ARQULATORS_COMMIT` are the pins in
  `taskfile.yml`.
- Do not update a pin past a failing local patch or test. mGBA's FIFO DMA patch was retired;
  gpSP's `aw-session-reset.patch` was rewritten for upstream. The updater must fail visibly.
- Cores with GitHub stable releases follow them; libretro/mgba, gpsp and gambatte have no such
  release and follow their default branches. Do not mistake libretro/mgba's 0.1.x tags for
  mGBA releases. Keep a current arqGBA pin that descends from the latest stable; only a
  genuinely newer stable release may replace it.
- `.github/workflows/update-cores.yml` starts after a release with `workflow_run`; it opens a
  draft PR and marks it ready only after the aarch64 cores and compatible checks pass. Keep
  `safe.directory`, pipefail-safe `tar` checks, C++17 for DSperate, the Bookworm image, and
  no Bullseye apt-source edit. GitHub Actions must be allowed to create and approve PRs.
- After merging an updater PR, publish a new `majirefy.N` release for the pins to reach cards.

## HDMI and the 720p drawing size

- `crates/slot/src/hdmi.rs` acts only on H700 with a known panel. It uses the sunxi debugfs
  switch, resizes fb0 to 1280×720 double height, commits the fb0 layer, and unblanks. The layer
  request must name **channel 1, layer 0**; a zeroed config writes another layer and leaves a
  black screen. Unit tests only check bytes and decisions; device checks remain required.
- On a plug/unplug, `device_app.rs` relaunches the frontend so EGL and ALSA are reopened for the
  new output. HDMI is picked first in the audio device list, before USB.
- Do not change one of these in isolation: `drawing_pixels` (864×486 for 1280×720),
  `tv_rect` (1152×648 at 64,36), `frame_size_for`, game layout, `overlay_frame`, and the
  no-placeholder rule for TV. The 4/3 viewport keeps integer-scaled grid/dot effects even.
  Full-panel 854×480 caused a centre-right seam; 640×360 broke the UI; 1280×720 and 960×540
  left audio stuttering. Use slot-gfx's layout tests and `render_canvas_fill` at 1280×720.
- The TV's uncovered area is black, not the green `PLACEHOLDER_BEZEL` meant for a missing native
  bezel. Verify that by rendering before changing the predicate.

## The other repository and a release

- Mute lives in `Majirefy/mute-player`, pinned by `rev` in `crates/slot/Cargo.toml`. Push there,
  move the rev and `Cargo.lock`; a local path patch belongs only in ignored
  `.cargo/config.toml`. `task check:music` must pass against the new rev.
- `fork_version` in `crates/slot/src/update.rs` ranks `majirefy.N` above legacy `bphenriques.N`.
  Keep both readable; an old build cannot see a new suffix. Update URLs go to Majirefy/slot,
  BaseOS still goes to pvaibhav/BaseOS.
- A fork tag is annotated and carries `Checked: <commit>`; the workflow refuses otherwise. Put
  the new version in `RELEASE_NOTES.md`, `README.md`, `DEVELOPMENT.md`; then use the
  [`release` skill](../release/SKILL.md). Only release on the owner's explicit go.
