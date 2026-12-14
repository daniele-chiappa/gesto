//! The equipment: what each piece of a block's `equipment` is, how big it
//! comes out of its parameters, and what a frame shows of it ([`Prop`]).
//! Where a piece stands is set from the first pose ([`crate::motion`]).

use glam::Vec3;

use crate::motion::{Issue, err};
use crate::spec::Equipment;

pub const MAT_THICKNESS: f32 = 0.015;
pub const MAT_LENGTH: f32 = 1.83;
pub const MAT_WIDTH: f32 = 0.61;
pub const BAR_HEIGHT: f32 = 2.2;
pub const BAR_LENGTH: f32 = 1.2;
pub const BAR_RADIUS: f32 = 0.016;
pub const BENCH_HEIGHT: f32 = 0.45;
pub const BENCH_LENGTH: f32 = 1.2;
pub const BENCH_WIDTH: f32 = 0.28;
pub const CHAIR_HEIGHT: f32 = 0.45;
/// A chair's backrest: its top this far above the seat.
pub const CHAIR_BACK: f32 = 0.45;
/// A chair's seat, square.
pub const CHAIR_SEAT: f32 = 0.42;
pub const BOX_HEIGHT: f32 = 0.3;
pub const BOX_LENGTH: f32 = 0.5;
pub const BOX_WIDTH: f32 = 0.4;
/// A band's pull at twice its length, kg.
pub const BAND_FORCE: f32 = 4.0;
/// How far a band's anchor is from the hands, horizontally.
pub const BAND_DISTANCE: f32 = 1.0;
/// A band's anchor above the hands, when it is `above` and no height is given.
pub const BAND_ABOVE: f32 = 2.2;
/// Stretched more than this times its length, a band is near breaking.
pub const BAND_STRETCH_WARN: f32 = 3.0;
pub const STRAP_HEIGHT: f32 = 2.4;
pub const STRAP_LENGTH: f32 = 1.4;
/// Two hands on one weight further apart than this do not hold it.
pub const TWO_HANDS: f32 = 0.3;
/// Cast iron, kg/m³.
const IRON: f32 = 7200.0;

/// Where a band's or the straps' anchor is: from the hands (or the feet,
/// in the cradles) in the first pose, the way the body faces standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Front,
    Behind,
    Left,
    Right,
    Above,
    /// Under the feet (a band stood on).
    Feet,
    /// Between the two hands, no anchor (pull-apart).
    Hands,
}

