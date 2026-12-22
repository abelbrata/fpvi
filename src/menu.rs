//! The in-game menu (Ctrl+Alt+D): tabs of settings, changed with the arrow keys (Q and E switch tabs).
//! Pure state, no drawing and no game calls; `game.rs` applies the changes and `screens.rs` draws it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    /// Take off, or land and go back to the player.
    Fly,
    /// One of `drones::DRONES`.
    Drone(u8),
    GameHud,
    Mode,
    Air,
    Camera,
    /// How far the FPV camera points up, in degrees.
    Angle,
    /// Who shows the race gates.
    Gates,
    Start,
    SaveHere,
    Waypoint,
    ClearStart,
    Volume,
    Sound,
    Hud,
    Sticks,
    /// The look of analog goggles.
    Analog,
    Perf,
    StickArm,
    Radio,
    /// Start a race in the chosen arena, or leave the one running.
    Race,
    Arena,
    Laps,
    /// Start a kamikaze run, or go on without the charge.
    Strike,
    Blast,
    Targets,
    NextTarget,
    /// What to do about new versions.
    Updates,
    /// Look for one, or install it.
    Update,
}

/// The three ways to fly come first, then what holds for all of them.
pub const TABS: [&str; 6] = ["FLY", "RACE", "KAMIKAZE", "DRONE", "OPTIONS", "SETUP"];
/// How many of the tabs are ways to fly.
pub const MODES: usize = 3;
pub const TAB_FLY: usize = 0;
pub const TAB_RACE: usize = 1;
pub const TAB_STRIKE: usize = 2;
pub const TAB_DRONE: usize = 3;
const TAB_OPTIONS: usize = 4;
const TAB_SETUP: usize = 5;

/// The most rows any tab shows.
pub const MAX_ROWS: usize = 7;

#[derive(Clone, Debug)]
pub struct Item {
    pub id: Id,
    pub label: &'static str,
    pub value: i32,
    pub tab: usize,
}

/// How a row is drawn and changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `< value >`, steps through a list.
    Choice,
    /// An on/off switch.
    Toggle,
    /// A bar from 0 to 10.
    Slider,
    /// One of a list: Enter picks it, `value` 1 marks the picked one.
    Pick,
    /// Does something when Enter is pressed.
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    /// The value of this item changed.
    Changed(Id),
    /// An action item was activated.
    Open(Id),
}

const ONOFF: &[&str] = &["Off", "On"];

