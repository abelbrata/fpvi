//! The game natives this mod uses, by 64-bit id (the ids and argument lists come from the
//! ViceHook SDK's natives.h, itself built from the ScriptHook VI native list, CC BY 4.0).
//! All of these run on the script fiber only.

use crate::hook::{Entity, Hook, b, f, i, unpack_v3, v3};

const IS_WAYPOINT_ACTIVE: u64 = 0x3954A11BDFD4E440;
const GET_WAYPOINT_COORDS: u64 = 0x3C0878C4D64CF2F8;
const PLAYER_PED_ID: u64 = 0x6471F11FF69D8A77;
const GET_ENTITY_COORDS: u64 = 0x6C660BB25792A0F9;
const GET_ENTITY_MODEL: u64 = 0x6DEF2C9A2589560C;
const GET_ENTITY_SPEED: u64 = 0x5ACC207E04945AEF;
const IS_ENTITY_IN_AIR: u64 = 0xB68DFF497791C813;
const IS_THIS_MODEL_A_BOAT: u64 = 0xA48BC4EA86630383;
const IS_THIS_MODEL_A_TRAIN: u64 = 0x3E120E8B03F73707;
const GET_ENTITY_HEADING: u64 = 0x91D0AAF83DCF226A;
const IS_ENTITY_DEAD: u64 = 0x18AFB44582A4E077;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D157829F6B52FE;
const FREEZE_ENTITY_POSITION: u64 = 0x294E68AB82610485;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD903475A3C78C9;
const SET_ENTITY_COORDS: u64 = 0xF9F5FD94F97BC258;
const SET_ENTITY_HEADING: u64 = 0xBA3B9AE430D463F9;
const CREATE_CAMERA: u64 = 0x15B993B9A8320786;
const DESTROY_CAM: u64 = 0x2802AEBAB1981F49;
const SET_CAM_ACTIVE: u64 = 0x9EC7FF3778D6A435;
const SET_CAM_COORD: u64 = 0x611B6219061182BE;
const SET_CAM_ROT: u64 = 0xF52878E69C20597E;
const SET_CAM_FOV: u64 = 0x77262BD6D89991A6;
const SET_CAM_NEAR_CLIP: u64 = 0x8D59EC9B56DBFD7D;
const IS_GAMEPLAY_CAM_RENDERING: u64 = 0xB7CB1BED799F158E;
const GET_GAMEPLAY_CAM_COORD: u64 = 0xF467A691A6ACDFDF;
const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6A859FDAD2D4A;
const GET_GAMEPLAY_CAM_FOV: u64 = 0x311391AF095691A5;
const RENDER_SCRIPT_CAMS: u64 = 0x1B6BD1B0CCD7EE98;
const SET_FOCUS_POS_AND_VEL: u64 = 0x99BABF1DDA091077;
const CLEAR_FOCUS: u64 = 0x1B6C104179335083;
const REQUEST_COLLISION_AT_COORD: u64 = 0x9D5FCC36F5C8DF0E;
const SHAPE_TEST_LOS_PROBE: u64 = 0x5CE1AA79C886F927;
const GET_SHAPE_TEST_RESULT: u64 = 0xAEF704E212175383;

const ADD_EXPLOSION: u64 = 0x6256DACF8290A709;
const GET_WATER_HEIGHT: u64 = 0xD77EC09603574DC0;
const DOES_ENTITY_EXIST: u64 = 0xD1F0E9882BD42914;

const IS_MODEL_VALID: u64 = 0xF848F103C6D37271;
const REQUEST_MODEL: u64 = 0x9DB903CF05D701C5;
const HAS_MODEL_LOADED: u64 = 0x622A2E49ED7C4747;
const SET_MODEL_AS_NO_LONGER_NEEDED: u64 = 0xD742B065B5269106;
const SET_ENTITY_COORDS_NO_OFFSET: u64 = 0x53E25C7ADC65CCAE;
const SET_ENTITY_ROTATION: u64 = 0x0121BBE16337CEB2;
const SET_ENTITY_VISIBLE: u64 = 0x37B27ED0E86B4B03;
const SET_ENTITY_COLLISION: u64 = 0xF6BAC47309907DF6;
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1A79123E63D77;
const DELETE_ENTITY: u64 = 0x42E65B68B32C7387;
const SET_VEHICLE_ENGINE_ON: u64 = 0x3465D18749B305EB;

