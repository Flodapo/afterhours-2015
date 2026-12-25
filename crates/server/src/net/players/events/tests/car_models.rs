// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An accepted start and its opponents' car models (`super::opponents`):
//! the race begins once the client has every car it creates.
use super::*;
use crate::vehicle_content::{
    models::{Claim, Models},
    registrations::Registry,
    tests::{model_bundle, model_definition},
};
use nfs_world::{content::Message as Content, replication::Initial};
use opponents::PATIENCE_MS;

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/traffic/computer-drivers-car-models.feature"
));

/// The driver at an event's start, and a client that loads a car model only
/// when the test says so.
struct Start {
    h: Harness,
    loaded: BTreeSet<u16>,
    now: u64,
    /// Bundles asked for since the last look.
    asked: Vec<String>,
    /// A frame that needs a model the client lacks was sent.
    blocked: bool,
}

impl Start {
    /// See [`ai::harness_cars`]. The client has everything of the startup.
    fn new(cars: &[u8], places: &[&[usize]]) -> Self {
        let mut h = ai::harness_cars(cars, places, fixture::ai_content);
        h.listener.models = Models::new(h.listener.population.as_ref().unwrap().registrations());
        let mut start = Self {
            h,
            loaded: BTreeSet::new(),
            now: 1_000,
            asked: Vec::new(),
            blocked: false,
        };
        start.load_everything();
        start
    }
    fn registry(&self) -> &Registry {
        self.h.listener.population.as_ref().unwrap().registrations()
    }
    fn level(&self, model: u8) -> Option<u16> {
        self.registry().registered(&model_bundle(model)).unwrap()
    }
    fn load(&mut self, model: u8) {
        let level = self.level(model).expect("the server asked for it");
        self.loaded.insert(level);
    }
    fn load_everything(&mut self) {
        self.loaded = (1..=self.registry().level_count() as u16).collect();
    }
    /// Bring the session's models to `claim`'s limit, with `models` first.
    fn use_up_models(&mut self, models: &[u8], claim: Claim) {
        let population = self.h.listener.population.as_mut().unwrap();
        let before = population.registrations().clone();
        let mut registry = before.clone();
        for &model in models {
            registry.prepare(&[&model_bundle(model)]).unwrap();
        }
        let mut other = 0;
        while self.h.listener.models.added(&registry) < claim.limit() {
            other += 1;
            registry.prepare(&[&format!("used/{other}")]).unwrap();
        }
        population.update_registrations(&before, registry).unwrap();
    }
    fn run(&mut self, inputs: Vec<Input>) {
        self.now += 50;
        self.h.listener.take_levels(&self.loaded, self.now);
        let sent = self.h.run(self.now, inputs);
        for message in self.h.listener.pending_content.drain(..) {
            if let Content::Names(names) = message {
                self.asked.extend(
                    names
                        .entries
                        .into_iter()
                        .map(|(_, name)| String::from_utf8(name).unwrap()),
                );
            }
        }
        // The session holds a frame, and every later one, for the level of a
        // scene it creates (`nfs_world::session`, `missing_scene_level`).
        self.blocked |= sent
            .sections
            .iter()
            .chain(sent.entries.iter().map(|entry| &entry.0))
            .flat_map(|section| &section.records)
            .any(|record| {
                matches!(&record.initial, Some(Initial::SubLevel { prefix, .. })
                    if prefix.level_id != 0 && !self.loaded.contains(&prefix.level_id))
            });
    }
    /// Drive into the start area and accept.
    fn accept(&mut self) {
        let crossing = self.h.start_crossing(2);
        self.run(vec![crossing]);
        self.press();
    }
    fn press(&mut self) {
        let areas = &self.h.listener.event_state.entries[&self.h.participant].areas;
        let prompt = areas[&self.h.content.record_id()].area[1];
        self.run(vec![logic(START, prompt)]);
    }
    fn waiting(&self) -> bool {
        !self.h.listener.event_state.starting.is_empty()
    }
    fn racing(&self) -> bool {
        self.h
            .listener
            .event_state
            .entries
            .get(&self.h.participant)
            .is_some_and(|entry| entry.race.is_some())
    }
    /// The opponents in grid order: the name each shows and its car's model.
    fn grid(&self) -> Vec<(String, u8)> {
        let grid = self.h.race().ai.as_ref().unwrap();
        grid.racers
            .members
            .iter()
            .map(|member| {
                let shown = self.h.world().get(member.ids.participant).unwrap();
                let Initial::Participant(racer) = &shown.initial else {
                    panic!("an opponent's participant");
                };
                let model = (0..=9)
                    .find(|&model| model_definition(model) == member.vehicle)
                    .unwrap();
                (
                    String::from_utf8(racer.identity.name.clone()).unwrap(),
                    model,
                )
            })
            .collect()
    }
}