impl Item {
    fn choices(&self) -> Option<&'static [&'static str]> {
        Some(match self.id {
            Id::Mode => &crate::settings::MODES,
            Id::Air => &crate::settings::AIRS,
            Id::Camera => &["FPV", "Chase", "Line of sight"],
            Id::Start => &["In front of me", "Saved point"],
            Id::Arena => &crate::race::NAMES,
            Id::Laps => &crate::race::LAP_NAMES,
            Id::Gates => &crate::race::GATES,
            Id::Analog => &crate::analog::LEVELS,
            Id::Blast => &crate::strike::BLASTS,
            Id::Updates => &crate::update::MODE_NAMES,
            Id::Update => &crate::update::STATE_NAMES,
            Id::Sound | Id::Hud | Id::GameHud | Id::Sticks | Id::Perf | Id::StickArm | Id::Targets => ONOFF,
            Id::Race | Id::Strike | Id::NextTarget | Id::Fly | Id::Drone(_) | Id::Volume | Id::Angle | Id::SaveHere | Id::Waypoint | Id::ClearStart | Id::Radio => return None,
        })
    }

    pub fn kind(&self) -> Kind {
        match self.id {
            Id::Sound | Id::Hud | Id::GameHud | Id::Sticks | Id::Perf | Id::StickArm | Id::Targets => Kind::Toggle,
            Id::Volume => Kind::Slider,
            Id::Drone(_) => Kind::Pick,
            Id::Fly | Id::SaveHere | Id::Waypoint | Id::ClearStart | Id::Radio | Id::Race | Id::Strike | Id::NextTarget | Id::Update => Kind::Action,
            Id::Angle | Id::Analog | Id::Gates | Id::Arena | Id::Laps | Id::Blast | Id::Mode | Id::Air | Id::Camera | Id::Start | Id::Updates => Kind::Choice,
        }
    }

    pub fn is_action(&self) -> bool {
        matches!(self.kind(), Kind::Action | Kind::Pick)
    }

    pub fn text(&self) -> String {
        match (self.choices(), self.id) {
            (Some(c), _) => c[self.value.clamp(0, c.len() as i32 - 1) as usize].to_string(),
            (None, Id::Volume) => format!("{} %", self.value * 10),
            (None, Id::Angle) => format!("{}°", self.value),
            (None, Id::Fly) => if self.value != 0 { "Land" } else { "Take off" }.to_string(),
            (None, Id::Drone(_)) => if self.value != 0 { "In use" } else { "Choose" }.to_string(),
            (None, Id::Race | Id::Strike) => if self.value != 0 { "Stop" } else { "Start" }.to_string(),
            (None, Id::NextTarget) => "Next".to_string(),
            (None, Id::SaveHere) => "Save".to_string(),
            (None, Id::Waypoint) => "Set".to_string(),
            (None, Id::ClearStart) => "Forget".to_string(),
            _ => "Open".to_string(),
        }
    }

    /// One line about what the selected setting does.
    pub fn hint(&self) -> &'static str {
        match self.id {
            Id::Fly => "Fly freely, or land and go back to your character. Ctrl+Alt+F does the same at any time.",
            Id::Drone(i) => crate::drones::get(i as i32).about,
            Id::GameHud => "The game's own minimap and HUD go away while you fly.",
            Id::Mode => "Acro: you control the rotation rate. Angle and Horizon level the drone. Radio: your AUX2 switch.",
            Id::Air => "Air mode keeps the motors spinning at low throttle, for flips and rolls. Radio: your AUX5 switch.",
            Id::Camera => "Which view you see while flying (key C).",
            Id::Angle => "Tilt of the FPV camera. More for fast flying. In flight: Page Up / Page Down, or Ctrl + and Ctrl -.",
            Id::Gates => "All shapes are built from the game's own glowing rings and stand still in the world. Game: with an arrow in it.",
            Id::Start => "Where the drone starts and returns to on reset: in front of you, or the point you saved.",
            Id::SaveHere => "Make your position (or the drone's, while flying) the start point. Also Ctrl+Alt+S.",
            Id::Waypoint => "Put a waypoint on the map first. The drone will start there.",
            Id::ClearStart => "Forget the saved start point and go back to starting in front of you.",
            Id::Perf => "Frame rate and the cost of the drone's collision checks, in the corner.",
            Id::Volume => "Motor sound level.",
            Id::Sound => "Motor sound on or off.",
            Id::Hud => "The status, battery and speed display. Press H in flight to hide or show it.",
            Id::Analog => "Grain, scan lines and interference in the FPV camera, like analog goggles. Drawn over the picture.",
            Id::Sticks => "The two stick squares and the switch lights in the corners.",
            Id::StickArm => "Arm: throttle down, yaw right, pitch down, roll left, hold 1 s. The mirror image disarms.",
            Id::Race => "Go to the arena and race. R: back to the last gate. Ctrl+Alt+R: start over. K: stop racing and fly on.",
            Id::Arena => crate::race::arena(self.value).about,
            Id::Laps => "Laps in a race. Courses that end somewhere else are always one run.",
            Id::Strike => "Fly with a charge. Live 1 s after arming and 10 m from the start, it goes off on impact. K: stop and fly on without it.",
            Id::Blast => "How big the explosion is.",
            Id::Targets => "Marks a real vehicle on the road. Come within 7 m of it to score a hit.",
            Id::Updates => "At the start of the game: tell you about a new version, install it by itself, or never look.",
            Id::Update => match self.value {
                3 => "A new version is ready to install. Your settings and calibration stay.",
                5 => "The new version starts the next time you start the game.",
                6 => "It did not work, your version is unchanged. The reason is in fpvi.log.",
                _ => "Look for a new version on GitHub now.",
            },
            Id::NextTarget => "Pick another vehicle.",
            Id::Radio => "Find your radio's axes and switches (not while flying).",
        }
    }

    fn max(&self) -> i32 {
        match self.choices() {
            Some(c) => c.len() as i32 - 1,
            None => 10,
        }
    }
}