/// The default scripted camera type (joaat of "DEFAULT_SCRIPTED_CAMERA").
pub const DEFAULT_SCRIPTED_CAMERA: u32 = 0x019286A9;
/// Shape test types: map, vehicles, ped capsules, ragdolls, objects. Foliage stays fly-through.
pub const PROBE_TYPES: i32 = 1 | 2 | 4 | 8 | 16;
const FOLIAGE: i32 = 256;

pub fn player_ped(h: &Hook) -> Entity {
    let r = h.call(PLAYER_PED_ID, &[]);
    Entity(r[0], r[1])
}

pub fn entity_coords(h: &Hook, e: Entity) -> [f32; 3] {
    unpack_v3(h.call(GET_ENTITY_COORDS, &[e.0, e.1, b(true)]))
}

/// Radians in this game.
pub fn entity_heading(h: &Hook, e: Entity) -> f32 {
    f32::from_bits(h.call(GET_ENTITY_HEADING, &[e.0, e.1])[0] as u32)
}

/// The map waypoint the player set, if there is one. The game gives its x and y; z is unreliable.
pub fn waypoint(h: &Hook) -> Option<[f32; 3]> {
    if h.call(IS_WAYPOINT_ACTIVE, &[])[0] as u32 == 0 {
        return None;
    }
    let p = unpack_v3(h.call(GET_WAYPOINT_COORDS, &[]));
    (p[0] != 0.0 || p[1] != 0.0).then_some(p)
}

pub fn is_dead(h: &Hook, e: Entity) -> bool {
    h.call(IS_ENTITY_DEAD, &[e.0, e.1])[0] as u32 != 0
}

/// What sort of vehicle it is, for a target.
pub fn vehicle_kind(h: &Hook, e: Entity) -> crate::strike::Kind {
    use crate::strike::Kind;
    let model = h.call(GET_ENTITY_MODEL, &[e.0, e.1])[0];
    let yes = |id: u64, args: &[u64]| h.call(id, args)[0] as u32 != 0;
    let speed = f32::from_bits(h.call(GET_ENTITY_SPEED, &[e.0, e.1])[0] as u32);
    if yes(IS_THIS_MODEL_A_BOAT, &[model]) {
        Kind::Boat
    } else if yes(IS_THIS_MODEL_A_TRAIN, &[model]) {
        Kind::Train
    } else if speed > 5.0 && yes(IS_ENTITY_IN_AIR, &[e.0, e.1]) {
        Kind::Aircraft
    } else if speed > 1.0 {
        Kind::Moving
    } else {
        Kind::Parked
    }
}

/// The vehicle the ped sits in; an invalid entity when on foot.
pub fn vehicle_of(h: &Hook, ped: Entity) -> Entity {
    let r = h.call(GET_VEHICLE_PED_IS_USING, &[ped.0, ped.1, b(false)]);
    Entity(r[0], r[1])
}

pub fn freeze(h: &Hook, e: Entity, on: bool) {
    if !e.valid() {
        return;
    }
    h.call(FREEZE_ENTITY_POSITION, &[e.0, e.1, b(on)]);
}

pub fn invincible(h: &Hook, e: Entity, on: bool) {
    h.call(SET_ENTITY_INVINCIBLE, &[e.0, e.1, b(on)]);
}

pub fn set_coords(h: &Hook, e: Entity, p: [f32; 3]) {
    let v = v3(p[0], p[1], p[2]);
    h.call(SET_ENTITY_COORDS, &[e.0, e.1, v[0], v[1], b(false), b(false), b(false), b(false), f(0.0)]);
}

pub fn set_heading(h: &Hook, e: Entity, radians: f32) {
    h.call(SET_ENTITY_HEADING, &[e.0, e.1, f(radians)]);
}