fn racer(persona: usize, model: u8) -> (String, u8) {
    (format!("ID_SYNTHETIC_RACER_{persona}"), model)
}

// Executes: AI-CAR-LOAD-004
// Spec: AI-CAR-LOAD-004
#[test]
fn executes_ai_car_load_004() {
    crate::feature_steps::run(
        FEATURE,
        "AI-CAR-LOAD-004",
        || Start::new(&[1, 2], &[&[0, 1], &[0, 1]]),
        |start, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "the driver accepts a race and the game has not loaded its opponents' car models",
                ) => {
                    assert_eq!((start.level(1), start.level(2)), (None, None));
                    start.accept();
                }
                ("When", "the server prepares the race") => {
                    start.run(vec![]);
                }
                ("Then", "it asks the game for the models and the driver stays in free roam") => {
                    assert_eq!(start.asked, [model_bundle(1), model_bundle(2)]);
                    assert!(start.waiting() && !start.racing() && !start.blocked);
                    // One of two is not enough.
                    start.load(1);
                    start.run(vec![]);
                    assert!(start.waiting() && !start.racing() && !start.blocked);
                }
                ("When", "the game reports the models loaded") => {
                    start.load(2);
                    start.run(vec![]);
                }
                ("Then", "the race starts with every opponent in its own car") => {
                    assert!(start.racing() && !start.waiting() && !start.blocked);
                    assert_eq!(start.grid(), [racer(0, 1), racer(1, 2)]);
                    assert_eq!(start.asked.len(), 2, "asked once each");
                }
                _ => return false,
            }
            true
        },
    );
}

// Executes: AI-CAR-LOAD-005
// Spec: AI-CAR-LOAD-005
#[test]
fn executes_ai_car_load_005() {
    crate::feature_steps::run(
        FEATURE,
        "AI-CAR-LOAD-005",
        || Start::new(&[1, 2], &[&[0, 1], &[0, 1]]),
        |start, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "the driver accepted a race and one opponent's car model has not arrived in the time a start waits",
                ) => {
                    start.accept();
                    let accepted = start.now;
                    while start.now <= accepted + PATIENCE_MS {
                        start.run(vec![]);
                    }
                    assert!(start.waiting() && !start.racing() && !start.blocked);
                }
                ("When", "another car model is loaded") => {
                    start.load(1);
                    start.run(vec![]);
                }
                (
                    "Then",
                    "the race starts and that opponent drives a loaded car under its own name",
                ) => {
                    assert!(start.racing() && !start.blocked);
                    assert_eq!(start.grid(), [racer(0, 1), racer(1, 1)]);
                }
                _ => return false,
            }
            true
        },
    );
}