pub struct Menu {
    pub items: Vec<Item>,
    /// Which tab is showing.
    pub tab: usize,
    /// The way to fly picked last: what the big button starts from the other tabs.
    pub mode: usize,
    /// The selected row, counted inside the tab.
    pub sel: usize,
}

impl Menu {
    /// `values` gives each item's starting value; the order here is the order on screen.
    pub fn new(values: &dyn Fn(Id) -> i32) -> Menu {
        let mut rows: Vec<(usize, Id, &'static str)> = vec![
            (TAB_FLY, Id::Fly, "Free flight"),
            (TAB_FLY, Id::Mode, "Flight mode"),
            (TAB_FLY, Id::Air, "Air mode"),
            (TAB_FLY, Id::Start, "Start point"),
            (TAB_FLY, Id::SaveHere, "Save start here"),
            (TAB_FLY, Id::Waypoint, "Start at map waypoint"),
            (TAB_FLY, Id::ClearStart, "Forget saved start"),
        ];
        rows.extend(crate::drones::DRONES.iter().enumerate().map(|(i, d)| (TAB_DRONE, Id::Drone(i as u8), d.name)));
        rows.extend([
            (TAB_RACE, Id::Race, "Race"),
            (TAB_RACE, Id::Arena, "Arena"),
            (TAB_RACE, Id::Laps, "Laps"),
            (TAB_RACE, Id::Gates, "Gates"),
            (TAB_STRIKE, Id::Strike, "Kamikaze"),
            (TAB_STRIKE, Id::Blast, "Blast"),
            (TAB_STRIKE, Id::Targets, "Mark a target"),
            (TAB_STRIKE, Id::NextTarget, "Another target"),
            (TAB_OPTIONS, Id::Camera, "Camera"),
            (TAB_OPTIONS, Id::Angle, "Camera angle"),
            (TAB_OPTIONS, Id::Hud, "Drone HUD"),
            (TAB_OPTIONS, Id::Analog, "Analog goggles"),
            (TAB_OPTIONS, Id::GameHud, "Hide game HUD"),
            (TAB_OPTIONS, Id::Sound, "Motor sound"),
            (TAB_OPTIONS, Id::Volume, "Volume"),
            (TAB_SETUP, Id::Radio, "Radio setup"),
            (TAB_SETUP, Id::StickArm, "Arm with sticks"),
            (TAB_SETUP, Id::Sticks, "Stick display"),
            (TAB_SETUP, Id::Perf, "Performance info"),
            (TAB_SETUP, Id::Updates, "New versions"),
            (TAB_SETUP, Id::Update, concat!("FPVI ", env!("CARGO_PKG_VERSION"))),
        ]);
        let items: Vec<Item> = rows.iter().map(|&(tab, id, label)| Item { id, label, value: values(id), tab }).collect();
        // Opens on what is running.
        let on = |id: Id| items.iter().any(|i| i.id == id && i.value != 0);
        let mode = if on(Id::Race) { TAB_RACE } else if on(Id::Strike) { TAB_STRIKE } else { TAB_FLY };
        Menu { items, tab: mode, mode, sel: 0 }
    }