pub fn create_camera(h: &Hook) -> i32 {
    h.call(CREATE_CAMERA, &[DEFAULT_SCRIPTED_CAMERA as u64, b(false)])[0] as u32 as i32
}

pub fn destroy_camera(h: &Hook, cam: i32) {
    h.call(DESTROY_CAM, &[i(cam), b(false)]);
}

pub fn camera_active(h: &Hook, cam: i32, on: bool) {
    h.call(SET_CAM_ACTIVE, &[i(cam), b(on)]);
}

/// Shows (or stops showing) the scripted camera instead of the gameplay one.
pub fn render_script_cams(h: &Hook, on: bool) {
    h.call(RENDER_SCRIPT_CAMS, &[b(on), b(false), i(0), b(true), b(false), i(0)]);
}

pub fn camera_place(h: &Hook, cam: i32, pos: [f32; 3], rot_radians: [f32; 3], fov: f32, near: f32) {
    let p = v3(pos[0], pos[1], pos[2]);
    h.call(SET_CAM_COORD, &[i(cam), p[0], p[1], b(false)]);
    let r = v3(rot_radians[0], rot_radians[1], rot_radians[2]);
    // rotation order 2, as game scripts pass it
    h.call(SET_CAM_ROT, &[i(cam), r[0], r[1], i(2), b(false)]);
    h.call(SET_CAM_FOV, &[i(cam), f(fov)]);
    h.call(SET_CAM_NEAR_CLIP, &[i(cam), f(near)]);
}

/// A camera standing exactly where the game's is, already on screen. None when the game's own
/// camera is not the one showing (a cutscene, another mod).
pub fn still_camera(h: &Hook) -> Option<i32> {
    if h.call(IS_GAMEPLAY_CAM_RENDERING, &[])[0] as u32 == 0 {
        return None;
    }
    let cam = create_camera(h);
    if cam == 0 {
        return None;
    }
    let p = unpack_v3(h.call(GET_GAMEPLAY_CAM_COORD, &[]));
    let r = unpack_v3(h.call(GET_GAMEPLAY_CAM_ROT, &[i(2)]));
    let fov = h.call(GET_GAMEPLAY_CAM_FOV, &[])[0];
    let (p, r) = (v3(p[0], p[1], p[2]), v3(r[0], r[1], r[2]));
    h.call(SET_CAM_COORD, &[i(cam), p[0], p[1], b(false)]);
    h.call(SET_CAM_ROT, &[i(cam), r[0], r[1], i(2), b(false)]);
    h.call(SET_CAM_FOV, &[i(cam), fov]);
    camera_active(h, cam, true);
    render_script_cams(h, true);
    Some(cam)
}

pub fn set_focus(h: &Hook, pos: [f32; 3], vel: [f32; 3]) {
    let p = v3(pos[0], pos[1], pos[2]);
    let v = v3(vel[0], vel[1], vel[2]);
    h.call(SET_FOCUS_POS_AND_VEL, &[p[0], p[1], v[0], v[1]]);
}

pub fn clear_focus(h: &Hook) {
    h.call(CLEAR_FOCUS, &[]);
}

pub fn request_collision(h: &Hook, pos: [f32; 3]) {
    let p = v3(pos[0], pos[1], pos[2]);
    h.call(REQUEST_COLLISION_AT_COORD, &[p[0], p[1]]);
}

/// One of the game's ordinary explosions (type 0), heard and seen.
pub fn explode(h: &Hook, p: [f32; 3], scale: f32, shake: f32) {
    let v = v3(p[0], p[1], p[2]);
    h.call(ADD_EXPLOSION, &[v[0], v[1], i(0), f(scale), b(true), b(false), f(shake)]);
}

/// The height of the water at `p`, if there is any.
pub fn water_height(h: &Hook, p: [f32; 3]) -> Option<f32> {
    let v = v3(p[0], p[1], p[2]);
    let mut z = [0.0f32; 4];
    let r = h.call(GET_WATER_HEIGHT, &[v[0], v[1], z.as_mut_ptr() as u64]);
    (r[0] as u32 & 0xff != 0 && z[0].is_finite()).then_some(z[0])
}