// Executes: AI-CAR-LOAD-006
// Spec: AI-CAR-LOAD-006
#[test]
fn executes_ai_car_load_006() {
    crate::feature_steps::run(
        FEATURE,
        "AI-CAR-LOAD-006",
        || Start::new(&[1, 2, 3, 4], &[&[0, 1, 2, 3], &[0, 1, 2, 3]]),
        |start, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "the session has asked the game for as many car models as race opponents may use",
                ) => {
                    start.use_up_models(&[3, 4], Claim::Opponent);
                    start.load_everything();
                }
                (
                    "When",
                    "the driver accepts a race with eligible racers whose cars are loaded",
                ) => start.accept(),
                ("Then", "the race starts at once with those racers in their own cars") => {
                    assert!(start.racing() && !start.waiting() && !start.blocked);
                    assert_eq!(start.grid(), [racer(2, 3), racer(3, 4)]);
                }
                ("Then", "the server asks the game for no further model") => {
                    assert!(start.asked.is_empty(), "{:?}", start.asked);
                    assert_eq!((start.level(1), start.level(2)), (None, None));
                }
                _ => return false,
            }
            true
        },
    );
}

// Executes: AI-CAR-LOAD-007
// Spec: AI-CAR-LOAD-007
#[test]
fn executes_ai_car_load_007() {
    crate::feature_steps::run(
        FEATURE,
        "AI-CAR-LOAD-007",
        || Start::new(&[1, 2], &[&[0, 1], &[0, 1]]),
        |start, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "the driver accepted a race that still waits for its opponents' cars",
                ) => {
                    start.accept();
                    assert!(start.waiting());
                }
                ("When", "the driver leaves free roam and the cars arrive afterwards") => {
                    leave_free_roam(start);
                    start.load_everything();
                    start.run(vec![]);
                }
                ("Then", "the race does not start") => {
                    for _ in 0..10 {
                        start.run(vec![]);
                        assert!(!start.waiting() && !start.racing() && !start.blocked);
                    }
                }
                _ => return false,
            }
            true
        },
    );
}

/// The driver's garage return ends its event membership.
fn leave_free_roam(start: &mut Start) {
    let listener = &mut start.h.listener;
    let mut state = listener.event_state.clone();
    let mut players = listener.players.clone();
    let mut suspended = listener.event_suspended.clone();
    listener
        .event_part(
            listener.events.as_deref().unwrap(),
            &mut players,
            &mut state,
            &mut suspended,
            start.h.participant,
            &mut Out::default(),
        )
        .unwrap();
    listener.event_state = state;
    listener.players = players;
    listener.event_suspended = suspended;
}

/// The client sends its accept again while the start area is up.
// Spec: AI-CAR-LOAD-004 (partly: a repeated accept)
#[test]
fn a_repeated_accept_starts_the_race_once() {
    let mut start = Start::new(&[1, 2], &[&[0, 1], &[0, 1]]);
    start.accept();
    let accepted = start.now;
    start.press();
    start.press();
    assert_eq!(start.asked.len(), 2);
    let waiting = &start.h.listener.event_state.starting[&start.h.participant];
    assert!(format!("{waiting:?}").contains(&format!("since_ms: {accepted}")));
    start.load_everything();
    start.run(vec![]);
    assert!(start.racing());
    let mode = start.h.race().game_mode;
    start.run(vec![]);
    assert_eq!(start.h.race().game_mode, mode);
    assert_eq!(start.grid().len(), 2);
}

/// A story race names its rival. When the session has no model left for the
/// rival's car, the race still runs, with the rival in another racer's car.
// Spec: AI-CAR-LOAD-005 (partly: a model the server no longer asks for)
#[test]
fn a_story_rival_without_a_model_drives_another_racers_car() {
    let mut start = Start::new(&[1, 2, 3], &[&[0], &[1, 2]]);
    start.use_up_models(&[2, 3], Claim::Authored);
    start.load_everything();
    start.accept();
    assert!(start.racing() && !start.blocked);
    // The free grid place has racer 1 in its own car; the rival gets the
    // car no other racer of this race drives.
    assert_eq!(start.grid(), [racer(0, 3), racer(1, 2)]);
    assert!(start.asked.is_empty());
}

