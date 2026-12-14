//! What an exercise can name: muscles (from the generated catalogue), their
//! groups, contact sites and surfaces.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Muscle {
    pub id: u8,
    pub key: String,
    /// "R" or "L".
    pub side: String,
    pub en: String,
    pub it: String,
    #[serde(default)]
    pub wger: Vec<u32>,
    #[serde(default)]
    pub source: String,
}

#[derive(Deserialize)]
struct CatalogueFile {
    attribution: String,
    muscles: Vec<Muscle>,
}

const MUSCLES_JSON: &str = include_str!("../../../assets/muscles/muscles.json");

fn file() -> &'static CatalogueFile {
    static F: OnceLock<CatalogueFile> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str(MUSCLES_JSON).expect("assets/muscles/muscles.json"))
}

pub fn muscles() -> &'static [Muscle] {
    &file().muscles
}

pub fn muscle_attribution() -> &'static str {
    &file().attribution
}

/// Groups an exercise may name instead of single muscles.
pub const GROUPS: &[(&str, &[&str])] = &[
    (
        "quadriceps_femoris",
        &["rectus_femoris", "vastus_lateralis", "vastus_medialis"],
    ),
    ("hamstrings", &["biceps_femoris", "medial_hamstrings"]),
    (
        "pectoralis_major",
        &["pectoralis_major_clavicular", "pectoralis_major_sternal"],
    ),
    ("deltoid", &["deltoid_anterior", "deltoid_lateral", "deltoid_posterior"]),
    ("trapezius", &["trapezius_upper", "trapezius_middle", "trapezius_lower"]),
    ("triceps_surae", &["gastrocnemius", "soleus"]),
    ("glutes", &["gluteus_maximus", "gluteus_medius"]),
    ("abdominals", &["rectus_abdominis", "external_oblique"]),
    ("forearm", &["forearm_flexors", "forearm_extensors"]),
    ("rotator_cuff", &["infraspinatus"]),
    ("elbow_flexors", &["biceps_brachii", "brachialis", "brachioradialis"]),
];

/// The muscle ids a key names: a muscle or a group, both sides, or one side
/// with `_l` / `_r`. None when unknown.
pub fn resolve_muscle(key: &str) -> Option<Vec<u8>> {
    let (base, side) = match key.rsplit_once('_') {
        Some((b, "l")) => (b, Some("L")),
        Some((b, "r")) => (b, Some("R")),
        _ => (key, None),
    };
    let keys: Vec<&str> = match GROUPS.iter().find(|(g, _)| *g == base) {
        Some((_, members)) => members.to_vec(),
        None => vec![base],
    };
    let ids: Vec<u8> = muscles()
        .iter()
        .filter(|m| keys.contains(&m.key.as_str()) && side.is_none_or(|s| m.side == s))
        .map(|m| m.id)
        .collect();
    (!ids.is_empty()).then_some(ids)
}

/// Body parts that can rest on a surface or hold equipment.
pub const SITES: &[(&str, &str)] = &[
    ("foot_l", "left foot (sole)"),
    ("foot_r", "right foot (sole)"),
    ("toes_l", "left toes and ball of the foot (push-up, plank)"),
    ("toes_r", "right toes and ball of the foot (push-up, plank)"),
    (
        "heel_l",
        "left heel: the foot rolls on it (leaning back on suspension straps)",
    ),
    ("heel_r", "right heel"),
    ("hand_l", "left hand (palm; grips a bar)"),
    ("hand_r", "right hand (palm; grips a bar)"),
    ("knee_l", "left knee"),
    ("knee_r", "right knee"),
    (
        "forearm_l",
        "left forearm, elbow to wrist (forearm plank, side plank on the elbow)",
    ),
    ("forearm_r", "right forearm"),
    ("seat", "buttocks"),
    ("back", "back, between pelvis and shoulder blades"),
    ("head", "head"),
];

