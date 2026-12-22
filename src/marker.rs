//! The game's own drone race gates (a glowing ring with a chevron), placed for our courses.
//!
//! Ported from Vice City FPV's marker.cpp (GPL-3.0). The natives read a script object at fixed
//! places, so this only runs on the one game build they were read from: image size and code bytes
//! are compared first, and `create` gives None anywhere else. The gates are then drawn by us.
//! These stand in the world: our own drawing lies over the finished picture and shakes against it,
//! most of all with frame generation.
//! Script fiber only.

use crate::hook::{Hook, i};
use crate::log;
use crate::race::Gate;
use std::sync::OnceLock;

const CREATE: u64 = 0x3EE3A8EDB00C611A;
const MODIFY: u64 = 0xF328ABEBE20D5E19;
const REMOVE: u64 = 0xAD5DE3C4D6CD6A2C;
const GATE_CLASS: u64 = 0xC712DB1799A73039;
const STATE_CLASS: u64 = 0x6591D42C6A97A58F;

const IMAGE_SIZE: usize = 0xB06_D000;
const READER: usize = 0x29E_B250;
const READER_BYTES: [u8; 24] =
    [0x56, 0x57, 0x53, 0x48, 0x81, 0xec, 0x90, 0x00, 0x00, 0x00, 0x48, 0x89, 0xd7, 0x66, 0xba, 0x55, 0x00, 0x45, 0x31, 0xc0, 0x48, 0x89, 0xce, 0xe8];
/// The race's own sum for a chevron's angles, from a gate and its neighbours. Pure arithmetic.
const AIM: usize = 0x2D1_1790;
const AIM_BYTES: [u8; 9] = [0x56, 0x57, 0x48, 0x81, 0xec, 0xe8, 0x00, 0x00, 0x00];

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Vec4([f32; 4]);

#[repr(C, align(16))]
struct AimInput {
    gate: Vec4,
    prev: Vec4,
    next: Vec4,
    limits: [f32; 4],
}
type AimFn = unsafe extern "C" fn(*mut Vec4, *const AimInput);

#[repr(C)]
struct Record {
    skip: [u64; 2],
    class: u64,
    more: [u64; 16],
}
static GATE_RECORD: Record = Record { skip: [0; 2], class: GATE_CLASS, more: [0; 16] };
static STATE_RECORD: Record = Record { skip: [0; 2], class: STATE_CLASS, more: [0; 16] };

/// The object starts at `record`; `pad` only puts the vectors on 16 bytes.
#[repr(C, align(16))]
struct GateObject {
    pad: u64,
    record: *const Record,
    pos: Vec4,
    chevron: Vec4,
    ring: Vec4,
    scale: f32,
    finish: u8,
    skip: [u8; 19],
}
const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(GateObject, pos) - offset_of!(GateObject, record) == 0x08);
    assert!(offset_of!(GateObject, chevron) - offset_of!(GateObject, record) == 0x18);
    assert!(offset_of!(GateObject, ring) - offset_of!(GateObject, record) == 0x28);
    assert!(offset_of!(GateObject, scale) - offset_of!(GateObject, record) == 0x38);
    assert!(offset_of!(GateObject, finish) - offset_of!(GateObject, record) == 0x3C);
};

#[repr(C)]
struct StateObject {
    record: *const Record,
    state: i32,
    skip: [i32; 5],
}

/// What a gate looks like, as the game's race sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Later = 1,
    Next = 2,
    Passed = 3,
}

fn aim_fn(h: &Hook) -> Option<AimFn> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let at = *F.get_or_init(|| {
        let found = h.game_image().filter(|&(_, size)| size == IMAGE_SIZE).and_then(|(base, _)| {
            let (mut a, mut r) = ([0u8; 9], [0u8; 24]);
            let same = h.read(base + AIM, &mut a) && h.read(base + READER, &mut r) && a == AIM_BYTES && r == READER_BYTES;
            (same && [CREATE, MODIFY, REMOVE].iter().all(|&n| h.has_native(n))).then_some(base + AIM)
        });
        log!("race gates: {}", if found.is_some() { "the game's own" } else { "not this game build, drawn by FPVI" });
        found
    });
    // SAFETY: the function starts with the exact code of the build its signature was read from.
    at.map(|a| unsafe { std::mem::transmute::<usize, AimFn>(a) })
}

/// Places gate `g` in `shape` (`race::GATES`): the game's ring, a plain one, or a frame of small
/// plain ones. Empty when the game cannot or will not.
pub fn create_shape(h: &Hook, shape: i32, g: &Gate, prev: [f32; 3], next: [f32; 3], finish: bool) -> Vec<i32> {
    let Some(beads) = crate::race::beads(shape) else {
        return create(h, g, prev, next, finish || shape == 2).into_iter().collect();
    };
    let mut ids = Vec::with_capacity(beads.len());
    for [x, y] in beads {
        let small = Gate { pos: g.at(x * g.radius, y * g.radius), dir: g.dir, radius: g.radius * crate::race::BEAD };
        match create(h, &small, prev, next, true) {
            Some(id) => ids.push(id),
            None => {
                log!("race gates: the game stopped after {} small rings", ids.len());
                ids.drain(..).for_each(|id| remove(h, id));
                break;
            }
        }
    }
    ids
}

/// Places a ring; a `finish` one has no chevron in it. None when the game cannot or will not.
pub fn create(h: &Hook, g: &Gate, prev: [f32; 3], next: [f32; 3], finish: bool) -> Option<i32> {
    let aim = aim_fn(h)?;
    let v = |p: [f32; 3]| Vec4([p[0], p[1], p[2], 0.0]);
    let heading = (-g.dir[0]).atan2(g.dir[1]).to_degrees();
    let mut o = GateObject {
        pad: 0,
        record: &GATE_RECORD,
        pos: v(g.pos),
        chevron: Vec4::default(),
        ring: Vec4([g.dir[2].clamp(-1.0, 1.0).asin().to_degrees(), 0.0, heading, 0.0]),
        scale: 0.55 * g.radius,
        finish: finish as u8,
        skip: [0; 19],
    };
    // The sum has no answer for neighbours straight above or below: lean along the course.
    let lean = |p: [f32; 3], s: f32| if (p[0] - g.pos[0]).hypot(p[1] - g.pos[1]) < 0.1 { [g.pos[0] + g.dir[0] * s, g.pos[1] + g.dir[1] * s, p[2]] } else { p };
    let input = AimInput { gate: o.pos, prev: v(lean(prev, -1.0)), next: v(lean(next, 1.0)), limits: [30.0, 10.0, 0.0, 0.0] };
    unsafe { aim(&mut o.chevron, &input) };
    if !o.chevron.0[..3].iter().all(|x| x.is_finite()) {
        o.chevron = Vec4([60.0, 0.0, heading + 180.0, 0.0]);
    }
    let id = h.call(CREATE, &[&o.record as *const _ as u64])[0] as u32 as i32;
    (id > 0).then_some(id)
}

pub fn set_look(h: &Hook, id: i32, look: Look) {
    let o = StateObject { record: &STATE_RECORD, state: look as i32, skip: [0; 5] };
    h.call(MODIFY, &[i(id), &o as *const _ as u64]);
}

pub fn remove(h: &Hook, id: i32) {
    h.call(REMOVE, &[i(id)]);
}
