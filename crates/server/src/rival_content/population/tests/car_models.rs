// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Roaming rivals and the car models the client has loaded
//! (`crate::vehicle_content::models`).
use super::*;
use crate::vehicle_content::{
    models::{Claim, Models, PATIENCE_MS},
    tests::model_bundle,
};

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/traffic/computer-drivers-car-models.feature"
));

/// One rival's region, the driver in it, and a client that loads a model
/// only when the test says so.
struct Drive {
    rivals: Population,
    world: Players,
    registry: registrations::Registry,
    models: Models,
    loaded: BTreeSet<u16>,
    now: u64,
    /// What the last tick published.
    changes: Changes,
}

impl Drive {
    /// The region's personas drive the constructed models `cars`; none of
    /// them is registered at the start.
    fn new(cars: &[u8]) -> Self {
        let (rivals, world, mut registry, _) = fixture_cars(1, false, cars);
        // The one bundle all cars take their wheels from. The driver's own
        // car has brought it before any rival is near.
        registry.prepare(&["wheel/test"]).unwrap();
        let mut drive = Self {
            rivals,
            world,
            models: Models::new(&registry),
            registry,
            loaded: BTreeSet::new(),
            now: 0,
            changes: Changes::default(),
        };
        drive.load_everything();
        drive
    }
    fn load_everything(&mut self) {
        self.loaded = (1..=self.registry.level_count() as u16).collect();
    }
    /// Use the session's models up to what a rival may ask for, with
    /// `bundle` among them.
    fn use_up_models(&mut self, bundle: &str) {
        self.registry.prepare(&[bundle]).unwrap();
        let mut other = 0;
        while self.models.added(&self.registry) < Claim::Roaming.limit() {
            other += 1;
            self.registry.prepare(&[&format!("used/{other}")]).unwrap();
        }
    }
    fn tick_with(&mut self, focus: &[Focus]) {
        self.models.report(&self.loaded);
        self.rivals.set_models(self.models.clone());
        self.changes = self
            .rivals
            .advance(
                &mut self.world,
                &mut self.registry,
                1,
                100,
                input(self.now, focus),
            )
            .unwrap();
        self.now += COHORT_TICK_MS;
    }
    fn tick(&mut self) {
        self.tick_with(&[focus()]);
    }
    /// Records of the last tick that a client without the model has to wait
    /// for: a bundle's scene, or a car in it.
    fn needs_a_model(&self) -> bool {
        self.changes.records.iter().any(|record| {
            matches!(
                record.initial,
                Some(Initial::SubLevel { .. } | Initial::Vehicle { .. })
            )
        })
    }
    /// The bundles the last tick asked the client for.
    fn asked(&self) -> Vec<String> {
        self.changes
            .messages
            .iter()
            .filter_map(|message| match message {
                Message::Names(names) => Some(&names.entries),
                _ => None,
            })
            .flatten()
            .map(|(_, name)| String::from_utf8(name.clone()).unwrap())
            .collect()
    }
    /// The model of the car the last tick created, by its bundle's scene.
    fn appeared_in(&self) -> Option<u8> {
        let car = self.changes.spawned?.vehicle;
        let Initial::Vehicle { prefix, .. } = &self.world.objects().get(car).unwrap().initial
        else {
            panic!("a rival's car");
        };
        let scene = prefix.parent.as_ref().unwrap().reference;
        (0..=9).find(|&model| {
            let key = name_key(model_bundle(model).as_bytes()).unwrap();
            self.world.objects().scene(key) == scene
        })
    }
}