/// Places on the body a hand can rest on (`contacts: {hand_l: hip_l}`).
pub const BODY_SURFACES: &[(&str, &str)] = &[
    (
        "hip_l",
        "left hip, on the iliac crest: hands on the hips, fingers forward and thumb behind",
    ),
    ("hip_r", "right hip, on the iliac crest"),
    ("thigh_l", "front of the left thigh, half way down"),
    ("thigh_r", "front of the right thigh, half way down"),
    ("knee_l", "front of the left knee: hands on the knees"),
    ("knee_r", "front of the right knee"),
    ("chest", "front of the chest, on the sternum: hands on the chest"),
    (
        "head",
        "back of the head: hands behind the head, fingers toward each other",
    ),
    (
        "shoulder_l",
        "front of the left shoulder: with the arms crossed, the right hand rests here",
    ),
    ("shoulder_r", "front of the right shoulder"),
];

/// How a hand can be held (`hand: grip` in a pose); the names of
/// [`crate::joints::HandShape`].
pub const HAND_SHAPES: &[(&str, &str)] = &[
    ("open", "fingers straight and a little apart, the thumb out"),
    (
        "relaxed",
        "fingers a little bent, as a hand hangs: the default of a free hand",
    ),
    ("fist", "a closed fist, the thumb over the fingers"),
    (
        "grip",
        "round a bar or a handle: the default on a bar, a weight, a band or the straps",
    ),
    (
        "hip",
        "fingers together and forward, the thumb behind: the default on a hip",
    ),
    (
        "flat",
        "the palm flat: the default on the floor, a mat, the chest, a shoulder or a thigh",
    ),
];

/// Equipment kinds, with what they are and the fields they take.
pub use crate::equipment::KINDS as EQUIPMENT;

pub const PHASE_KINDS: &[&str] = &["concentric", "eccentric", "isometric"];

