//! HDMI output on the H700's sunxi display engine.
//!
//! BaseOS mounts the display engine's debugfs control surface. The frontend owns
//! the switch because it owns the framebuffer: the framebuffer has to be resized
//! and its DE layer committed before EGL opens it at the new size.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

#[cfg(target_os = "linux")]
use std::time::Duration;

const OUTPUT_SYS: &str = "/sys/class/disp/disp/attr/sys";
const EXTCON: [&str; 3] = [
    "/sys/class/extcon/hdmi/state",
    "/sys/class/extcon/hdmi/cable.0/state",
    "/sys/class/extcon/hdmi/cable.1/state",
];
#[cfg(target_os = "linux")]
const DISPDBG: &str = "/sys/kernel/debug/dispdbg";
#[cfg(target_os = "linux")]
const FB_BLANK: &str = "/sys/class/graphics/fb0/blank";
#[cfg(target_os = "linux")]
const FB_DEV: &str = "/dev/fb0";
#[cfg(target_os = "linux")]
const DISP_DEV: &str = "/dev/disp";

pub const HDMI_SIZE: (u32, u32) = (1280, 720);
#[cfg(target_os = "linux")]
const HDMI_OUTPUT_SIZE: (u32, u32) = (1920, 1080);
#[cfg(target_os = "linux")]
const DISP_SWITCH_HDMI: &str = "4 10 0 0 0x4 0x101 0 0 0 8";
#[cfg(target_os = "linux")]
const DISP_SWITCH_LCD: &str = "1 0";
#[cfg(target_os = "linux")]
const FB_ACTIVATE_NOW_FORCE: u32 = 0x80;
/// fb0 is bound to channel 1, layer 0 by the kernel's fbdev glue. Both
/// DISP_LAYER_GET_CONFIG and DISP_LAYER_SET_CONFIG address the layer through
/// these fields, so a zeroed request would quietly read and write another one.
#[cfg(target_os = "linux")]
const FB_LAYER_CHANNEL: u32 = 1;
#[cfg(target_os = "linux")]
const FB_LAYER_ID: u32 = 0;

/// The RG SP and the other H700 panels: the physical framebuffer size before
/// HDMI replaced it. Unlisted targets keep their hands off the display engine.
fn panel_size(target: &str) -> Option<(u32, u32)> {
    Some(match target {
        "rg28xx" => (480, 640),
        "rg34xx" | "rg34xxsp" | "rgsp" => (720, 480),
        "rgcubexx" => (720, 720),
        "rg35xxplus" | "rg35xxh" | "rg35xxpro" | "rg35xxsp" | "rg40xxh" | "rg40xxv" => (640, 480),
        _ => return None,
    })
}

fn read_plug(path: &str) -> Option<bool> {
    std::fs::read_to_string(path)
        .ok()?
        .trim()
        .parse::<i32>()
        .ok()
        .map(|state| state > 0)
}

/// Is the HDMI cable plugged in? The H700 kernels expose the extcon state at
/// one of a few paths depending on the port.
pub fn connected() -> Option<bool> {
    EXTCON.iter().find_map(|path| read_plug(path))
}

/// Does the disp driver currently drive HDMI? Its sysfs status names the active
/// output; `"hdmi output"` is the string the H700 BSP writes there.
pub fn output_is_hdmi() -> Option<bool> {
    output_says_hdmi(&std::fs::read_to_string(OUTPUT_SYS).ok()?)
}

fn output_says_hdmi(status: &str) -> Option<bool> {
    (!status.is_empty()).then(|| status.contains("hdmi output"))
}

/// The output a plugged/unplugged change asks for, or `None` when the live
/// output already matches the cable. All inputs have to be readable: a missing
/// sysfs node must not turn a transient read error into a display switch.
fn desired_change(plugged: Option<bool>, active: Option<bool>) -> Option<bool> {
    match (plugged?, active?) {
        (plugged, active) if plugged != active => Some(plugged),
        _ => None,
    }
}

/// A readable cable state that differs from the one the session started with.
/// Transient unreadable states do not ask for a relaunch.
pub fn cable_changed(before: Option<bool>, now: Option<bool>) -> bool {
    matches!((before, now), (Some(before), Some(now)) if before != now)
}

fn target_size() -> Option<(u32, u32)> {
    let target = crate::baseos::var("BASEOS_TARGET")?;
    panel_size(&target)
}