    /// The drone the preview shows: the one under the cursor on the DRONE tab, else the picked one.
    pub fn shown_drone(&self) -> i32 {
        let picked = self.items.iter().find_map(|i| match i.id {
            Id::Drone(n) if i.value != 0 => Some(n as i32),
            _ => None,
        });
        match self.current().id {
            Id::Drone(n) => n as i32,
            _ => picked.unwrap_or(crate::drones::DEFAULT as i32),
        }
    }

    /// Whether the right side shows the drone instead of the radio.
    pub fn shows_drone(&self) -> bool {
        matches!(self.tab, TAB_FLY | TAB_DRONE | TAB_STRIKE)
    }

    /// The big button: what it does, and what it says. It belongs to the way to fly picked last.
    pub fn start(&self) -> (Id, &'static str) {
        if self.mode == TAB_RACE {
            return (Id::Race, if self.value(Id::Race) != 0 { "STOP RACE" } else { "START RACE" });
        }
        if self.mode == TAB_STRIKE {
            return (Id::Strike, if self.value(Id::Strike) != 0 { "STOP KAMIKAZE" } else { "START KAMIKAZE" });
        }
        (Id::Fly, if self.value(Id::Fly) != 0 { "LAND" } else { "START FLYING" })
    }

    /// Marks drone `n` as the picked one.
    pub fn pick_drone(&mut self, n: i32) {
        for i in &mut self.items {
            if let Id::Drone(d) = i.id {
                i.value = (d as i32 == n) as i32;
            }
        }
    }

    /// The rows of the tab showing.
    pub fn rows(&self) -> Vec<&Item> {
        self.items.iter().filter(|i| i.tab == self.tab).collect()
    }

    pub fn current(&self) -> &Item {
        self.rows()[self.sel]
    }

    pub fn up(&mut self) {
        let n = self.rows().len();
        self.sel = (self.sel + n - 1) % n;
    }

    pub fn down(&mut self) {
        let n = self.rows().len();
        self.sel = (self.sel + 1) % n;
    }

    /// Q and E: the previous or next tab, wrapping.
    pub fn tab_by(&mut self, d: i32) {
        self.tab = (self.tab as i32 + d).rem_euclid(TABS.len() as i32) as usize;
        self.note_mode();
        // The DRONE tab opens on the drone in use.
        self.sel = self.rows().iter().position(|i| matches!(i.id, Id::Drone(_)) && i.value != 0).unwrap_or(0);
    }

    fn note_mode(&mut self) {
        if self.tab < MODES {
            self.mode = self.tab;
        }
    }

    /// A click on tab `t`.
    pub fn go_tab(&mut self, t: usize) {
        if t < TABS.len() && t != self.tab {
            self.tab_by(t as i32 - self.tab as i32);
        }
    }

    /// The mouse over row `n`.
    pub fn hover(&mut self, n: usize) {
        if n < self.rows().len() {
            self.sel = n;
        }
    }

    /// The selected slider dragged to `v`.
    pub fn slide(&mut self, v: i32) -> Event {
        let id = self.current().id;
        if self.current().kind() != Kind::Slider || self.current().value == v.clamp(0, 10) {
            return Event::None;
        }
        self.set(id, v.clamp(0, 10));
        Event::Changed(id)
    }

    fn step(&mut self, d: i32) -> Event {
        let id = self.current().id;
        let it = self.items.iter_mut().find(|i| i.id == id).unwrap();
        if it.is_action() {
            return Event::None;
        }
        let n = it.max() + 1;
        let old = it.value;
        // Choices wrap around, the volume stops at its ends.
        it.value = if it.id == Id::Volume {
            (it.value + d).clamp(0, 10)
        } else if it.id == Id::Angle {
            // To the next 5 degrees; the keys in flight do the fine steps.
            (if d > 0 { it.value / 5 * 5 + 5 } else { (it.value + 4) / 5 * 5 - 5 }).clamp(0, crate::settings::MAX_ANGLE)
        } else { (it.value + d).rem_euclid(n) };
        if it.value != old { Event::Changed(it.id) } else { Event::None }
    }

