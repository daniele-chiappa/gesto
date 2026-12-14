//! The equipment's meshes, made from the props of a frame: boxes,
//! cylinders, prisms, a sphere and a torus arc, world space, rebuilt every
//! frame (a band stretches, a weight follows the hand).

use gesto_core::equipment::{self, Prop};
use glam::Vec3;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PropVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// rgb (linear) and how much it shines (metal 1, rubber 0).
    pub colour: [f32; 4],
}

/// Colours, linear: away from the effort palettes' hues.
const MAT: [f32; 4] = [0.105, 0.15, 0.20, 0.05];
const PAD: [f32; 4] = [0.045, 0.045, 0.05, 0.15];
const STEEL: [f32; 4] = [0.42, 0.44, 0.47, 1.0];
const CHROME: [f32; 4] = [0.62, 0.64, 0.67, 1.0];
const RUBBER: [f32; 4] = [0.035, 0.035, 0.04, 0.1];
const IRON: [f32; 4] = [0.03, 0.03, 0.033, 0.45];
const STRAP: [f32; 4] = [0.025, 0.025, 0.03, 0.05];
const GRIP: [f32; 4] = [0.07, 0.07, 0.075, 0.1];
const WOOD: [f32; 4] = [0.30, 0.15, 0.06, 0.15];
const STEP: [f32; 4] = [0.11, 0.115, 0.12, 0.1];
/// A band at rest and stretched to three times its length.
const BAND_REST: [f32; 3] = [0.10, 0.17, 0.26];
const BAND_TAUT: [f32; 3] = [0.62, 0.70, 0.80];
const BAND_RADIUS: f32 = 0.009;

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<PropVertex>,
    pub indices: Vec<u32>,
}

/// Two unit vectors at right angles to `a` and to each other.
fn across(a: Vec3) -> (Vec3, Vec3) {
    let a = a.normalize_or(Vec3::Y);
    let h = if a.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = a.cross(h).normalize();
    (u, a.cross(u))
}

impl Mesh {
    fn vertex(&mut self, p: Vec3, n: Vec3, c: [f32; 4]) -> u32 {
        self.vertices.push(PropVertex {
            position: p.to_array(),
            normal: n.normalize_or(Vec3::Y).to_array(),
            colour: c,
        });
        self.vertices.len() as u32 - 1
    }

    /// A flat quad, counter-clockwise seen from `n`.
    fn quad(&mut self, p: [Vec3; 4], n: Vec3, c: [f32; 4]) {
        let i: Vec<u32> = p.iter().map(|p| self.vertex(*p, n, c)).collect();
        self.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }

    /// A box: its centre and half extents along three axes at right angles.
    pub fn cuboid(&mut self, c: Vec3, x: Vec3, y: Vec3, z: Vec3, colour: [f32; 4]) {
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for s in [1.0f32, -1.0] {
                let (n, u, v) = (n * s, u * s, v);
                let f = c + n;
                self.quad([f - u - v, f + u - v, f + u + v, f - u + v], n, colour);
            }
        }
    }

    /// A prism from `a` to `b`, `sides` faces round, `r` to its corners;
    /// smooth when `smooth` (a cylinder), its ends closed.
    pub fn prism(&mut self, a: Vec3, b: Vec3, r: f32, sides: u32, smooth: bool, colour: [f32; 4]) {
        let axis = b - a;
        if axis.length() < 1e-5 {
            return;
        }
        let (u, v) = across(axis);
        let at = |k: u32| {
            let t = k as f32 / sides as f32 * std::f32::consts::TAU;
            u * t.cos() + v * t.sin()
        };
        for k in 0..sides {
            let (d0, d1) = (at(k), at(k + 1));
            if smooth {
                let i0 = self.vertex(a + d0 * r, d0, colour);
                let i1 = self.vertex(a + d1 * r, d1, colour);
                let i2 = self.vertex(b + d1 * r, d1, colour);
                let i3 = self.vertex(b + d0 * r, d0, colour);
                self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
            } else {
                let n = (d0 + d1).normalize();
                self.quad([a + d0 * r, a + d1 * r, b + d1 * r, b + d0 * r], n, colour);
            }
        }
        let n = axis.normalize();
        for (end, n, flip) in [(a, -n, true), (b, n, false)] {
            let centre = self.vertex(end, n, colour);
            for k in 0..sides {
                let p0 = self.vertex(end + at(k) * r, n, colour);
                let p1 = self.vertex(end + at(k + 1) * r, n, colour);
                if flip {
                    self.indices.extend_from_slice(&[centre, p1, p0]);
                } else {
                    self.indices.extend_from_slice(&[centre, p0, p1]);
                }
            }
        }
    }

    /// A sphere, squashed by `flat` along Y below its centre (a
    /// kettlebell's base).
    pub fn sphere(&mut self, c: Vec3, r: f32, up: Vec3, flat: f32, colour: [f32; 4]) {
        let (u, v) = across(up);
        let (rings, segs) = (12u32, 20u32);
        let base = self.vertices.len() as u32;
        for i in 0..=rings {
            let th = i as f32 / rings as f32 * std::f32::consts::PI;
            let (s, y) = (th.sin(), th.cos());
            let squash = if y < 0.0 { 1.0 - flat } else { 1.0 };
            for j in 0..=segs {
                let ph = j as f32 / segs as f32 * std::f32::consts::TAU;
                let d = u * (s * ph.cos()) + v * (s * ph.sin()) + up * y;
                let p = c + (u * (s * ph.cos()) + v * (s * ph.sin())) * r + up * (y * r * squash);
                self.vertex(p, d, colour);
            }
        }
        for i in 0..rings {
            for j in 0..segs {
                let a = base + i * (segs + 1) + j;
                let b = a + segs + 1;
                self.indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }

    /// A tube along an arc of the circle about `c` in the plane of `x`
    /// and `y` (radius `big`), from angle `from` to `to`; `r` thick.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, c: Vec3, x: Vec3, y: Vec3, big: f32, r: f32, from: f32, to: f32, colour: [f32; 4]) {
        let (steps, segs) = (16u32, 12u32);
        let normal = x.cross(y).normalize_or(Vec3::Z);
        let base = self.vertices.len() as u32;
        for i in 0..=steps {
            let t = from + (to - from) * i as f32 / steps as f32;
            let out = x * t.cos() + y * t.sin();
            let centre = c + out * big;
            for j in 0..=segs {
                let a = j as f32 / segs as f32 * std::f32::consts::TAU;
                let d = out * a.cos() + normal * a.sin();
                self.vertex(centre + d * r, d, colour);
            }
        }
        for i in 0..steps {
            for j in 0..segs {
                let a = base + i * (segs + 1) + j;
                let b = a + segs + 1;
                self.indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
}

/// The meshes of a frame's props.
pub fn mesh(props: &[Prop]) -> Mesh {
    let mut m = Mesh::default();
    for p in props {
        match p {
            Prop::Mat {
                top,
                along,
                length,
                width,
                thickness,
            } => {
                let side = Vec3::Y.cross(*along).normalize_or(Vec3::X);
                m.cuboid(
                    *top - Vec3::Y * (thickness * 0.5),
                    *along * (length * 0.5),
                    Vec3::Y * (thickness * 0.5),
                    side * (width * 0.5),
                    MAT,
                );
            }
            Prop::Bench {
                top,
                along,
                length,
                width,
            } => {
                let side = Vec3::Y.cross(*along).normalize_or(Vec3::X);
                let pad = 0.06;
                m.cuboid(
                    *top - Vec3::Y * (pad * 0.5),
                    *along * (length * 0.5),
                    Vec3::Y * (pad * 0.5),
                    side * (width * 0.5),
                    PAD,
                );
                // A rail under the pad, two legs, two feet.
                let under = top.y - pad;
                m.cuboid(
                    Vec3::new(top.x, under - 0.025, top.z),
                    *along * (length * 0.42),
                    Vec3::Y * 0.025,
                    side * 0.04,
                    STEEL,
                );
                for s in [-1.0f32, 1.0] {
                    let at = Vec3::new(top.x, 0.0, top.z) + *along * (s * length * 0.36);
                    m.cuboid(
                        at + Vec3::Y * (under * 0.5),
                        *along * 0.025,
                        Vec3::Y * (under * 0.5),
                        side * 0.025,
                        STEEL,
                    );
                    m.cuboid(
                        at + Vec3::Y * 0.02,
                        *along * 0.03,
                        Vec3::Y * 0.02,
                        side * (width * 0.6),
                        STEEL,
                    );
                }
            }
            Prop::Chair { seat, front } => {
                let f = Vec3::new(front.x, 0.0, front.z).normalize_or(Vec3::Z);
                let side = Vec3::Y.cross(f).normalize_or(Vec3::X);
                let half = equipment::CHAIR_SEAT * 0.5;
                let (slab, leg) = (0.03, 0.02);
                m.cuboid(
                    *seat - Vec3::Y * (slab * 0.5),
                    f * half,
                    Vec3::Y * (slab * 0.5),
                    side * half,
                    WOOD,
                );
                let under = seat.y - slab;
                for (a, b) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let at = Vec3::new(seat.x, 0.0, seat.z) + f * (a * (half - leg)) + side * (b * (half - leg));
                    // The back legs go on up into the backrest.
                    let top = if a < 0.0 { seat.y + equipment::CHAIR_BACK } else { under };
                    m.cuboid(
                        at + Vec3::Y * (top * 0.5),
                        f * leg,
                        Vec3::Y * (top * 0.5),
                        side * leg,
                        WOOD,
                    );
                }
                let back = Vec3::new(seat.x, 0.0, seat.z) - f * (half - leg);
                for (y, h) in [(seat.y + equipment::CHAIR_BACK - 0.05, 0.05), (seat.y + 0.22, 0.03)] {
                    m.cuboid(back + Vec3::Y * y, f * leg, Vec3::Y * h, side * (half - leg), WOOD);
                }
            }
            Prop::Box {
                top,
                along,
                length,
                width,
            } => {
                let side = Vec3::Y.cross(*along).normalize_or(Vec3::X);
                let tread = 0.012;
                m.cuboid(
                    Vec3::new(top.x, (top.y - tread) * 0.5, top.z),
                    *along * (length * 0.5),
                    Vec3::Y * ((top.y - tread) * 0.5),
                    side * (width * 0.5),
                    STEP,
                );
                m.cuboid(
                    *top - Vec3::Y * (tread * 0.5),
                    *along * (length * 0.5),
                    Vec3::Y * (tread * 0.5),
                    side * (width * 0.5),
                    RUBBER,
                );
            }
            Prop::Bar { centre, along, length } => {
                let half = *along * (length * 0.5);
                m.prism(*centre - half, *centre + half, equipment::BAR_RADIUS, 16, true, CHROME);
                for s in [-1.0f32, 1.0] {
                    let top = *centre + half * s + *along * (s * 0.03) + Vec3::Y * 0.03;
                    let foot = Vec3::new(top.x, 0.0, top.z);
                    m.cuboid(
                        (top + foot) * 0.5,
                        *along * 0.03,
                        Vec3::Y * (top.y * 0.5),
                        Vec3::Y.cross(*along).normalize_or(Vec3::Z) * 0.03,
                        STEEL,
                    );
                    m.cuboid(
                        foot + Vec3::Y * 0.01,
                        *along * 0.08,
                        Vec3::Y * 0.01,
                        Vec3::Y.cross(*along).normalize_or(Vec3::Z) * 0.3,
                        STEEL,
                    );
                }
            }
            Prop::Dumbbell { centre, axis, mass } => {
                let (d, w, handle) = equipment::dumbbell_size(*mass);
                let a = axis.normalize_or(Vec3::X);
                m.prism(
                    *centre - a * (handle * 0.5 + 0.01),
                    *centre + a * (handle * 0.5 + 0.01),
                    0.015,
                    12,
                    true,
                    CHROME,
                );
                for s in [-1.0f32, 1.0] {
                    let inner = *centre + a * (s * handle * 0.5);
                    // Across the flats d: to the corners d/√3.
                    m.prism(inner, inner + a * (s * w), d / 3f32.sqrt(), 6, false, RUBBER);
                }
            }
            Prop::Kettlebell { handle, axis, up, mass } => {
                let d = equipment::kettlebell_size(*mass);
                let up = up.normalize_or(Vec3::Y);
                let x = (*axis - up * axis.dot(up)).normalize_or(across(up).0);
                let bell = *handle - up * equipment::kettlebell_drop(*mass);
                m.sphere(bell, d * 0.5, up, 0.18, IRON);
                // The handle: an arc over the bell through the grip, its
                // ends into the bell's top.
                let big = 0.36 * d;
                let r = 0.08 * d;
                let c = *handle - up * big;
                m.arc(c, x, up, big, r, 0.0, std::f32::consts::PI, IRON);
                for s in [-1.0f32, 1.0] {
                    let from = c + x * (s * big);
                    let to = bell + x * (s * big * 0.8) + up * (d * 0.3);
                    m.prism(from, to, r, 12, true, IRON);
                }
            }
            Prop::Band {
                from,
                to,
                handle,
                stretch,
            } => {
                // Rubber thins as it stretches (the same volume) and pales.
                let t = ((stretch - 1.0) / 2.0).clamp(0.0, 1.0);
                let c = [
                    BAND_REST[0] + (BAND_TAUT[0] - BAND_REST[0]) * t,
                    BAND_REST[1] + (BAND_TAUT[1] - BAND_REST[1]) * t,
                    BAND_REST[2] + (BAND_TAUT[2] - BAND_REST[2]) * t,
                    0.2,
                ];
                let r = BAND_RADIUS / stretch.max(1.0).sqrt();
                m.prism(*from, *to, r, 10, true, c);
                if let Some(h) = handle {
                    m.prism(*to - *h * 0.065, *to + *h * 0.065, 0.016, 12, true, GRIP);
                }
            }
            Prop::Strap { from, to, handle } => {
                let along = (*to - *from).normalize_or(Vec3::NEG_Y);
                let flat = handle.map_or_else(
                    || across(along).0,
                    |h| (h - along * h.dot(along)).normalize_or(across(along).0),
                );
                let thin = along.cross(flat).normalize_or(Vec3::Z);
                let end = *to - along * 0.06;
                m.cuboid(
                    (*from + end) * 0.5,
                    flat * 0.019,
                    (end - *from) * 0.5,
                    thin * 0.0015,
                    STRAP,
                );
                match handle {
                    Some(h) => m.prism(*to - *h * 0.07, *to + *h * 0.07, 0.017, 12, true, GRIP),
                    None => m.cuboid(*to, flat * 0.05, along * 0.06, thin * 0.03, STRAP),
                }
            }
            Prop::Anchor { at } => {
                m.cuboid(*at, Vec3::X * 0.04, Vec3::Y * 0.03, Vec3::Z * 0.04, STEEL);
            }
        }
    }
    m
}

/// The box around a frame's props.
pub fn bounds(props: &[Prop]) -> Option<(Vec3, Vec3)> {
    let m = mesh(props);
    let mut it = m.vertices.iter().map(|v| Vec3::from(v.position));
    let first = it.next()?;
    Some(it.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prop_makes_a_closed_lit_mesh() {
        let props = vec![
            Prop::Mat {
                top: Vec3::new(0.0, 0.015, 0.0),
                along: Vec3::Z,
                length: 1.83,
                width: 0.61,
                thickness: 0.015,
            },
            Prop::Bench {
                top: Vec3::new(0.0, 0.45, 0.0),
                along: Vec3::Z,
                length: 1.2,
                width: 0.28,
            },
            Prop::Bar {
                centre: Vec3::new(0.0, 2.2, 0.0),
                along: Vec3::X,
                length: 1.2,
            },
            Prop::Chair {
                seat: Vec3::new(1.0, 0.45, 0.0),
                front: Vec3::Z,
            },
            Prop::Box {
                top: Vec3::new(-1.0, 0.3, 0.0),
                along: Vec3::X,
                length: 0.5,
                width: 0.4,
            },
            Prop::Dumbbell {
                centre: Vec3::new(0.3, 0.8, 0.0),
                axis: Vec3::Z,
                mass: 10.0,
            },
            Prop::Kettlebell {
                handle: Vec3::new(-0.3, 0.8, 0.0),
                axis: Vec3::Z,
                up: Vec3::Y,
                mass: 16.0,
            },
            Prop::Band {
                from: Vec3::new(0.0, 1.0, 1.0),
                to: Vec3::new(0.2, 1.0, 0.2),
                handle: Some(Vec3::Y),
                stretch: 1.5,
            },
            Prop::Strap {
                from: Vec3::new(0.0, 2.4, 1.0),
                to: Vec3::new(0.2, 1.2, 0.3),
                handle: Some(Vec3::X),
            },
            Prop::Anchor {
                at: Vec3::new(0.0, 2.4, 1.0),
            },
        ];
        for p in &props {
            let m = mesh(std::slice::from_ref(p));
            assert!(!m.indices.is_empty() && m.indices.len().is_multiple_of(3), "{p:?}");
            assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()), "{p:?}");
            for v in &m.vertices {
                assert!((Vec3::from(v.normal).length() - 1.0).abs() < 1e-3, "{p:?}");
                assert!(v.position.iter().all(|c| c.is_finite()), "{p:?}");
            }
        }
        let (lo, hi) = bounds(&props).unwrap();
        assert!(lo.y >= -1e-3 && hi.y > 2.2, "{lo} {hi}");
    }
}