/// Bring the display in line with the cable before a surface is opened. A
/// hotplug detected later only relaunches; the next start runs this with no EGL
/// surface alive, as the display-engine switch requires.
pub fn sync() -> Option<bool> {
    if crate::baseos::var("BASEOS_PLATFORM").as_deref() != Some("h700") || target_size().is_none() {
        return None;
    }
    let active = output_is_hdmi()?;
    if let Some(want) = desired_change(connected(), Some(active)) {
        if let Err(e) = switch(want) {
            eprintln!("slot: hdmi: could not switch to {}: {e}", named(want));
            return Some(active);
        }
    }
    Some(output_is_hdmi().unwrap_or(active))
}

fn named(hdmi: bool) -> &'static str {
    if hdmi {
        "HDMI"
    } else {
        "the panel"
    }
}

#[cfg(target_os = "linux")]
fn switch(hdmi: bool) -> Result<(), String> {
    use std::io::Write as _;

    let (fb_w, fb_h) = if hdmi {
        HDMI_SIZE
    } else {
        target_size().ok_or("unknown panel size")?
    };
    let (out_w, out_h) = if hdmi { HDMI_OUTPUT_SIZE } else { (fb_w, fb_h) };
    let switched = (|| -> Result<(), String> {
        put(FB_BLANK, "4")?;
        let _ = clear_framebuffer();
        put(&format!("{DISPDBG}/name"), "disp0")?;
        put(&format!("{DISPDBG}/command"), "switch")?;
        put(
            &format!("{DISPDBG}/param"),
            if hdmi {
                DISP_SWITCH_HDMI
            } else {
                DISP_SWITCH_LCD
            },
        )?;
        put(&format!("{DISPDBG}/start"), "1")?;

        wait_for_output(hdmi);
        set_framebuffer_size(fb_w, fb_h)?;
        commit_layer_geometry(fb_w, fb_h, out_w, out_h);
        std::thread::sleep(Duration::from_millis(250));
        put(FB_BLANK, "0")?;
        // Unblanking can make the driver restore its old layer once more.
        commit_layer_geometry(fb_w, fb_h, out_w, out_h);
        Ok(())
    })();
    if switched.is_err() {
        let _ = put(FB_BLANK, "0");
    } else {
        eprintln!("slot: hdmi: switched to {}", named(hdmi));
    }
    let _ = std::io::stderr().flush();
    switched
}

#[cfg(not(target_os = "linux"))]
fn switch(_hdmi: bool) -> Result<(), String> {
    Err("HDMI switching is only available on Linux".into())
}

#[cfg(target_os = "linux")]
fn put(path: &str, body: &str) -> Result<(), String> {
    std::fs::write(path, body).map_err(|e| format!("{path}: {e}"))
}

#[cfg(target_os = "linux")]
fn wait_for_output(hdmi: bool) {
    for _ in 0..60 {
        if output_is_hdmi() == Some(hdmi) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(150));
}

#[cfg(target_os = "linux")]
fn clear_framebuffer() -> std::io::Result<()> {
    use std::io::Write as _;

    let mut fb = std::fs::OpenOptions::new().write(true).open(FB_DEV)?;
    let zeros = [0u8; 4096];
    while fb.write(&zeros)? > 0 {}
    Ok(())
}