/// A story rival still gets its own car after ordinary races used their
/// share of the session's models.
// Spec: AI-CAR-LOAD-004 (partly: a story race late in the session)
#[test]
fn a_story_rival_gets_its_own_car_after_ordinary_races_used_their_share() {
    let mut start = Start::new(&[1, 2], &[&[0]]);
    start.use_up_models(&[2], Claim::Opponent);
    start.load_everything();
    start.accept();
    assert_eq!(start.asked, [model_bundle(1)]);
    assert!(start.waiting());
    start.load(1);
    start.run(vec![]);
    assert_eq!(start.grid(), [racer(0, 1)]);
}

/// Late in a session a story race can come up of which the client has no car
/// at all: its racers then drive cars of other events. (Installed: sprint
/// 040's story race has two racers for its two places.)
// Spec: AI-CAR-LOAD-005 (partly: no car of this event is loaded)
#[test]
fn a_race_borrows_loaded_cars_from_other_events() {
    let mut start = Start::new(&[1, 2, 3, 4], &[&[0], &[1]]);
    // The grid's two racers are the only ones of this event. Cars 3 and 4
    // stay among the vehicles so another event can lend them.
    {
        let own = start.h.content.ai().unwrap();
        let mut roster = own.roster().clone();
        roster.personas.truncate(2);
        roster.pacing_skills.truncate(2);
        let trimmed = crate::event_ai::Content::prepared(
            roster,
            own.vehicles().clone(),
            own.presets()[..2].to_vec(),
        )
        .unwrap();
        let content = fixture::ai_content(trimmed);
        start.h.listener.events = Some(Arc::new(content.clone().into()));
        start.h.content = Arc::new(content);
    }
    start.use_up_models(&[3, 4], Claim::Authored);
    start.load_everything();
    // Without another event's racers the start can only wait.
    start.accept();
    assert!(start.waiting() && !start.racing());
    let everyone = ai::harness_cars(&[1, 2, 3, 4], &[&[2], &[3]], |ai| {
        fixture::ai_content_with(ai, |event| {
            event.game_mode_id = "constructed/sprint_other".into();
        })
    });
    let catalog = event_logic::catalog::Catalog::from(start.h.content.as_ref().clone())
        .and(everyone.content.as_ref().clone());
    start.h.listener.events = Some(Arc::new(catalog));
    start.run(vec![]);
    assert!(start.racing() && !start.waiting());
    let grid = start.grid();
    assert_eq!(grid.len(), 2);
    assert!(
        grid.iter().all(|(_, car)| *car == 3 || *car == 4),
        "{grid:?}"
    );
}

/// OBSERVED 2026-12-15 (circuit 005) and 2026-12-25: the client never loaded
/// the model. The server may then send nothing that needs it, however long
/// the driver waits, and the driver can still walk away or try again.
// Spec: AI-CAR-LOAD-005 (partly: no car at all)
#[test]
fn a_race_without_a_single_loaded_car_never_blocks_the_world() {
    let mut start = Start::new(&[1, 2], &[&[0, 1], &[0, 1]]);
    start.accept();
    for _ in 0..1_200 {
        start.run(vec![]);
        assert!(!start.racing() && !start.blocked);
    }
    assert!(start.waiting());
    assert_eq!(start.asked.len(), 2);
    start.load_everything();
    start.run(vec![]);
    assert_eq!(start.grid(), [racer(0, 1), racer(1, 2)]);
}

/// Every place of the largest installed grid (11) gets a racer when only a
/// few cars are loaded; the cars repeat only once each has been used.
// Spec: AI-CAR-LOAD-006 (partly: more places than loaded cars)
#[test]
fn a_grid_larger_than_the_loaded_cars_shares_them_evenly() {
    let cars: Vec<u8> = (1..=9).chain(1..=2).collect();
    let everyone: Vec<usize> = (0..cars.len()).collect();
    let places = vec![everyone.as_slice(); 11];
    let mut start = Start::new(&cars, &places);
    // Eleven places and eleven racers: each of them is written for the race.
    start.use_up_models(&[4, 5, 6], Claim::Authored);
    start.load_everything();
    start.accept();
    assert!(start.racing() && !start.blocked && start.asked.is_empty());
    let grid = start.grid();
    let names: BTreeSet<_> = grid.iter().map(|(name, _)| name).collect();
    assert_eq!((grid.len(), names.len()), (11, 11), "eleven racers");
    let count = |model| grid.iter().filter(|(_, car)| *car == model).count();
    let used = [count(4), count(5), count(6)];
    assert_eq!(used.iter().sum::<usize>(), 11, "only loaded cars: {grid:?}");
    assert!(
        used.iter().max().unwrap() - used.iter().min().unwrap() <= 1,
        "{used:?}"
    );
}

