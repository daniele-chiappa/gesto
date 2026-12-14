//! The colours: muscles from rest to full effort, the skin, the backdrop.
//! All linear RGB.

/// Bare skin.
pub const SKIN: [f32; 3] = [0.80, 0.62, 0.52];
/// A muscle at rest in the muscles view: a muted flesh, a step darker than
/// the skin, so the muscles' shapes show and every palette still darkens
/// from it.
pub const MUSCLE_TONE: [f32; 3] = [0.70, 0.50, 0.46];

/// The colours a muscle takes from rest to full effort: light work a clear
/// tint of `light`, full effort `full`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub light: [f32; 3],
    pub full: [f32; 3],
}

impl Palette {
    /// Reds all the way: they stand out on the skin best (the default).
    pub const RED: Palette = Palette {
        light: [0.85, 0.22, 0.12],
        full: [0.55, 0.02, 0.02],
    };
    /// Amber to red. Its light colour is darker than the skin, as every
    /// palette's: the effort reads by lightness too, in any colour vision.
    pub const AMBER: Palette = Palette {
        light: [0.85, 0.35, 0.02],
        full: [0.86, 0.08, 0.05],
    };
    pub const BLUE: Palette = Palette {
        light: [0.10, 0.35, 0.85],
        full: [0.02, 0.05, 0.42],
    };
    pub const PURPLE: Palette = Palette {
        light: [0.55, 0.18, 0.75],
        full: [0.22, 0.02, 0.38],
    };
    pub const GREEN: Palette = Palette {
        light: [0.22, 0.48, 0.08],
        full: [0.01, 0.15, 0.03],
    };
    /// Every palette by name, the default first.
    pub const ALL: [(&'static str, Palette); 5] = [
        ("red", Palette::RED),
        ("amber", Palette::AMBER),
        ("blue", Palette::BLUE),
        ("purple", Palette::PURPLE),
        ("green", Palette::GREEN),
    ];

    pub fn named(name: &str) -> Option<Palette> {
        Palette::ALL.iter().find(|(n, _)| *n == name).map(|(_, p)| *p)
    }

    /// The colour of a muscle at `effort` (0..1) on `rest`, as the shader
    /// paints it (body.wgsl, `effort`): light work stays a tint (a 0.2 on
    /// the whole trunk read as a vest), the light colour by 0.6, the full
    /// one at the top.
    pub fn at(&self, rest: [f32; 3], effort: f32) -> [f32; 3] {
        let low = mix(rest, self.light, smoothstep(0.05, 0.6, effort));
        mix(low, self.full, smoothstep(0.6, 1.0, effort))
    }
}

impl Default for Palette {
    fn default() -> Palette {
        Palette::RED
    }
}

/// What is behind the body: the background and the floor with its grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub background: [f32; 3],
    pub floor: [f32; 3],
    /// The 10 cm grid's lines, and the 50 cm grid's.
    pub minor: [f32; 3],
    pub major: [f32; 3],
}

impl Backdrop {
    /// Near black, the default.
    pub const DARK: Backdrop = Backdrop {
        background: [0.010, 0.012, 0.016],
        floor: [0.032, 0.035, 0.042],
        minor: [0.060, 0.064, 0.074],
        major: [0.100, 0.106, 0.120],
    };
    /// A pale grey, for pages in a light theme: lighter than the skin
    /// around it, darker than white, so the body's outline still shows.
    pub const LIGHT: Backdrop = Backdrop {
        background: [0.70, 0.72, 0.75],
        floor: [0.60, 0.62, 0.65],
        minor: [0.48, 0.50, 0.53],
        major: [0.36, 0.38, 0.41],
    };
}

impl Default for Backdrop {
    fn default() -> Backdrop {
        Backdrop::DARK
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// A linear colour as sRGB `#rrggbb`.
pub fn hex(c: [f32; 3]) -> String {
    let e = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        let s = if x <= 0.003_130_8 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", e(c[0]), e(c[1]), e(c[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Colour vision deficiencies at severity 1, linear RGB: Machado,
    /// Oliveira & Fernandes, "A physiologically-based model for simulation
    /// of color vision deficiency", IEEE TVCG 15 (2009) 1291–1298.
    const VISIONS: [(&str, [[f32; 3]; 3]); 4] = [
        ("normal", [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        (
            "protanopia",
            [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
        ),
        (
            "deuteranopia",
            [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ],
        ),
        (
            "tritanopia",
            [
                [1.255528, -0.076749, -0.178779],
                [-0.078411, 0.930809, 0.147602],
                [0.004733, 0.691367, 0.303900],
            ],
        ),
    ];

    fn seen(m: &[[f32; 3]; 3], c: [f32; 3]) -> [f32; 3] {
        let r = |i: usize| (m[i][0] * c[0] + m[i][1] * c[1] + m[i][2] * c[2]).clamp(0.0, 1.0);
        [r(0), r(1), r(2)]
    }

    /// CIELAB (D65) of a linear sRGB colour.
    fn lab(c: [f32; 3]) -> [f32; 3] {
        let x = 0.4124 * c[0] + 0.3576 * c[1] + 0.1805 * c[2];
        let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let z = 0.0193 * c[0] + 0.1192 * c[1] + 0.9505 * c[2];
        let f = |t: f32| {
            if t > 0.008856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        };
        let (fx, fy, fz) = (f(x / 0.95047), f(y), f(z / 1.08883));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    fn delta_e(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    /// The legend's steps, 0 (rest) to 1, read in every colour vision on
    /// the skin and on the muscles view's tone: each step darker than the
    /// one before, so the scale reads by lightness alone; neighbours apart
    /// by 8 ΔE (CIE76; 2.3 is just noticeable); 20% a visible tint, 40%
    /// plainly a colour.
    #[test]
    fn every_palette_reads_in_every_colour_vision() {
        let levels = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
        for (name, p) in Palette::ALL {
            for (rest_name, rest) in [("skin", SKIN), ("muscle tone", MUSCLE_TONE)] {
                for (vision, m) in &VISIONS {
                    let at: Vec<[f32; 3]> = levels.iter().map(|a| lab(seen(m, p.at(rest, *a)))).collect();
                    let what = format!("{name} on {rest_name}, {vision}");
                    for i in 0..levels.len() - 1 {
                        assert!(
                            at[i + 1][0] < at[i][0] - 0.5,
                            "{what}: L* {} then {}",
                            at[i][0],
                            at[i + 1][0]
                        );
                    }
                    for i in 1..levels.len() - 1 {
                        let d = delta_e(at[i], at[i + 1]);
                        assert!(
                            d >= 8.0,
                            "{what}: {} and {} only {d:.1} apart",
                            levels[i],
                            levels[i + 1]
                        );
                    }
                    assert!(delta_e(at[0], at[1]) >= 3.0, "{what}: 20% {:.1}", delta_e(at[0], at[1]));
                    assert!(
                        delta_e(at[0], at[2]) >= 12.0,
                        "{what}: 40% {:.1}",
                        delta_e(at[0], at[2])
                    );
                }
            }
        }
    }

    /// The muscles view shows the muscles: their tone apart from the skin.
    #[test]
    fn the_muscle_tone_shows_on_the_skin() {
        assert!(delta_e(lab(SKIN), lab(MUSCLE_TONE)) >= 6.0);
    }

    #[test]
    fn hex_is_srgb() {
        assert_eq!(hex([0.0, 1.0, 0.215_861]), "#00ff80");
    }
}