#[cfg(target_os = "linux")]
fn set_framebuffer_size(w: u32, h: u32) -> Result<(), String> {
    use std::mem::MaybeUninit;
    use std::os::fd::AsRawFd;

    let fb = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(FB_DEV)
        .map_err(|e| format!("{FB_DEV}: {e}"))?;
    let mut info = MaybeUninit::<FbVarScreeninfo>::zeroed();
    // SAFETY: `info` is live for this call and the kernel writes the
    // FBIOGET_VSCREENINFO structure through the pointer.
    if unsafe { libc::ioctl(fb.as_raw_fd(), FBIOGET_VSCREENINFO, info.as_mut_ptr()) } < 0 {
        return Err(format!(
            "FBIOGET_VSCREENINFO: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: a successful FBIOGET_VSCREENINFO initialised the whole structure.
    let mut info = unsafe { info.assume_init() };
    info.xres = 0;
    info.yres = 0;
    info.xres_virtual = 0;
    info.yres_virtual = 0;
    info.bits_per_pixel = 32;
    // SAFETY: the same live structure is passed to the driver.
    let _ = unsafe { libc::ioctl(fb.as_raw_fd(), FBIOPUT_VSCREENINFO, &mut info) };
    std::thread::sleep(Duration::from_millis(250));

    info.xres = w;
    info.yres = h;
    info.xres_virtual = w;
    info.yres_virtual = h * 2;
    info.xoffset = 0;
    info.yoffset = 0;
    info.bits_per_pixel = 32;
    info.activate = FB_ACTIVATE_NOW_FORCE;
    // SAFETY: `info` is a live fb_var_screeninfo and the driver reads it for
    // this call.
    if unsafe { libc::ioctl(fb.as_raw_fd(), FBIOPUT_VSCREENINFO, &mut info) } < 0 {
        return Err(format!(
            "FBIOPUT_VSCREENINFO {w}x{h}: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn commit_layer_geometry(fb_w: u32, fb_h: u32, out_w: u32, out_h: u32) {
    use std::os::fd::AsRawFd;

    let Ok(disp) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(DISP_DEV)
    else {
        eprintln!("slot: hdmi: {DISP_DEV} did not open");
        return;
    };
    let mut applied = false;
    for _ in 0..20 {
        let mut config = framebuffer_layer();
        // SAFETY: DISP_LAYER_GET_CONFIG reads the channel and layer in
        // `config` and writes that layer's state through the pointer.
        if unsafe {
            libc::ioctl(
                disp.as_raw_fd(),
                DISP_LAYER_GET_CONFIG as libc::c_ulong,
                [0usize, &mut config as *mut LayerConfig as usize, 1, 0].as_mut_ptr(),
            )
        } < 0
        {
            eprintln!("slot: hdmi: DISP_LAYER_GET_CONFIG failed");
            return;
        }
        config.enable = true;
        let fb = config.info.fb_mut();
        for size in &mut fb.size {
            size.width = fb_w;
            size.height = fb_h * 2;
        }
        fb.crop.x = 0;
        fb.crop.y = 0;
        fb.crop.width = i64::from(fb_w) << 32;
        fb.crop.height = i64::from(fb_h) << 32;
        config.info.screen_win.x = 0;
        config.info.screen_win.y = 0;
        config.info.screen_win.width = out_w;
        config.info.screen_win.height = out_h;
        // SAFETY: the structure is live and fully initialised for this call.
        if unsafe {
            libc::ioctl(
                disp.as_raw_fd(),
                DISP_LAYER_SET_CONFIG as libc::c_ulong,
                [0usize, &mut config as *mut LayerConfig as usize, 1, 0].as_mut_ptr(),
            )
        } < 0
        {
            eprintln!("slot: hdmi: DISP_LAYER_SET_CONFIG failed");
            return;
        }
        std::thread::sleep(Duration::from_millis(100));

        let mut read_back = framebuffer_layer();
        // SAFETY: DISP_LAYER_GET_CONFIG reads `read_back`'s channel and layer
        // and writes that layer's state through the pointer.
        let got = unsafe {
            libc::ioctl(
                disp.as_raw_fd(),
                DISP_LAYER_GET_CONFIG as libc::c_ulong,
                [0usize, &mut read_back as *mut LayerConfig as usize, 1, 0].as_mut_ptr(),
            )
        } >= 0;
        if !got {
            return;
        }
        applied = read_back.info.fb().size[0].width == fb_w
            && read_back.info.screen_win.width == out_w
            && read_back.info.fb().crop.y == 0;
        if applied {
            break;
        }
    }
    if !applied {
        eprintln!("slot: hdmi: layer geometry {fb_w}x{fb_h} -> {out_w}x{out_h} did not stick");
    }
}

#[cfg(target_os = "linux")]
fn framebuffer_layer() -> LayerConfig {
    LayerConfig {
        channel: FB_LAYER_CHANNEL,
        layer_id: FB_LAYER_ID,
        ..LayerConfig::default()
    }
}

#[cfg(target_os = "linux")]
const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
#[cfg(target_os = "linux")]
const FBIOPUT_VSCREENINFO: libc::c_ulong = 0x4601;
#[cfg(target_os = "linux")]
const DISP_LAYER_SET_CONFIG: usize = 0x47;
#[cfg(target_os = "linux")]
const DISP_LAYER_GET_CONFIG: usize = 0x48;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct FbBitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct FbVarScreeninfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    nonstd: u32,
    activate: u32,
    height: u32,
    width: u32,
    accel_flags: u32,
    pixclock: u32,
    left_margin: u32,
    right_margin: u32,
    upper_margin: u32,
    lower_margin: u32,
    hsync_len: u32,
    vsync_len: u32,
    sync: u32,
    vmode: u32,
    rotate: u32,
    colorspace: u32,
    reserved: [u32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct DispRect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct DispRectSz {
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct DispRect64 {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct DispFbInfo {
    addr: [u64; 3],
    size: [DispRectSz; 3],
    align: [u32; 3],
    format: i32,
    color_space: i32,
    trd_right_addr: [u32; 3],
    pre_multiply: bool,
    crop: DispRect64,
    flags: i32,
    scan: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
union LayerData {
    color: u32,
    fb: DispFbInfo,
}

impl Default for LayerData {
    fn default() -> Self {
        LayerData { color: 0 }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct DispLayerInfo {
    mode: i32,
    zorder: u8,
    alpha_mode: u8,
    alpha_value: u8,
    screen_win: DispRect,
    b_trd_out: bool,
    out_trd_mode: i32,
    data: LayerData,
    id: u32,
}

#[cfg(target_os = "linux")]
impl DispLayerInfo {
    fn fb(&self) -> DispFbInfo {
        // SAFETY: the value came from a DISP_LAYER_GET_CONFIG, whose active
        // union arm is the framebuffer.
        unsafe { self.data.fb }
    }

    fn fb_mut(&mut self) -> &mut DispFbInfo {
        // SAFETY: the value came from a DISP_LAYER_GET_CONFIG, whose active
        // union arm is the framebuffer.
        unsafe { &mut self.data.fb }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct LayerConfig {
    info: DispLayerInfo,
    enable: bool,
    channel: u32,
    layer_id: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_matches_the_cable_or_asks_for_a_switch() {
        assert_eq!(desired_change(Some(true), Some(false)), Some(true));
        assert_eq!(desired_change(Some(false), Some(true)), Some(false));
        assert_eq!(desired_change(Some(true), Some(true)), None);
        assert_eq!(desired_change(Some(false), Some(false)), None);
        assert_eq!(desired_change(None, Some(false)), None);
        assert_eq!(desired_change(Some(true), None), None);
    }

    #[test]
    fn a_cable_change_needs_two_good_readings() {
        assert!(cable_changed(Some(true), Some(false)));
        assert!(cable_changed(Some(false), Some(true)));
        assert!(!cable_changed(Some(true), Some(true)));
        assert!(!cable_changed(None, Some(true)));
        assert!(!cable_changed(Some(true), None));
    }

    #[test]
    fn the_sunxi_status_names_the_active_output() {
        assert_eq!(output_says_hdmi("lcd output\n"), Some(false));
        assert_eq!(output_says_hdmi("hdmi output\n"), Some(true));
        assert_eq!(output_says_hdmi(""), None);
    }

    #[test]
    fn h700_panels_keep_their_physical_size() {
        assert_eq!(panel_size("rgsp"), Some((720, 480)));
        assert_eq!(panel_size("rg28xx"), Some((480, 640)));
        assert_eq!(panel_size("rgcubexx"), Some((720, 720)));
        assert_eq!(panel_size("unknown"), None);
    }

    #[test]
    fn fb_var_screeninfo_and_disp_structs_match_the_kernel_abi() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<FbVarScreeninfo>(), 160);
        assert_eq!(offset_of!(FbVarScreeninfo, activate), 84);
        assert_eq!(size_of::<LayerConfig>(), 184);
        assert_eq!(size_of::<DispLayerInfo>(), 168);
        assert_eq!(size_of::<DispFbInfo>(), 128);
        assert_eq!(size_of::<DispRect64>(), 32);
        assert_eq!(size_of::<DispRect>(), 16);
        assert_eq!(offset_of!(DispLayerInfo, screen_win), 8);
        assert_eq!(offset_of!(DispLayerInfo, out_trd_mode), 28);
        assert_eq!(offset_of!(DispLayerInfo, data), 32);
        assert_eq!(offset_of!(DispLayerInfo, id), 160);
        assert_eq!(offset_of!(LayerConfig, enable), 168);
        assert_eq!(offset_of!(LayerConfig, channel), 172);
        assert_eq!(offset_of!(LayerConfig, layer_id), 176);
        assert_eq!(offset_of!(DispFbInfo, size), 24);
        assert_eq!(offset_of!(DispFbInfo, align), 48);
        assert_eq!(offset_of!(DispFbInfo, crop), 88);
        assert_eq!(offset_of!(DispFbInfo, flags), 120);
        assert_eq!(offset_of!(DispFbInfo, scan), 124);
    }

    #[test]
    fn layer_requests_name_the_framebuffer_layer() {
        #[cfg(target_os = "linux")]
        {
            let layer = framebuffer_layer();
            assert_eq!(layer.channel, 1);
            assert_eq!(layer.layer_id, 0);
        }
    }
}