/// How to write an exercise, in short: what `gesto catalog` and the MCP
/// `catalog` tool hand to an author before the lists.
pub const GUIDE: &[&str] = &[
    "An exercise is YAML in a ```gesto block of a note with `type: gesto`; the title and the description go in the note's frontmatter and text, not in the block. `example` below is a whole exercise.",
    "Keys of the block: model (`anny`, the only one and the default), preset (`male` or `female`, the body shown by default), build, equipment, poses, phases, tempo, reps, contacts, muscles. Nothing else.",
    "`build: {height: 1.80, weight: 82, muscle: 0.6}` reshapes the preset into one person's body: height in metres, weight in kilograms, muscle 0..1 (0.5 average); any of them, the rest the preset's (see `presets`). Only in a note of one person's own: a library or shared exercise keeps the preset, and each viewer (or the tools' `build`) shows it on their own body. A weight out of reach at that muscle takes the nearest muscle that reaches it, with a warning at build.muscle. `shape: {waist: 0.3, …}` adds a person's proportions, each -1..1 (0 the build's own): neck, neck_length, shoulders, bust, underbust, waist, hips, belly, buttocks, torso_length, waist_to_hip, upperarm, upperarm_length, forearm_length, thigh, thigh_length, calf, shin_length; the viewer's photo wizard writes them, a person rarely does.",
    "Angles are degrees from the rest position: standing, arms along the body with the palms facing the thighs (thumbs forward), knees and elbows straight. What a positive angle does is in `joints[].dofs[].positive`; the range is min..max.",
    "A joint without side (hip, knee, shoulder…) sets both sides; hip_l / hip_r set one. A plain number sets the joint's first degree of freedom (flexion); a map sets several: {flexion: 90, abduction: 20}.",
    "A joint's angles compose in order: flexion first, then abduction of the flexed limb, then rotation about the limb's own long axis. So with the hip flexed (a squat), abduction opens the knees sideways and rotation turns the shin about the thigh: internal rotation (positive) swings the foot outward and external (negative) swings it inward; on the shoulder with the arm raised forward, rotation turns the forearm about the upper arm.",
    "Joints not written stay at 0. The body's pitch comes from the contacts (feet flat on the floor, a hanging body plumb under the bar): write the joint angles, not the body's orientation; `body: {pitch: …}` is only a starting guess.",
    "Phases run in order and loop for each rep: {from: a, to: b, kind: eccentric} moves, {hold: a} holds; each phase starts where the previous one ends. Between two poses each angle moves on a smooth S curve (smoothstep), every degree of freedom on its own.",
    "tempo gives one number of seconds a phase, in order (3-1-1-0); X is explosive (0.6 s). A phase's `seconds` beats the tempo. A hold of 0 s is allowed: it keeps a four-number tempo aligned with four phases and changes nothing.",
    "contacts is a map `site: surface`, e.g. {foot_l: floor, foot_r: floor}; it pins those sites for the whole exercise. Surfaces: floor, mat (equipment of kind mat, or `mat` for a standard one), a bench's id, a pullup_bar's id for the hands, a suspension's id for hands (handles) and feet (cradles). Pinned sites stay where they are in the first pose; IK bends legs and arms to keep them there, so the body moves around them: in a push-up the hands stay where the top pose put them and the body pivots on the toes, the shoulders moving forward over the hands on the way down.",
    "Equipment: `equipment` lists the pieces, each with an `id` and a `kind` (`equipment` below: the kinds and their fields), and `contacts` puts sites on them by id. A hand on a dumbbell or a kettlebell holds it (`hand_r: db_r`, its own id for each weight; two hands on one id hold it together); a hand or a foot on a band holds one strand of it, which pulls toward the anchor in proportion to how far it is stretched. Held weights and bands add their pull to the joints' loads; the hand closes round the handle.",
    "Suspension straps hold the hands or the feet at their length from the anchor: the anchor stands where they are taut in the first pose, and in the other poses the body tilts on its floor contacts to keep them taut. Leaning back on the straps (a row) the feet roll on the heels: `heel_l: floor, heel_r: floor` instead of the soles, and the first pose's `body: {pitch: …}` (negative leans back) sets the lean the anchor is found from.",
    "A pose may let contacts go: `lift: [hand_r, knee_l]` takes those sites off their surfaces in that pose (a bird-dog reaching out, a step-up's back foot, standing up off a chair), and they ease off and back along the phases. Each contact takes its place in the first pose, in the phases' order, that holds it: a squat to a chair may start standing with `lift: [seat]` and sit down in the next pose, which sets where the chair is. Every contact holds in one pose at least. Weights and bands held stay held. A lifted site is not in the support.",
    "Lying, sitting or kneeling (the back, the seat, the knees, the forearms or the head on a surface), those sites set the body's height and the IK takes the hands and feet to theirs, the soles flat: write the legs' angles near what the IK reports. Standing on the soles, they set the height and a hand on a surface (a chair's backrest, a box) follows by the IK. A part lying on the floor bears its weight only as a contact: the heels of legs stretched out, the hands of arms beside the body; else the muscles hold it up.",
    "A hand on the floor bears on its palm: the IK lays the palm flat, keeping the way the fingers point from the written angles. Fingers forward with the arm about vertical: forearm about 85 (palm down), wrist about -90; without the forearm's turn the fingers point sideways.",
    "A hand can rest on the body: `contacts: {hand_l: hip_l, hand_r: hip_r}` puts each palm on its hip, facing the skin, the fingers forward and down, the elbow out to the side. `body_surfaces` lists the places (hips, thighs, knees, chest, back of the head, shoulders). The IK finds the arm's angles for the whole movement, so write none for that arm; these contacts do not move the body.",
    "Shoulders and wrists have ranges that depend on the other angles, as real joints do: the shoulder turns less as the arm rises (external rotation 70° with the arm down, 90° level, 70° overhead; internal 90°, 70°, 50°), and the wrist bends less while it also deviates. validate gives an error past them and a warning in their last tenth, where the pose looks forced; the IK never goes past them.",
    "Hands and forearms do not go into the trunk, the thighs or the head: the IK takes them out to the skin, turning the arm about the shoulder–wrist line when the forearm is in, and validate says how deep the written angles put them, with the angles the IK found. To rest a hand on the body, write a contact for it instead.",
    "Muscles light up by themselves: at every moment the joints' loads (the segments' weight, from de Leva's tables, against the pushes of the contacts that bear the body) over the largest moment each action makes (`strength`) give the demand of each action, and each muscle the demands of the actions it takes part in. validate shows them as `load` in each pose and `muscles` in each phase. Eccentric phases take 0.75 of it. It is a slow, static estimate: it leaves out speed, muscles that only steady a joint, and the strength's change with the angle.",
    "Write `muscles:` only to correct the estimate: a muscle written takes its value instead, 0..1 by muscle or group key, either one number or a map {concentric, eccentric, isometric, all, steady}; `all` is the value of the kinds not given (else their mean); 0 switches a muscle off. A side: suffix _l or _r. Specific beats general (group < muscle < side).",
    "A pose may carry `effort: 0..1` (default 1), which scales the written muscles there and blends along the phases; a muscle with `steady: true` is not scaled. The estimated ones need no effort: a pose that loads less shows less.",
    "A pose may set how the hands are held: `hand: fist` (both), `hand_l:`, `hand_r:`; `hand_shapes` lists the shapes. Without it each hand takes what its contact wants: flat on the floor, the mat, the chest, a shoulder or a thigh, grip on a bar, hip on a hip, relaxed when free. Shapes blend along the phases like the angles.",
    "`exercises` lists the library: whole exercises, each a note with its block, that validate cleanly; the command `gesto exercises <name>` (the plugin's `gesto_exercise`) gives one. Start from the nearest one when it fits, and change it.",
    "`poses` lists ready poses (standing, squat and lunge at the bottom, hip hinge, plank, push-up, hands on the hips…) with the contacts each is made for: copy one into `poses` as a start, then adjust its angles.",
    "Run validate after writing: it lists errors with their place (poses.bottom.hip_l.flexion) and warnings for every pose and the middle of every movement: contacts the angles miss, IK corrections over 10° (with the angles the IK found, to write instead), a centre of mass outside the support, body parts under the floor. `report` below says what its numbers mean. render draws views (front, threequarter, side, back, top straight down, high, below from under the floor) at moments you choose.",
];