/// The whole installed career in one sitting, played back to back: every
/// event finds a loaded car for each of its racers, and the session never
/// asks the client for more models than it is known to load.
// Spec: AI-CAR-LOAD-006 (partly: the racers and cars of every installed event; no race is driven)
#[test]
fn every_installed_event_has_loaded_cars_in_one_session() {
    use crate::{event_logic::request, vehicle_content::models::SAFE_MODELS};
    let Some(mut installed) = crate::event_logic::installed_tests::installed() else {
        return;
    };
    let everything = {
        let mut contents = Vec::new();
        for mode in request::PLAYABLE_MODES {
            let ids = installed.family(mode);
            let prepared = installed.prepare(&ids.iter().map(String::as_str).collect::<Vec<_>>());
            contents.extend(prepared.contents().cloned());
        }
        event_logic::catalog::Catalog::new(contents, &installed.roster).unwrap()
    };
    let startup = Registry::default()
        .prepare(&["constructed/gameplay"])
        .unwrap();
    let mut listener = PlayerListener::new(100);
    listener.events = Some(Arc::new(everything));
    listener.population = Some(Population::new(&startup.messages).unwrap());
    let registry = |listener: &PlayerListener| -> Registry {
        listener
            .population
            .as_ref()
            .unwrap()
            .registrations()
            .clone()
    };
    listener.models = Models::new(&registry(&listener));
    let load = |listener: &mut PlayerListener| {
        let levels = (1..=registry(listener).level_count() as u16).collect();
        listener.models.report(&levels);
    };
    load(&mut listener);
    let mut state = State::default();
    let (mut events, mut racers, mut borrowed) = (0, 0, 0);
    for mode in request::PLAYABLE_MODES {
        let ids = installed.family(mode);
        let prepared = installed.prepare(&ids.iter().map(String::as_str).collect::<Vec<_>>());
        for content in prepared.contents() {
            let Some(ai) = content.ai() else { continue };
            let id = &content.event().game_mode_id;
            let mut out = Out::default();
            let chosen = listener
                .choose_opponents(content, &mut state, &mut out)
                .unwrap();
            assert_eq!(chosen.len(), ai.roster().spawns.len(), "{id}");
            if let Some(next) = out.registrations.take() {
                let before = registry(&listener);
                let population = listener.population.as_mut().unwrap();
                population.update_registrations(&before, next).unwrap();
            }
            load(&mut listener);
            let stand_ins = listener
                .opponent_cars(content, &chosen, 0, &Out::default())
                .unwrap()
                .unwrap_or_else(|| panic!("{id} waits although every car asked for is loaded"));
            let registry = registry(&listener);
            for selection in &chosen {
                let persona = match stand_ins.get(&selection.car_key) {
                    Some(stand_in) => &stand_in.provider,
                    None => &ai.roster().personas[selection.persona],
                };
                let bundle = ai.bundle(persona).unwrap();
                assert!(listener.models.ready(&registry, bundle).unwrap(), "{id}");
            }
            assert!(listener.models.added(&registry) <= SAFE_MODELS, "{id}");
            events += 1;
            racers += chosen.len();
            borrowed += stand_ins.len();
        }
    }
    eprintln!("{events} events, {racers} racers, {borrowed} in another racer's car");
    assert!(events > 0);
}
