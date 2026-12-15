use crate::surface::{OUT_H, OUT_W};

const MIN_W: u32 = 640;
const MIN_H: u32 = 480;

pub fn fills(panel: (u32, u32)) -> bool {
    panel.0 >= MIN_W && panel.1 >= MIN_H
}

pub fn canvas_scale(panel: (u32, u32)) -> u32 {
    let most = (panel.0 / MIN_W).min(panel.1 / MIN_H).max(1);
    (1..=most)
        .rev()
        .find(|k| panel.0.is_multiple_of(*k) && panel.1.is_multiple_of(*k))
        .unwrap_or(1)
}

const TV: ((u32, u32), (u32, u32)) = ((1280, 720), (864, 486));
const LAYOUTS: [((u32, u32), (u32, u32)); 2] = [((1024, 768), (800, 600)), TV];

pub fn panel_pixels(panel: (u32, u32)) -> (u32, u32) {
    let k = canvas_scale(panel);
    (panel.0 / k, panel.1 / k)
}

/// The pixels the compositor draws into. A 720p TV is drawn at 864x486 and
/// stretched to the panel, so its games and screen effects do not cost more
/// than the handheld can draw while keeping up with sound. The canvas keeps
/// the panel's exact 16:9 shape: scaling both axes alike keeps the screen
/// grid and dot effects even across the picture.
pub fn drawing_pixels(panel: (u32, u32)) -> (u32, u32) {
    let pixels = panel_pixels(panel);
    if pixels == TV.0 {
        TV.1
    } else {
        pixels
    }
}

/// Where the 720p TV's 864x486 canvas is shown: at four thirds, with black
/// margins around it. At the integer game sizes three canvas pixels make one
/// game pixel, so this makes each of them four screen pixels. Scaling the
/// canvas to the whole panel would make them 4.44, and patterned screen
/// effects would beat unevenly across the picture.
pub fn tv_rect(panel: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
    (panel == TV.0).then_some((64, 36, 1152, 648))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Canvas {
    pub w: f32,
    pub h: f32,
}

impl Canvas {
    pub const FRAMED: Canvas = Canvas {
        w: OUT_W as f32,
        h: OUT_H as f32,
    };

    pub fn of(panel: (u32, u32)) -> Canvas {
        if !fills(panel) {
            return Canvas::FRAMED;
        }
        let pixels = panel_pixels(panel);
        let (w, h) = LAYOUTS
            .iter()
            .find(|(p, _)| *p == pixels)
            .map_or(pixels, |(_, layout)| *layout);
        Canvas {
            w: w as f32,
            h: h as f32,
        }
    }

    pub fn inset_y(self) -> f32 {
        (self.h - OUT_H as f32) / 2.0
    }

    pub fn centred(self, w: f32) -> f32 {
        (self.w - w) / 2.0
    }

    pub fn window(self, tex_w: f32) -> [f32; 4] {
        if tex_w <= self.w {
            return [0.0, 0.0, 1.0, 1.0];
        }
        [(tex_w - self.w) / 2.0 / tex_w, 0.0, self.w / tex_w, 1.0]
    }

    pub fn cover(self, tex_w: f32) -> [f32; 4] {
        if tex_w >= self.w {
            return self.window(tex_w);
        }
        let shown = tex_w / self.w;
        [0.0, (1.0 - shown) / 2.0, 1.0, shown]
    }
}