/// What the numbers of validate's report mean.
pub const REPORT: &[(&str, &str)] = &[
    (
        "rep_seconds, reps",
        "one repetition's length from the phases and tempo, and how many",
    ),
    ("phases", "each phase with its kind, start and length in seconds"),
    (
        "poses.<name>.body_pitch",
        "the body's pitch the contacts gave, in degrees: 0 upright, 90 face down; a few degrees with all angles at 0 come from soles the hip's abduction or rotation tilts",
    ),
    (
        "poses.<name>.contacts_cm",
        "how far each contact was from its place before the IK",
    ),
    (
        "poses.<name>.unresolved_cm",
        "contacts still off after the IK: the angles cannot reach them (a hand on the body as `hand_l on hip_l`)",
    ),
    (
        "poses.<name>.ik_degrees",
        "how much the IK turned each joint to close the contacts",
    ),
    (
        "poses.<name>.suggest",
        "the angles the IK found, by joint and degree of freedom: write them in the pose to need no correction",
    ),
    (
        "poses.<name>.inside_cm",
        "how deep the written angles put a hand or a forearm into the trunk, a thigh or the head (`hand_l in trunk`): the IK takes it out to the skin",
    ),
    (
        "poses.<name>.still_inside_cm",
        "what the IK could not take out: change the angles",
    ),
    (
        "poses.<name>.balance_cm",
        "how far the centre of mass falls inside the support (the hull of the contacts on the floor): positive inside, negative outside; 3 cm or more is steady, under -2 is a warning",
    ),
    (
        "poses.<name>.lowest",
        "the lowest body part that is not a contact and its height in cm: shows what else nears the floor; standing it is just the shins",
    ),
    (
        "poses.<name>.clearance_cm",
        "how high the trunk (chest or back), the pelvis and the head are off the floor, cm: the chest's height at the bottom of a push-up",
    ),
    (
        "poses.<name>.arm_trunk_deg",
        "the angle of each upper arm from the trunk in the body's frontal plane (seen from above in a push-up: 45 is elbows at 45°)",
    ),
    (
        "poses.<name>.not_touching",
        "floor contacts that do not touch the floor, so they are left out of the support and the balance",
    ),
    (
        "poses.<name>.load",
        "the joints' loads: each action's moment over the largest it makes (`knee_l extension: 0.42` is 42%), the strongest first, those over 5%; over 1 the pose asks more than the body has",
    ),
    (
        "poses.<name>.equipment",
        "what each band and the straps do there: `kg`, the pull they make (all strands together), and for a band `stretch_pct`, how much longer than at rest its longest strand is (100 is twice as long)",
    ),
    (
        "body_kg",
        "the body's mass (its volume at 1.01 kg/L): a weight of 10 kg is 10/body_kg of it",
    ),
    (
        "phases[].muscles",
        "the muscles working hardest in each phase, with their peak (eight at most, those over 5%)",
    ),
    (
        "muscles",
        "each muscle's peak activation over the repetition: the estimate from the loads, scaled by the phase's kind, or the written value times the poses' effort",
    ),
    (
        "targets",
        "the exercise's primary muscles (a peak of 0.4 or more, or three quarters of the strongest) and secondary ones (0.2 or more), also as wger's muscle ids and free-exercise-db's names",
    ),
];