pub fn exists(h: &Hook, e: Entity) -> bool {
    h.call(DOES_ENTITY_EXIST, &[e.0, e.1])[0] as u32 & 0xff != 0
}

pub fn model_valid(h: &Hook, key: u64) -> bool {
    h.call(IS_MODEL_VALID, &[key])[0] as u32 & 0xff != 0
}

pub fn request_model(h: &Hook, key: u64) {
    h.call(REQUEST_MODEL, &[key, b(false)]);
}

pub fn model_loaded(h: &Hook, key: u64) -> bool {
    h.call(HAS_MODEL_LOADED, &[key])[0] as u32 & 0xff != 0
}

pub fn release_model(h: &Hook, key: u64) {
    h.call(SET_MODEL_AS_NO_LONGER_NEEDED, &[key]);
}

/// `rot` is pitch, roll and heading in radians.
pub fn move_entity(h: &Hook, e: Entity, pos: [f32; 3], rot: [f32; 3]) {
    let (p, r) = (v3(pos[0], pos[1], pos[2]), v3(rot[0], rot[1], rot[2]));
    h.call(SET_ENTITY_COORDS_NO_OFFSET, &[e.0, e.1, p[0], p[1], b(false), b(false), b(false), f(0.0)]);
    h.call(SET_ENTITY_ROTATION, &[e.0, e.1, r[0], r[1], i(2), b(false)]);
}

pub fn set_visible(h: &Hook, e: Entity, on: bool) {
    h.call(SET_ENTITY_VISIBLE, &[e.0, e.1, b(on)]);
}

pub fn no_collision(h: &Hook, e: Entity) {
    h.call(SET_ENTITY_COLLISION, &[e.0, e.1, b(false), b(false), b(false)]);
}

pub fn engine_off(h: &Hook, e: Entity) {
    h.call(SET_VEHICLE_ENGINE_ON, &[e.0, e.1, b(false), b(true), b(true)]);
}

pub fn delete_entity(h: &Hook, mut e: Entity) {
    h.call(SET_ENTITY_AS_MISSION_ENTITY, &[e.0, e.1, b(true), b(true)]);
    h.call(DELETE_ENTITY, &[&mut e as *mut Entity as u64]);
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct V4([f32; 4]);

pub struct Probe {
    pub end: [f32; 3],
    pub normal: [f32; 3],
}

/// One synchronous line probe. `ignore` is not hit (the player's ped).
pub fn line_probe(h: &Hook, from: [f32; 3], to: [f32; 3], ignore: Entity) -> Option<Probe> {
    probe(h, from, to, ignore, PROBE_TYPES)
}

/// The same, and leaves and bushes count too.
pub fn leaf_probe(h: &Hook, from: [f32; 3], to: [f32; 3], ignore: Entity) -> Option<Probe> {
    probe(h, from, to, ignore, PROBE_TYPES | FOLIAGE)
}

fn probe(h: &Hook, from: [f32; 3], to: [f32; 3], ignore: Entity, types: i32) -> Option<Probe> {
    let a = v3(from[0], from[1], from[2]);
    let c = v3(to[0], to[1], to[2]);
    let test = h.call(SHAPE_TEST_LOS_PROBE, &[a[0], a[1], c[0], c[1], i(types), ignore.0, ignore.1, i(0)])[0] as u32 as i32;
    if test == 0 {
        return None; // no free shape test
    }
    let mut hit: u32 = 0;
    let mut end = V4::default();
    let mut normal = V4::default();
    let mut ent = [0u64; 2];
    let r = h.call(
        GET_SHAPE_TEST_RESULT,
        &[i(test), &mut hit as *mut u32 as u64, &mut end as *mut V4 as u64, &mut normal as *mut V4 as u64, ent.as_mut_ptr() as u64, b(false)],
    );
    if r[0] as u32 != 2 || hit == 0 {
        return None;
    }
    Some(Probe { end: [end.0[0], end.0[1], end.0[2]], normal: [normal.0[0], normal.0[1], normal.0[2]] })
}