    pub fn left(&mut self) -> Event {
        self.step(-1)
    }

    pub fn right(&mut self) -> Event {
        self.step(1)
    }

    /// Enter: an action opens, anything else steps to its next value.
    pub fn enter(&mut self) -> Event {
        if self.current().is_action() { Event::Open(self.current().id) } else { self.step(1) }
    }

    pub fn value(&self, id: Id) -> i32 {
        self.items.iter().find(|i| i.id == id).map_or(0, |i| i.value)
    }

    pub fn set(&mut self, id: Id, value: i32) {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.value = value;
        }
    }

    /// Selects the row holding `id`, switching tab if needed.
    pub fn select(&mut self, id: Id) {
        if let Some(item) = self.items.iter().find(|i| i.id == id) {
            self.tab = item.tab;
            self.note_mode();
            self.sel = self.rows().iter().position(|i| i.id == id).unwrap_or(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        Menu::new(&|id| match id {
            Id::Volume => 8,
            Id::Mode => 1,
            Id::Hud | Id::Sound | Id::Drone(4) => 1,
            _ => 0,
        })
    }

    #[test]
    fn the_big_button_says_what_it_does() {
        let mut m = Menu::new(&|_| 0);
        assert_eq!(m.start(), (Id::Fly, "START FLYING"));
        m.go_tab(TAB_STRIKE);
        assert_eq!(m.start(), (Id::Strike, "START KAMIKAZE"));
        m.set(Id::Strike, 1);
        assert_eq!(m.start(), (Id::Strike, "STOP KAMIKAZE"));
        m.set(Id::Strike, 0);
        m.go_tab(TAB_DRONE);
        assert_eq!(m.start(), (Id::Strike, "START KAMIKAZE")); // picking a drone does not change the mode
        assert_eq!(Menu::new(&|id| (id == Id::Race) as i32).tab, TAB_RACE);
        m.go_tab(TAB_RACE);
        assert_eq!(m.start(), (Id::Race, "START RACE"));
        m.set(Id::Race, 1);
        m.set(Id::Fly, 1);
        assert_eq!(m.start(), (Id::Race, "STOP RACE"));
        m.go_tab(TAB_FLY);
        assert_eq!(m.start(), (Id::Fly, "LAND"));
    }

    #[test]
    fn the_camera_angle_goes_in_fives_and_stops_at_the_ends() {
        let mut m = menu();
        m.select(Id::Angle);
        m.set(Id::Angle, 23);
        m.right();
        assert_eq!(m.current().text(), "25°");
        m.set(Id::Angle, 23);
        m.left();
        assert_eq!(m.value(Id::Angle), 20);
        for _ in 0..20 { m.left(); }
        assert_eq!(m.value(Id::Angle), 0);
        for _ in 0..20 { m.right(); }
        assert_eq!(m.value(Id::Angle), 70);
    }

    #[test]
    fn every_tab_has_rows_and_none_is_too_long() {
        let mut m = menu();
        for t in 0..TABS.len() {
            assert_eq!(m.tab, t);
            let n = m.rows().len();
            assert!((1..=MAX_ROWS).contains(&n), "tab {t} has {n} rows");
            m.tab_by(1);
        }
        assert_eq!(m.tab, 0);
    }

    #[test]
    fn up_and_down_wrap_inside_the_tab() {
        let mut m = menu();
        let n = m.rows().len();
        m.up();
        assert_eq!(m.sel, n - 1);
        assert_eq!(m.current().id, Id::ClearStart);
        m.down();
        assert_eq!(m.current().id, Id::Fly);
    }

    #[test]
    fn q_and_e_switch_tabs_and_wrap() {
        let mut m = menu();
        m.down();
        m.tab_by(1);
        assert_eq!((m.tab, m.sel), (TAB_RACE, 0)); // the selection starts at the top of a new tab
        assert_eq!(m.current().id, Id::Race);
        m.tab_by(2);
        assert_eq!(m.current().id, Id::Drone(4)); // opens on the drone in use
        m.tab_by(-3);
        m.tab_by(-1);
        assert_eq!(m.tab, TAB_SETUP); // wrapped back past the first tab
        assert_eq!(m.current().id, Id::Radio);
        m.tab_by(1);
        assert_eq!(m.tab, 0);
    }

    #[test]
    fn select_finds_a_row_in_any_tab() {
        let mut m = menu();
        m.select(Id::Volume);
        assert_eq!((m.tab, m.current().id), (TAB_OPTIONS, Id::Volume));
        m.select(Id::Mode);
        assert_eq!((m.tab, m.sel), (0, 1));
    }

    #[test]
    fn choices_wrap_and_report_changes() {
        let mut m = menu();
        m.select(Id::Mode);
        assert_eq!(m.current().text(), "Acro");
        assert_eq!(m.right(), Event::Changed(Id::Mode));
        assert_eq!(m.current().text(), "Angle");
        m.right();
        m.right();
        assert_eq!(m.current().text(), "Radio"); // wrapped past Horizon
        assert_eq!(m.left(), Event::Changed(Id::Mode));
        assert_eq!(m.current().text(), "Horizon");
        assert_eq!(m.value(Id::Mode), 3); // Horizon
    }

    #[test]
    fn volume_stops_at_the_ends() {
        let mut m = menu();
        m.select(Id::Volume);
        assert_eq!(m.current().kind(), Kind::Slider);
        assert_eq!(m.current().text(), "80 %");
        m.right();
        m.right();
        assert_eq!(m.right(), Event::None);
        assert_eq!(m.current().text(), "100 %");
        for _ in 0..12 {
            m.left();
        }
        assert_eq!(m.current().text(), "0 %");
    }

    #[test]
    fn enter_toggles_or_opens() {
        let mut m = menu();
        m.select(Id::Hud);
        assert_eq!(m.current().kind(), Kind::Toggle);
        assert_eq!(m.current().text(), "On");
        assert_eq!(m.enter(), Event::Changed(Id::Hud));
        assert_eq!(m.current().text(), "Off");
        m.select(Id::Radio);
        assert_eq!(m.enter(), Event::Open(Id::Radio));
        assert_eq!(m.right(), Event::None); // an action has no value to step
        m.select(Id::SaveHere);
        assert_eq!(m.enter(), Event::Open(Id::SaveHere));
    }

    #[test]
    fn drones_are_previewed_under_the_cursor_and_picked_with_enter() {
        let mut m = menu();
        assert_eq!(m.shown_drone(), 4);
        m.select(Id::Drone(0));
        assert!(m.shows_drone());
        assert_eq!((m.shown_drone(), m.current().text().as_str()), (0, "Choose"));
        assert_eq!(m.right(), Event::None);
        assert_eq!(m.enter(), Event::Open(Id::Drone(0)));
        m.pick_drone(0);
        assert_eq!(m.current().text(), "In use");
        assert_eq!((m.value(Id::Drone(0)), m.value(Id::Drone(4))), (1, 0));
        m.select(Id::Camera);
        assert!(!m.shows_drone());
        assert_eq!(m.shown_drone(), 0);
    }

    #[test]
    fn the_first_row_takes_off_and_lands() {
        let mut m = menu();
        assert_eq!((m.current().id, m.current().text().as_str()), (Id::Fly, "Take off"));
        assert_eq!(m.enter(), Event::Open(Id::Fly));
        m.set(Id::Fly, 1);
        assert_eq!(m.current().text(), "Land");
    }

    #[test]
    fn every_item_has_a_hint_that_is_not_empty() {
        assert!(menu().items.iter().all(|i| !i.hint().is_empty() && !i.text().is_empty()));
    }
}
