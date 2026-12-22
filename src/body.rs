//! The drone as others see it: the game's own race drone, moved along with the simulated one while
//! the camera looks from outside (chase, line of sight). Made the first time it is needed.

use crate::hook::Hook;
use crate::log;
use crate::natives as nat;
use crate::hook::Entity;
use std::time::Instant;

/// Model keys of the game's race drones, best first: dzy200, dzy80.
const MODELS: [u64; 2] = [0xa63baa8e11cbbcff, 0x82626dc593d0a997];

#[derive(Default)]
pub struct Body {
    pub entity: Entity,
    shown: bool,
    /// Which model is loading, since when.
    loading: Option<(u64, Instant)>,
    /// The game did not give one: no more tries this flight.
    pub failed: bool,
}

impl Body {
    /// Once a frame, with the drone at `pos`; `rot` is pitch, roll and heading in radians.
    pub fn update(&mut self, h: &Hook, outside: bool, pos: [f32; 3], rot: [f32; 3]) {
        if !outside {
            return self.hide(h);
        }
        if self.failed {
            return;
        }
        if self.entity.valid() && !nat::exists(h, self.entity) {
            log!("drone body: the game took it away");
            (self.entity, self.shown, self.failed) = (Entity::default(), false, true);
            return;
        }
        if !self.entity.valid() && !self.make(h, pos) {
            return;
        }
        nat::move_entity(h, self.entity, pos, rot);
        if !self.shown {
            nat::set_visible(h, self.entity, true);
            self.shown = true;
        }
    }

    pub fn hide(&mut self, h: &Hook) {
        if self.shown {
            nat::set_visible(h, self.entity, false);
            self.shown = false;
        }
    }

    pub fn remove(&mut self, h: &Hook) {
        if self.entity.valid() && nat::exists(h, self.entity) {
            nat::delete_entity(h, self.entity);
        }
        if let Some((key, _)) = self.loading {
            nat::release_model(h, key);
        }
        *self = Body::default();
    }

    /// Loads the model over some frames, then puts it in the world. True once it is there.
    fn make(&mut self, h: &Hook, pos: [f32; 3]) -> bool {
        let (key, since) = match self.loading {
            Some(l) => l,
            None => {
                let Some(key) = MODELS.into_iter().find(|k| nat::model_valid(h, *k)) else {
                    log!("drone body: this game has none of the race drones");
                    self.failed = true;
                    return false;
                };
                nat::request_model(h, key);
                *self.loading.insert((key, Instant::now()))
            }
        };
        if !nat::model_loaded(h, key) {
            if since.elapsed().as_secs() >= 10 {
                log!("drone body: the model did not load");
                nat::release_model(h, key);
                (self.loading, self.failed) = (None, true);
            }
            return false;
        }
        let made = h.spawn_vehicle(key, pos);
        nat::release_model(h, key);
        self.loading = None;
        match made {
            Some(e) => {
                // Only looks: libfpv flies it and does the collisions.
                nat::no_collision(h, e);
                nat::freeze(h, e, true);
                nat::invincible(h, e, true);
                nat::engine_off(h, e);
                (self.entity, self.shown) = (e, true);
                log!("drone body: model {key:016x} in the world");
                true
            }
            None => {
                log!("drone body: the game refused it, see ViceHook.log");
                self.failed = true;
                false
            }
        }
    }
}
