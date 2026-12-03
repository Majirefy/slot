use std::path::PathBuf;
use std::time::{Duration, Instant};

use slot::app::BottomSource;
use slot::frontend::Frontend;
use slot::input::DeviceInput;
use slot::pacing::{FlipWatch, FramePacer, PresentPacer};
use slot::panel_turn::{panel_turn, PanelTurn};
use slot::screen::Screen;
use slot_gfx::hdmi::{self, CableWatch};
use slot_gfx::{Compositor, DsPass, DsScreen, FbdevSurface, KmsSurface, Surface};
use slot_power::{trace_first_frame, DevicePlatform};

const CARD: &str = "/mnt/sdcard";

const STEP_TIMEOUT: Duration = Duration::from_millis(12);

const LOG_SYNC: Duration = Duration::from_secs(1);

pub fn run() {
    let mut cpu = slot_power::CpuGovernors::new();
    cpu.set(slot_power::CpuGovernor::Schedutil);
    slot::boot_time::mark("start");
    // Put the picture on a TV if an HDMI cable is in, or back on the panel if
    // it was on one and the cable is out. This has to happen before graphics
    // start, and before any other thread, so sound can be told where to go.
    let hdmi_paths = hdmi::Paths::default();
    let target = slot::baseos::var("BASEOS_TARGET");
    let synced = hdmi::sync(&hdmi_paths, hdmi::panel_for(target.as_deref()));
    let on_tv = synced.on_tv;
    if on_tv {
        std::env::set_var("SLOT_AUDIO_HDMI", "1");
    }
    slot::boot_time::mark("hdmi");
    let _ = std::thread::Builder::new()
        .name("slot-fonts".into())
        .spawn(slot_ui::warm_fonts);
    let audio = std::thread::Builder::new()
        .name("slot-audio-open".into())
        .spawn(slot::audio::opened_sink);
    let root = std::env::var_os("SLOT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(CARD));
    let opened: Result<Box<dyn Surface>, _> = match slot::baseos::var("BASEOS_PLATFORM").as_deref()
    {
        Some("rk3568") => KmsSurface::new().map(|s| Box::new(s) as Box<dyn Surface>),
        _ if on_tv => {
            // Slot may have been started by BaseOS while already on HDMI, in
            // which case sync made no switch and left no size. Always open at
            // the HDMI framebuffer, never with the panel's gamma calibration.
            let size = synced.fb.unwrap_or(hdmi::HDMI_FB);
            FbdevSurface::hdmi(size).map(|s| Box::new(s) as Box<dyn Surface>)
        }
        _ => match synced.fb {
            // A size left by the driver coming back from HDMI still gets the
            // panel's calibration applied.
            Some(size) => FbdevSurface::sized(size).map(|s| Box::new(s) as Box<dyn Surface>),
            None => FbdevSurface::new().map(|s| Box::new(s) as Box<dyn Surface>),
        },
    };
    let mut surface = match opened {
        Ok(s) => s,
        Err(e) => {
            eprintln!("slot: {e}");
            return;
        }
    };
    slot::boot_time::mark("surface");
    let mut compositor = match Compositor::new(&*surface) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("slot: {e}");
            return;
        }
    };
    slot::boot_time::mark("compositor");
    let panel = surface.window_size();
    let env = |key| std::env::var(key).ok();
    // A TV is never turned, whatever the panel needs.
    let turn = match on_tv {
        true => PanelTurn::None,
        false => panel_turn(
            panel,
            slot::baseos::var("BASEOS_PANEL_ROTATION_CCW").as_deref(),
            env("SLOT_ROTATE").as_deref(),
        ),
    };
    let turned = turn != PanelTurn::None;
    let window = if turned { (panel.1, panel.0) } else { panel };
    eprintln!(
        "slot: baseos target {}, model {}, rotation ccw {}",
        slot::baseos::var("BASEOS_TARGET").unwrap_or_default(),
        slot::baseos::var("BASEOS_MODEL").unwrap_or_default(),
        slot::baseos::var("BASEOS_PANEL_ROTATION_CCW").unwrap_or_default()
    );
    eprintln!(
        "slot: panel {}x{}, canvas {}x{}, turn {turn:?}",
        panel.0, panel.1, window.0, window.1
    );
    if turned {
        if let Err(e) = compositor.set_panel_turn(panel, turn == PanelTurn::Ccw) {
            eprintln!("slot: {e}");
            return;
        }
    }
    let platform = DevicePlatform::new(root.clone());
    eprintln!("slot: {}", platform.report());
    platform.trace_boot();
    slot::boot_time::mark("platform");
    let sink = match audio.map(|h| h.join()) {
        Ok(Ok(sink)) => sink,
        _ => slot::audio::opened_sink(),
    };
    slot::boot_time::mark("audio");
    let mut frontend = Frontend::boot_with(Box::new(platform), sink);
    frontend.set_external_display(on_tv);
    slot::boot_time::mark("frontend");
    let target = target.unwrap_or_default();
    let keymap = slot::input::evdev::Keymap::of_system();
    frontend.set_left_stick(keymap.has_stick(&target));
    frontend.upload_boot_faces(&mut compositor);
    slot::boot_time::mark("faces");
    frontend.upload_bezel(&mut compositor, window);
    slot::boot_time::mark("bezel");
    let mut input = DeviceInput::open(keymap, &root);
    slot::boot_time::mark("input");
    if slot::kid::unlock_chord(input.held_at_open()) {
        frontend.app_mut().unlock_kid_mode();
    }
    let card = root.clone();
    let _ = std::thread::Builder::new()
        .name("slot-bootlogo".into())
        .spawn(move || {
            slot::bootlogo::refresh(&card);
            slot::root::sweep_temps(&card);
        });
    let _ = std::thread::Builder::new()
        .name("slot-logsync".into())
        .spawn(sync_log_writes);
    let mut drawn = false;
    let mut ds = match surface.panel_count() > 1 {
        true => DsPass::new()
            .map_err(|e| eprintln!("slot: ds pass: {e}"))
            .ok(),
        false => None,
    };
    frontend.set_two_panels(ds.is_some());
    let show_fps = root.join(SHOW_FPS).is_file();
    let mut ds_overlay = DsOverlayTextures::default();
    let mut fps = Fps::default();
    // On a TV the worker keeps the unlock it has had since the presents
    // went on the flip clock: tried present-locked on the device, its ticks
    // fell off the game's native clock and the sound ring starved — the
    // music broke up. Unlocked, it paces itself at the game's native rate
    // and the sound fills it, while the presents hold 60 all the same. The
    // panel holds its deadline and keeps the present-locked path.
    if !on_tv {
        frontend.drive_emulator();
    }
    let mut pacer = FramePacer::new(Instant::now());
    let mut present = PresentPacer::new();
    let mut flips = FlipWatch::new();
    let mut presented = false;
    let (mut frames, mut steps, mut stale) = (0u32, 0u32, 0u32);
    let mut said = Instant::now();
    let mut rest = None;
    let mut bottom_blank = false;
    let mut cable = CableWatch::new(hdmi_paths, on_tv);
    loop {
        let began = Instant::now();
        // The EGL driver cannot change size once started, so a cable plugged
        // in or pulled out means saving, exiting, and being started again by
        // BaseOS, which then puts the picture where the cable says.
        if cable.changed(began) {
            eprintln!("slot: hdmi: the cable changed, saving and starting again");
            frontend.relaunch();
            return;
        }
        let deadline = pacer.deadline(frontend.frame_clock(), began);
        if let Some(most) = rest {
            input.rest(most);
            // Rested, the frame is due now, and none is owed for the while it rested.
            pacer = FramePacer::new(Instant::now());
            presented = false;
        } else if let Some(at) = present.plan(began).filter(|_| on_tv && presented) {
            // On the TV the last swap tells when the next flip comes; wake so
            // this frame's work and swap land just on it. The fbdev swap only
            // blocks when it misses the flip, so sleeping for the game's
            // deadline alone lets the swap straddle two — the alternating
            // 13/28 ms presents that cost a third of the presents.
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
        } else if let Some(left) = deadline.checked_duration_since(Instant::now()) {
            std::thread::sleep(left);
        }
        let woke = Instant::now();
        input.steer_with_stick(frontend.app().left_stick_dpad());
        frontend.advance(&mut input);
        cpu.set(frontend.cpu_governor());
        frontend.set_ds_touch(input.touch());
        if frontend.restarting() {
            cpu.restore();
            frontend.restart();
        }
        if frontend.relaunching() {
            frontend.relaunch();
            return;
        }
        if frontend.repairing() {
            cpu.restore();
            frontend.repair();
        }
        if frontend.powering_off() {
            cpu.restore();
            frontend.poweroff();
            return;
        }
        if slot::crash::stopping() {
            eprintln!("slot: told to stop, saving first");
            frontend.stop();
            return;
        }
        let due = pacer.due(frontend.frame_clock(), Instant::now());
        for step in 0..due {
            if step > 0 {
                frontend.advance(&mut input);
                cpu.set(frontend.cpu_governor());
            }
            let late = frontend.step_emulator(STEP_TIMEOUT);
            steps += 1;
            stale += u32::from(late);
            if !pacer.stepped(frontend.frame_clock(), Instant::now()) || late {
                break;
            }
        }
        // Nothing new to show, the lid closed or the music still: its last frame stays up; and
        // with nothing due of itself either, the loop rests until a button or the lid.
        let next = frontend.app().next_frame();
        rest = next.rest;
        if next.still {
            presented = false;
            continue;
        }
        frontend.render(&mut compositor, window);
        let ds_frame = frontend.ds_frame();
        if let (Some(pass), Some(frame)) = (ds.as_mut(), ds_frame) {
            pass.set_grade(compositor.grade());
            ds_overlay.sync(pass, frontend.ds_overlay());
            pass.upload(frame);
            if frontend.ds_direct() && show_fps {
                let shown = fps.sample(frontend.frames_published(), Instant::now());
                pass.draw_fps(shown, surface.window_size());
            }
        }
        let swap = Instant::now();
        if let Err(e) = surface.swap() {
            eprintln!("slot: {e}");
            frontend.stop();
            return;
        }
        let swap_took = swap.elapsed();
        // Feed the display's own answer back: how long the frame took to get
        // here, and whether the swap blocked on a flip it can be timed by.
        if on_tv {
            presented = true;
            present.swapped(swap - woke, swap_took > Duration::from_millis(1));
            if flips.swapped(swap_took > Duration::from_millis(18)) {
                // Every swap blocking well past a flip for about a second is
                // the alias lock: the learned plan drifted onto a slower
                // alias of the refresh and the presents stammer. Drop the
                // plan and re-anchor from the game's deadline until a swap
                // times the display again.
                eprintln!("slot: pace: flip watch fired, re-anchoring presents");
                present = PresentPacer::new();
                flips = FlipWatch::new();
                presented = false;
            }
        }
        if let Some(pass) = ds.as_ref() {
            let power = frontend.ds_frame().map(|_| frontend.screen_power());
            let source = frontend.bottom_source();
            let drawn = match source {
                BottomSource::Compositor => {
                    draw_menu_below(&mut *surface, &mut frontend, &mut compositor, window)
                }
                BottomSource::DsScreen => draw_bottom(&mut *surface, pass, power),
                BottomSource::Black if bottom_blank => Ok(()),
                BottomSource::Black => draw_bottom(&mut *surface, pass, None),
            };
            bottom_blank = source == BottomSource::Black && drawn.is_ok();
            if let Err(e) = drawn {
                eprintln!("slot: bottom panel: {e}");
                ds = None;
                frontend.set_two_panels(false);
            }
        }
        slot::latency::swapped(swap_took.as_secs_f64() * 1000.0);
        // Drawn, it may rest at once until its next step, not a frame later.
        rest = frontend.app().rest_for();
        if slot::latency::tracing() {
            frames += 1;
            if frames == 600 {
                eprintln!(
                    "slot: pace: {frames} presents, {steps} steps, {stale} stale, {:.2} presents/s, {:.2} nominal fps, {} missed game periods",
                    frames as f64 / said.elapsed().as_secs_f64(),
                    1.0 / frontend.frame_clock().period.as_secs_f64(),
                    pacer.dropped
                );
                (frames, steps, stale) = (0, 0, 0);
                said = Instant::now();
            }
        }
        if !drawn {
            drawn = true;
            slot::boot_time::mark("first frame");
            trace_first_frame();
        }
    }
}