// Executes: AI-CAR-LOAD-001
// Spec: AI-CAR-LOAD-001
#[test]
fn executes_ai_car_load_001() {
    crate::feature_steps::run(
        FEATURE,
        "AI-CAR-LOAD-001",
        || Drive::new(&[1]),
        |drive, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "a rival is due near the driver and the game has not loaded its car model",
                ) => {
                    let level = drive.registry.registered(&model_bundle(1)).unwrap();
                    assert_eq!(level, None);
                }
                ("When", "the server prepares that rival") => drive.tick(),
                ("Then", "it asks the game for the model and sends nothing that needs it") => {
                    assert_eq!(drive.asked(), [model_bundle(1)]);
                    assert!(!drive.needs_a_model());
                    // The wait asks once and holds back nothing else: the
                    // rival itself is in the world for the map.
                    assert!(drive.changes.activated.is_some());
                    for _ in 0..5 {
                        drive.tick();
                        assert_eq!(drive.appeared_in(), None);
                        assert!(!drive.needs_a_model() && drive.changes.messages.is_empty());
                    }
                }
                ("When", "the game reports the model loaded") => {
                    drive.load_everything();
                    drive.tick();
                }
                ("Then", "the rival appears in its own car") => {
                    assert_eq!(drive.appeared_in(), Some(1));
                    assert!(drive.changes.messages.is_empty());
                }
                _ => return false,
            }
            true
        },
    );
}

// Executes: AI-CAR-LOAD-002
// Spec: AI-CAR-LOAD-002
#[test]
fn executes_ai_car_load_002() {
    crate::feature_steps::run(
        FEATURE,
        "AI-CAR-LOAD-002",
        || Drive::new(&[1, 2]),
        |drive, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "the session has asked the game for as many car models as rivals may use",
                ) => {
                    drive.use_up_models(&model_bundle(2));
                    drive.load_everything();
                }
                ("When", "a rival with another car model is due near the driver") => drive.tick(),
                ("Then", "it appears in a car model the game has already loaded") => {
                    assert_eq!(drive.appeared_in(), Some(2));
                }
                ("Then", "the server asks the game for no further model") => {
                    assert!(drive.changes.messages.is_empty());
                    let own = drive.registry.registered(&model_bundle(1)).unwrap();
                    assert_eq!(own, None, "its own model stays unasked");
                }
                _ => return false,
            }
            true
        },
    );
}

/// OBSERVED 2026-12-25: the client never reported a roaming rival's model.
// Spec: AI-CAR-LOAD-001 (partly: the wait ends with a car the game has)
#[test]
fn a_rival_whose_model_never_arrives_takes_a_loaded_car_in_the_end() {
    let mut drive = Drive::new(&[1, 2]);
    drive.registry.prepare(&[&model_bundle(2)]).unwrap();
    drive.load_everything();
    drive.tick();
    assert_eq!(drive.asked(), [model_bundle(1)]);
    while drive.now < PATIENCE_MS {
        assert_eq!(drive.appeared_in(), None);
        drive.tick();
    }
    drive.tick();
    assert_eq!(drive.appeared_in(), Some(2));
}

// Spec: AI-CAR-LOAD-001 (partly: with no loaded car at all)
#[test]
fn a_rival_does_not_appear_while_the_client_has_no_car_for_it() {
    let mut drive = Drive::new(&[1, 2]);
    for _ in 0..200 {
        drive.tick();
        assert_eq!(drive.appeared_in(), None);
        assert!(!drive.needs_a_model());
    }
    assert!(drive.now > 4 * PATIENCE_MS);
    drive.load_everything();
    drive.tick();
    assert_eq!(
        drive.appeared_in(),
        Some(1),
        "its own, now that it is there"
    );
}

/// The driver recognises a rival by its car, so a stand-in stays.
// Spec: AI-CAR-LOAD-002 (partly: the same rival met again)
#[test]
fn a_rival_met_again_drives_the_same_car() {
    let mut drive = Drive::new(&[1, 2]);
    drive.use_up_models(&model_bundle(2));
    drive.load_everything();
    drive.tick();
    assert_eq!(drive.appeared_in(), Some(2));
    // The driver leaves the hand-over range and comes back; by then the
    // rival's own model happens to be there.
    let away = Focus {
        id: 1,
        position: [0., 1., -HANDOVER_OUT - 100.],
    };
    drive.tick_with(std::slice::from_ref(&away));
    assert!(!drive.changes.deleted.is_empty(), "the car is taken back");
    drive.registry.prepare(&[&model_bundle(1)]).unwrap();
    drive.load_everything();
    for _ in 0..3 {
        drive.tick();
        if drive.changes.spawned.is_some() {
            break;
        }
    }
    assert_eq!(drive.appeared_in(), Some(2));
}