/// free-exercise-db's muscle names (github.com/yuhonas/free-exercise-db,
/// Unlicense) for ours; a muscle it has no name for is left out.
pub const FREE_EXERCISE_DB: &[(&str, &str)] = &[
    ("pectoralis_major_clavicular", "chest"),
    ("pectoralis_major_sternal", "chest"),
    ("deltoid_anterior", "shoulders"),
    ("deltoid_lateral", "shoulders"),
    ("deltoid_posterior", "shoulders"),
    ("infraspinatus", "shoulders"),
    ("biceps_brachii", "biceps"),
    ("brachialis", "biceps"),
    ("brachioradialis", "forearms"),
    ("forearm_flexors", "forearms"),
    ("forearm_extensors", "forearms"),
    ("triceps_brachii", "triceps"),
    ("trapezius_upper", "traps"),
    ("trapezius_middle", "middle back"),
    ("trapezius_lower", "middle back"),
    ("rhomboids", "middle back"),
    ("latissimus_dorsi", "lats"),
    ("teres_major", "lats"),
    ("rectus_abdominis", "abdominals"),
    ("external_oblique", "abdominals"),
    ("erector_spinae", "lower back"),
    ("gluteus_maximus", "glutes"),
    ("gluteus_medius", "abductors"),
    ("tensor_fasciae_latae", "abductors"),
    ("rectus_femoris", "quadriceps"),
    ("vastus_lateralis", "quadriceps"),
    ("vastus_medialis", "quadriceps"),
    ("adductors", "adductors"),
    ("biceps_femoris", "hamstrings"),
    ("medial_hamstrings", "hamstrings"),
    ("gastrocnemius", "calves"),
    ("soleus", "calves"),
    ("fibularis", "calves"),
    ("sternocleidomastoid", "neck"),
];

/// A peak this high makes a muscle primary, or this share of the strongest.
const PRIMARY: (f32, f32) = (0.4, 0.75);
/// A peak this high makes it secondary.
const SECONDARY: f32 = 0.2;

/// An exercise's primary and secondary muscles, in our keys and in the
/// vocabularies of wger (muscle ids) and free-exercise-db (names).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Targets {
    pub primary: Vec<String>,
    pub secondary: Vec<String>,
    pub wger: TargetSet<u32>,
    pub free_exercise_db: TargetSet<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TargetSet<T> {
    pub primary: Vec<T>,
    pub secondary: Vec<T>,
}