impl Anchor {
    fn parse(s: &str) -> Option<Anchor> {
        Some(match s {
            "front" => Anchor::Front,
            "behind" => Anchor::Behind,
            "left" => Anchor::Left,
            "right" => Anchor::Right,
            "above" => Anchor::Above,
            "feet" => Anchor::Feet,
            "hands" => Anchor::Hands,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gear {
    Mat {
        thickness: f32,
        length: f32,
    },
    Bar {
        height: f32,
    },
    Bench {
        height: f32,
        length: f32,
    },
    /// The hands rest on the backrest's top, or on the seat with `seat`.
    Chair {
        height: f32,
        hands_on_seat: bool,
    },
    /// A block to step or lean on: a step, a box, a table, a counter.
    Box {
        height: f32,
        length: f32,
        width: f32,
    },
    Dumbbell {
        mass: f32,
    },
    /// `rack`: the bell on the back of the forearm, not hanging.
    Kettlebell {
        mass: f32,
        rack: bool,
    },
    Band {
        anchor: Anchor,
        /// None: the hands' height (above: [`BAND_ABOVE`]).
        height: Option<f32>,
        distance: f32,
        /// kg at twice the length.
        force: f32,
        /// None: as long as in the first pose.
        rest: Option<f32>,
    },
    Suspension {
        anchor: Anchor,
        height: f32,
        length: f32,
    },
}

impl Gear {
    /// A weight held in the hand.
    pub fn mass(&self) -> Option<f32> {
        match self {
            Gear::Dumbbell { mass } | Gear::Kettlebell { mass, .. } => Some(*mass),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: String,
    pub gear: Gear,
}

/// The kinds, what they are and the fields they take, as the catalogue
/// gives them.
pub const KINDS: &[(&str, &str)] = &[
    (
        "mat",
        "exercise mat on the floor, 1.83 × 0.61 m; `thickness` (m, default 0.015), `length` (m). Any site rests on it",
    ),
    (
        "pullup_bar",
        "horizontal bar on two posts; `height` (m, default 2.2). Hands grip it",
    ),
    (
        "bench",
        "flat bench, 0.28 m wide; `height` of its top (m, default 0.45), `length` (m, default 1.2). Back, seat, feet, toes, heels, knees, hands rest on it; it lies along the body when the sites on it are apart, along the trunk under the back, along the thighs under the seat, else across",
    ),
    (
        "chair",
        "chair, seat 0.42 m square; `height` of the seat (m, default 0.45), `hold`: back (the hands on the backrest's top, 0.45 m above the seat, default) or seat (the hands on the seat). Seat, feet, knees sit or rest on the seat; sat on, it faces the way the thighs point; held alone, the backrest is at the hands, the seat beyond them (seat: the seat at the hands, facing the body)",
    ),
    (
        "box",
        "box to step or lean on (a step, a low table, a counter); `height` of its top (m, default 0.3), `length` (m, default 0.5), `width` (m, default 0.4). Any site rests on it; placed like the bench",
    ),
    (
        "dumbbell",
        "dumbbell; `mass` (kg, required). One id is one dumbbell: `hand_r: db_r`; two hands on the same id hold it together (goblet)",
    ),
    (
        "kettlebell",
        "kettlebell; `mass` (kg, required), `hold`: hang (the bell under the hand, default) or rack (on the back of the forearm). Two hands on the same id hold it by the horns",
    ),
    (
        "band",
        "elastic band, one strand from its anchor to each hand or foot (an ankle strap) on it; `anchor`: front, behind, left, right (of the hands in the first pose, as the body faces standing), above, feet (stood on), or hands (one strand between the two hands, no anchor: pull-apart); `height` of the anchor (m; default the hands', above: 2.2), `distance` (m, horizontal, default 1.0), `force` (kg it pulls at twice its length, default 4), `rest` (m, its length unstretched; default as long as in the first pose). It pulls in proportion to the stretch",
    ),
    (
        "suspension",
        "suspension straps (TRX-like) from one anchor: hands in the handles or feet in the cradles; `anchor`: front, behind (the anchor in front of or behind the body) or above; `height` of the anchor (m, default 2.4), `length` from the anchor to the handles (m, default 1.4). The anchor goes where the straps are taut in the first pose; in the others the body leans to keep them taut",
    ),
];

/// Reads and checks a block's equipment: errors for unknown kinds, fields
/// the kind does not take, values out of range.
pub fn compile(list: &[Equipment], issues: &mut Vec<Issue>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (i, e) in list.iter().enumerate() {
        if !seen.insert(e.id.as_str()) {
            err(issues, format!("equipment[{i}].id"), format!("`{}` twice", e.id));
            continue;
        }
        if let Some(g) = read(e, i, issues) {
            out.push(Piece {
                id: e.id.clone(),
                gear: g,
            });
        }
    }
    out
}

fn read(e: &Equipment, i: usize, issues: &mut Vec<Issue>) -> Option<Gear> {
    let Some(takes) = takes(&e.kind) else {
        let kinds: Vec<&str> = KINDS.iter().map(|(k, _)| *k).collect();
        err(
            issues,
            format!("equipment[{i}].kind"),
            format!("`{}`: {}", e.kind, kinds.join(", ")),
        );
        return None;
    };
    let given = [
        ("height", e.height.is_some()),
        ("thickness", e.thickness.is_some()),
        ("length", e.length.is_some()),
        ("width", e.width.is_some()),
        ("mass", e.mass.is_some()),
        ("hold", e.hold.is_some()),
        ("anchor", e.anchor.is_some()),
        ("distance", e.distance.is_some()),
        ("force", e.force.is_some()),
        ("rest", e.rest.is_some()),
    ];
    let before = issues.len();
    for (field, is) in given {
        if is && !takes.contains(&field) {
            err(
                issues,
                format!("equipment[{i}].{field}"),
                format!("a {} takes {}", e.kind, takes.join(", ")),
            );
        }
    }
    let num = |issues: &mut Vec<Issue>, field: &str, v: Option<f32>, lo: f32, hi: f32| -> Option<f32> {
        let v = v?;
        if !(lo..=hi).contains(&v) {
            err(
                issues,
                format!("equipment[{i}].{field}"),
                format!("{v}: from {lo} to {hi}"),
            );
        }
        Some(v.clamp(lo, hi))
    };
    let gear = match e.kind.as_str() {
        "mat" => Gear::Mat {
            thickness: num(issues, "thickness", e.thickness, 0.003, 0.1).unwrap_or(MAT_THICKNESS),
            length: num(issues, "length", e.length, 0.5, 3.0).unwrap_or(MAT_LENGTH),
        },
        "pullup_bar" => Gear::Bar {
            height: num(issues, "height", e.height, 1.0, 3.0).unwrap_or(BAR_HEIGHT),
        },
        "bench" => Gear::Bench {
            height: num(issues, "height", e.height, 0.2, 1.0).unwrap_or(BENCH_HEIGHT),
            length: num(issues, "length", e.length, 0.5, 2.0).unwrap_or(BENCH_LENGTH),
        },
        "chair" => Gear::Chair {
            height: num(issues, "height", e.height, 0.3, 0.7).unwrap_or(CHAIR_HEIGHT),
            hands_on_seat: match e.hold.as_deref() {
                None | Some("back") => false,
                Some("seat") => true,
                Some(h) => {
                    err(issues, format!("equipment[{i}].hold"), format!("`{h}`: back, seat"));
                    false
                }
            },
        },
        "box" => Gear::Box {
            height: num(issues, "height", e.height, 0.05, 1.2).unwrap_or(BOX_HEIGHT),
            length: num(issues, "length", e.length, 0.2, 3.0).unwrap_or(BOX_LENGTH),
            width: num(issues, "width", e.width, 0.2, 1.5).unwrap_or(BOX_WIDTH),
        },
        "dumbbell" | "kettlebell" => {
            let (lo, hi) = if e.kind == "dumbbell" { (0.5, 80.0) } else { (2.0, 60.0) };
            let Some(mass) = num(issues, "mass", e.mass, lo, hi) else {
                err(issues, format!("equipment[{i}].mass"), "the weight in kg");
                return None;
            };
            if e.kind == "dumbbell" {
                Gear::Dumbbell { mass }
            } else {
                let rack = match e.hold.as_deref() {
                    None | Some("hang") => false,
                    Some("rack") => true,
                    Some(h) => {
                        err(issues, format!("equipment[{i}].hold"), format!("`{h}`: hang, rack"));
                        false
                    }
                };
                Gear::Kettlebell { mass, rack }
            }
        }
        "band" | "suspension" => {
            let anchor = match e.anchor.as_deref().map(|a| (a, Anchor::parse(a))) {
                None => Anchor::Front,
                Some((_, Some(a)))
                    if e.kind == "band" || matches!(a, Anchor::Front | Anchor::Behind | Anchor::Above) =>
                {
                    a
                }
                Some((a, _)) => {
                    let allowed = if e.kind == "band" {
                        "front, behind, left, right, above, feet, hands"
                    } else {
                        "front, behind, above"
                    };
                    err(issues, format!("equipment[{i}].anchor"), format!("`{a}`: {allowed}"));
                    Anchor::Front
                }
            };
            if e.kind == "band" {
                if matches!(anchor, Anchor::Feet | Anchor::Hands) && (e.height.is_some() || e.distance.is_some()) {
                    err(
                        issues,
                        format!("equipment[{i}].anchor"),
                        "a band under the feet or between the hands takes no height or distance",
                    );
                }
                Gear::Band {
                    anchor,
                    height: num(issues, "height", e.height, 0.0, 3.0),
                    distance: num(issues, "distance", e.distance, 0.0, 5.0).unwrap_or(BAND_DISTANCE),
                    force: num(issues, "force", e.force, 0.2, 100.0).unwrap_or(BAND_FORCE),
                    rest: num(issues, "rest", e.rest, 0.1, 5.0),
                }
            } else {
                Gear::Suspension {
                    anchor,
                    height: num(issues, "height", e.height, 1.2, 4.0).unwrap_or(STRAP_HEIGHT),
                    length: num(issues, "length", e.length, 0.3, 3.5).unwrap_or(STRAP_LENGTH),
                }
            }
        }
        _ => unreachable!(),
    };
    (issues.len() == before).then_some(gear)
}

fn takes(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "mat" => &["thickness", "length"],
        "pullup_bar" => &["height"],
        "bench" => &["height", "length"],
        "chair" => &["height", "hold"],
        "box" => &["height", "length", "width"],
        "dumbbell" => &["mass"],
        "kettlebell" => &["mass", "hold"],
        "band" => &["anchor", "height", "distance", "force", "rest"],
        "suspension" => &["anchor", "height", "length"],
        _ => return None,
    })
}

/// What a frame shows of a piece, world space (metres, Y up).
#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    /// A mat: its top's centre, its long axis (horizontal).
    Mat {
        top: Vec3,
        along: Vec3,
        length: f32,
        width: f32,
        thickness: f32,
    },
    /// A bench on the floor: its top's centre, its long axis.
    Bench {
        top: Vec3,
        along: Vec3,
        length: f32,
        width: f32,
    },
    /// A chair: its seat's centre (top), the way it faces (from the
    /// backrest to the seat's front).
    Chair { seat: Vec3, front: Vec3 },
    /// A block on the floor: its top's centre and long axis.
    Box {
        top: Vec3,
        along: Vec3,
        length: f32,
        width: f32,
    },
    /// A bar on two posts down to the floor (y = 0).
    Bar { centre: Vec3, along: Vec3, length: f32 },
    /// A dumbbell: the middle of its handle and the handle's axis.
    Dumbbell { centre: Vec3, axis: Vec3, mass: f32 },
    /// A kettlebell: the middle of its handle, the handle's axis and the
    /// way from the bell to the handle.
    Kettlebell {
        handle: Vec3,
        axis: Vec3,
        up: Vec3,
        mass: f32,
    },
    /// A strand of band from its anchor to a hand (with a handle along
    /// `handle`) or an ankle; `stretch`: its length over its rest length.
    Band {
        from: Vec3,
        to: Vec3,
        handle: Option<Vec3>,
        stretch: f32,
    },
    /// A strap from its anchor to a handle (along `handle`) or a cradle.
    Strap { from: Vec3, to: Vec3, handle: Option<Vec3> },
    /// A fixed point a band or the straps hang from.
    Anchor { at: Vec3 },
}

/// A dumbbell's sizes from its mass: the heads' width across their flats
/// and their thickness, and the handle's length between them (hexagonal
/// cast iron heads, 0.6 times as thick as wide, the handle 0.4 kg).
pub fn dumbbell_size(mass: f32) -> (f32, f32, f32) {
    let head = ((mass - 0.4).max(0.2) * 0.5) / IRON;
    // A hexagon d across the flats has (√3/2)·d² of area.
    let d = (head / (0.866 * 0.6)).cbrt();
    (d, 0.6 * d, 0.13)
}

/// A kettlebell's bell diameter from its mass (cast iron, 16 kg about
/// 21 cm).
pub fn kettlebell_size(mass: f32) -> f32 {
    0.085 * mass.cbrt()
}

/// From the middle of a kettlebell's handle down to the bell's centre.
pub fn kettlebell_drop(mass: f32) -> f32 {
    0.9 * kettlebell_size(mass)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec;

    fn issues_of(yaml: &str) -> (Vec<Piece>, Vec<Issue>) {
        let ex = spec::parse(yaml).unwrap();
        let mut issues = Vec::new();
        (compile(&ex.equipment, &mut issues), issues)
    }

    #[test]
    fn every_kind_reads_with_its_fields_and_refuses_others() {
        let (p, i) = issues_of(
            "equipment:\n- {id: m, kind: mat}\n- {id: b, kind: bench, height: 0.4}\n- {id: d, kind: dumbbell, mass: 10}\n- {id: k, kind: kettlebell, mass: 16, hold: rack}\n- {id: e, kind: band, anchor: feet, force: 6}\n- {id: t, kind: suspension, anchor: behind}\nposes: {a: {}}\nphases: [{hold: a}]\n",
        );
        assert!(i.is_empty(), "{i:?}");
        assert_eq!(p.len(), 6);
        assert_eq!(p[2].gear, Gear::Dumbbell { mass: 10.0 });
        assert_eq!(p[3].gear, Gear::Kettlebell { mass: 16.0, rack: true });
        let (_, i) = issues_of(
            "equipment:\n- {id: m, kind: mat, mass: 3}\n- {id: d, kind: dumbbell}\n- {id: t, kind: suspension, anchor: left}\n- {id: e, kind: band, rest: 9}\n- {id: e, kind: mat}\n- {id: x, kind: rope}\nposes: {a: {}}\nphases: [{hold: a}]\n",
        );
        let at: Vec<&str> = i.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(
            at,
            [
                "equipment[0].mass",
                "equipment[1].mass",
                "equipment[2].anchor",
                "equipment[3].rest",
                "equipment[4].id",
                "equipment[5].kind"
            ],
            "{i:?}"
        );
    }

    #[test]
    fn weights_grow_with_their_mass() {
        let (d5, _, _) = dumbbell_size(5.0);
        let (d20, w20, _) = dumbbell_size(20.0);
        assert!(d5 > 0.06 && d5 < 0.11, "{d5}");
        assert!(d20 > 0.12 && d20 < 0.17 && w20 < d20, "{d20}");
        let k16 = kettlebell_size(16.0);
        assert!((k16 - 0.214).abs() < 0.01, "{k16}");
    }
}
