use slot_power::{usb_card, SOUND_CARDS};

pub fn present_usb_card() -> Option<u32> {
    std::fs::read_to_string(SOUND_CARDS)
        .ok()
        .as_deref()
        .and_then(usb_card)
}

const HDMI_DEVICES: [&str; 2] = ["plughw:CARD=ahubhdmi,DEV=0", "hw:CARD=ahubhdmi,DEV=0"];

pub fn devices(usb: Option<u32>, hdmi: bool, fallback: &[&str]) -> Vec<String> {
    if let Some(n) = usb {
        return vec![format!("plughw:{n},0")];
    }
    let mut names: Vec<String> = if hdmi {
        HDMI_DEVICES.iter().map(|d| d.to_string()).collect()
    } else {
        Vec::new()
    };
    names.extend(fallback.iter().map(|d| d.to_string()));
    names
}