/// The targets of muscle peaks (keys, strongest first).
pub fn targets(peaks: &[(String, f32)]) -> Targets {
    let top = peaks.iter().map(|p| p.1).fold(0.0, f32::max);
    let mut t = Targets::default();
    for (key, v) in peaks {
        if *v >= PRIMARY.0 || (*v >= PRIMARY.1 * top && *v >= SECONDARY) {
            t.primary.push(key.clone());
        } else if *v >= SECONDARY {
            t.secondary.push(key.clone());
        }
    }
    fn add<T: PartialEq + Clone>(set: &mut TargetSet<T>, primary: bool, v: T) {
        if primary {
            set.secondary.retain(|x| *x != v);
            if !set.primary.contains(&v) {
                set.primary.push(v);
            }
        } else if !set.primary.contains(&v) && !set.secondary.contains(&v) {
            set.secondary.push(v);
        }
    }
    for (keys, primary) in [(&t.primary.clone(), true), (&t.secondary.clone(), false)] {
        for key in keys {
            if let Some(m) = muscles().iter().find(|m| &m.key == key) {
                for id in &m.wger {
                    add(&mut t.wger, primary, *id);
                }
            }
            if let Some((_, name)) = FREE_EXERCISE_DB.iter().find(|(k, _)| k == key) {
                add(&mut t.free_exercise_db, primary, name.to_string());
            }
        }
    }
    t
}