const SHOW_FPS: &str = "System/show-fps.on";
const FPS_EVERY: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Fps {
    since: Option<(Instant, u64)>,
    shown: f32,
}

impl Fps {
    fn sample(&mut self, published: u64, now: Instant) -> f32 {
        match self.since {
            Some((at, from)) if now - at >= FPS_EVERY => {
                self.shown = published.saturating_sub(from) as f32 / (now - at).as_secs_f32();
                self.since = Some((now, published));
            }
            Some(_) => {}
            None => self.since = Some((now, published)),
        }
        self.shown
    }
}

#[derive(Default)]
struct DsOverlayTextures {
    serial: u64,
    textures: Vec<u32>,
}

impl DsOverlayTextures {
    fn sync(&mut self, pass: &mut DsPass, decoded: Option<&slot::overlay::DecodedOverlay>) {
        let Some(decoded) = decoded.filter(|d| d.serial != self.serial) else {
            return;
        };
        self.serial = decoded.serial;
        for tex in self.textures.drain(..) {
            pass.delete_overlay_texture(tex);
        }
        let mut upload = |image: &Option<slot::overlay::Rgba>| {
            image.as_ref().map(|(w, h, rgba)| {
                let tex = pass.create_overlay_texture(*w, *h, rgba);
                self.textures.push(tex);
                (tex, *w, *h)
            })
        };
        let tile = upload(&decoded.tile);
        let both = upload(&decoded.both).map(|(tex, _, _)| tex);
        let top = upload(&decoded.top).map(|(tex, _, _)| tex).or(both);
        let bottom = upload(&decoded.bottom).map(|(tex, _, _)| tex).or(both);
        let shown = tile.is_some() || top.is_some() || bottom.is_some();
        pass.set_overlay(shown.then_some(slot_gfx::DsOverlay { tile, top, bottom }));
    }
}

fn draw_menu_below(
    surface: &mut dyn Surface,
    frontend: &mut Frontend,
    compositor: &mut Compositor,
    window: (u32, u32),
) -> Result<(), slot_gfx::GfxError> {
    surface.select_panel(1)?;
    frontend.render_screen(compositor, window, Screen::Bottom);
    let swapped = surface.swap();
    surface.select_panel(0)?;
    swapped
}

fn draw_bottom(
    surface: &mut dyn Surface,
    pass: &DsPass,
    power: Option<f32>,
) -> Result<(), slot_gfx::GfxError> {
    surface.select_panel(1)?;
    let panel = surface.window_size();
    match power {
        Some(t) => pass.draw_screen_powered(DsScreen::Bottom, panel, t),
        None => pass.clear(panel),
    }
    let swapped = surface.swap();
    surface.select_panel(0)?;
    swapped
}

fn sync_log_writes() {
    let mut synced = 0;
    loop {
        std::thread::sleep(LOG_SYNC);
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(2, &mut st) } != 0 {
            return;
        }
        if st.st_size != synced {
            #[cfg(target_os = "linux")]
            unsafe {
                libc::syncfs(2);
            }
            synced = st.st_size;
        }
    }
}