/// Everything an author can name, as JSON.
pub fn describe(rig: &crate::joints::Rig) -> serde_json::Value {
    use serde_json::json;
    let joints: Vec<_> = rig
        .joints
        .iter()
        .map(|j| {
            json!({
                "name": j.name,
                "dofs": j.dofs.iter().map(|d| json!({
                    "name": d.dof.name(),
                    "min": d.min,
                    "max": d.max,
                    "positive": positive(j.name, d.dof.name()),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    let muscles: Vec<_> = muscles()
        .iter()
        .filter(|m| seen.insert(m.key.clone()))
        .map(|m| {
            let fedb = FREE_EXERCISE_DB.iter().find(|(k, _)| *k == m.key).map(|(_, n)| *n);
            json!({"key": m.key, "en": m.en, "it": m.it, "wger": m.wger, "free_exercise_db": fedb})
        })
        .collect();
    let example = crate::spec::block_of_note(EXAMPLE).unwrap_or_default();
    json!({
        "guide": GUIDE,
        "example": example,
        "report": REPORT.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "joints": joints,
        "muscles": muscles,
        "groups": GROUPS.iter().map(|(g, m)| (g.to_string(), json!(m))).collect::<serde_json::Map<_, _>>(),
        "sites": SITES.iter().map(|(s, d)| json!({"name": s, "what": d})).collect::<Vec<_>>(),
        "body_surfaces": BODY_SURFACES.iter().map(|(s, d)| json!({"name": s, "what": d})).collect::<Vec<_>>(),
        "hand_shapes": HAND_SHAPES.iter().map(|(s, d)| json!({"name": s, "what": d})).collect::<Vec<_>>(),
        "poses": crate::library::poses()
            .iter()
            .map(|p| json!({"id": p.id, "name": p.en, "what": p.about, "contacts": p.contacts, "pose": p.pose}))
            .collect::<Vec<_>>(),
        "equipment": EQUIPMENT.iter().map(|(k, d)| json!({"kind": k, "what": d})).collect::<Vec<_>>(),
        "exercises": crate::exercises::index(),
        "phase_kinds": PHASE_KINDS,
        "presets": [
            {"name": "male", "height_m": 1.76, "kg": 69.4, "muscle": 0.65, "what": "an adult man of about 30, trained but ordinary"},
            {"name": "female", "height_m": 1.64, "kg": 52.1, "muscle": 0.65, "what": "an adult woman of about 30, trained but ordinary"},
        ],
        "muscle_fields": "key: what to write; en, it: names; wger: the muscle's id in the wger exercise database, for links (empty when wger has none); free_exercise_db: its name in free-exercise-db (null when it has none)",
        "strength": crate::load::STRENGTH
            .iter()
            .map(|(joint, action, v, source)| json!({"joint": joint, "action": action, "men": v[0], "women": v[1], "source": source}))
            .collect::<Vec<_>>(),
        "strength_by_angle": crate::load::BY_ANGLE
            .iter()
            .map(|(joint, action, c, range)| json!({"joint": joint, "action": action, "men": c[0], "women": c[1], "range": range, "source": "anderson2007"}))
            .collect::<Vec<_>>(),
        "strength_fields": "strength: the largest moment of each action, Nm per kg of body mass (the grip: N/kg), which the joints' loads are read against; strength_by_angle: for the hip and the knee, that peak times cos(C2·(θ − C3)), [C2, C3] by sex, θ the joint's flexion in radians held within range",
        "sources": crate::load::SOURCES.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "attribution": muscle_attribution(),
    })
}

/// The example in the catalogue: the repo's squat.
const EXAMPLE: &str = include_str!("../../../examples/squat.md");

/// What a positive angle of a joint's degree of freedom does.
fn positive(joint: &str, dof: &str) -> &'static str {
    let base = joint.trim_end_matches("_l").trim_end_matches("_r");
    match (base, dof) {
        ("body", "pitch") => "the whole body leans forward (90: face down, horizontal)",
        ("body", "roll") => "the whole body tilts to its right",
        ("body", "yaw") => "the whole body turns to its right",
        ("trunk" | "neck", "flexion") => "bends forward",
        ("trunk" | "neck", "lateral") => "bends to the right",
        ("trunk" | "neck", "rotation") => "turns to the right",
        ("hip", "flexion") => "the thigh goes forward and up",
        ("hip", "abduction") => "the thigh goes out to the side",
        ("hip", "rotation") => "internal: the knee turns inward (with the knee bent, the foot swings outward)",
        ("knee", "flexion") => "the heel goes toward the buttock",
        ("ankle", "flexion") => {
            "dorsiflexion: the toes go up, the shin leans forward over the foot; negative is pointing the foot (on tiptoe)"
        }
        ("shoulder", "flexion") => "the arm goes forward and up (180: overhead); negative takes it back",
        ("shoulder", "abduction") => "the arm goes out to the side and up",
        ("shoulder", "rotation") => "internal: with the elbow bent, the forearm turns toward the belly",
        ("elbow", "flexion") => "the hand goes toward the shoulder",
        ("forearm", "rotation") => {
            "pronation: from thumbs forward (the zero, palms facing the thighs) the palm turns backward; with the arm raised forward the palm turns down (85: palm down); negative is supination"
        }
        ("wrist", "flexion") => {
            "the palm bends toward the forearm; negative bends the back of the hand toward it (a palm flat on the floor under a vertical arm: about -90)"
        }
        ("wrist", "deviation") => "the hand bends toward the thumb (radial); negative toward the little finger (ulnar)",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_names_every_proportion() {
        let build = GUIDE.iter().find(|g| g.starts_with("`build:")).unwrap();
        let list = build
            .split("(0 the build's own): ")
            .nth(1)
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let named: Vec<&str> = list.split(", ").collect();
        assert_eq!(named, crate::shape::LOCALS);
    }

    #[test]
    fn catalogue_loads_with_both_sides() {
        assert_eq!(muscles().len(), 74);
        assert_eq!(resolve_muscle("gluteus_maximus").unwrap().len(), 2);
        assert_eq!(resolve_muscle("quadriceps_femoris").unwrap().len(), 6);
        assert_eq!(resolve_muscle("biceps_brachii_r").unwrap().len(), 1);
        assert!(resolve_muscle("quadricep").is_none());
        assert!(muscle_attribution().contains("BodyParts3D"));
        assert!(crate::spec::block_of_note(EXAMPLE).is_some());
        for joint in [
            "body",
            "trunk",
            "neck",
            "hip_l",
            "knee_l",
            "ankle_l",
            "shoulder_l",
            "elbow_l",
            "forearm_l",
            "wrist_l",
        ] {
            let dofs: &[&str] = match joint {
                "body" => &["pitch", "roll", "yaw"],
                "trunk" | "neck" => &["flexion", "lateral", "rotation"],
                "hip_l" | "shoulder_l" => &["flexion", "abduction", "rotation"],
                "forearm_l" => &["rotation"],
                "wrist_l" => &["flexion", "deviation"],
                _ => &["flexion"],
            };
            for d in dofs {
                assert!(!positive(joint, d).is_empty(), "{joint}.{d} has no meaning");
            }
        }
    }
}
