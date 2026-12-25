// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jump to Garage (`super::super::jump`), from the client's own frames to the
//! customization screen. Every entry also passes the session's reference
//! checks, as for the zone return.
use super::*;
use crate::net::players::returning::jump::{COMPLETION_DELAY_MS, READY_DELAY_MS, STAGING_DELAY_MS};
use crate::{garage_logic::GarageLogic, net::players::test_wire};
use nfs_world::logic::{EntityRef, Message as Logic};
use std::sync::Arc;

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/garage/jump-to-garage.feature"
));

/// The constructed presentation's logic that reports the return signal, and
/// the signal's event.
const ALIVE: u16 = 277;
const SIGNAL: u32 = 33;
/// Its driving logic, and the logic only an entry cinematic shows.
const DRIVING: u16 = 288;
const CINEMATIC: u16 = 319;
/// World ms of one server tick.
const TICK_MS: u64 = 50;

/// The return's batches in the installed shape: the first drops the driving
/// logic and shows the cinematic's, the second replaces that with the
/// loading presentation.
fn presentation() -> Arc<GarageLogic> {
    let mut v = crate::garage_logic::tests::presentation_json();
    let event =
        |event: u32| serde_json::json!({"target":{"capture_id":ALIVE},"entity":1,"event":event});
    let batch = |entities: Vec<serde_json::Value>, delete: Vec<u16>, ordinal: u32| {
        serde_json::json!({"scene_updates":[], "entities":entities,
            "delete_capture_ids":delete, "events":[event(ordinal)]})
    };
    let spawned = v["spawn"]["entities"].clone();
    let cinematic = v["entry"]["entities"][0].clone();
    assert_eq!(cinematic["capture_id"], CINEMATIC);
    assert_eq!(spawned[2]["capture_id"], DRIVING);
    v["exit"]["delete_capture_ids"] = serde_json::json!([CINEMATIC]);
    v["return_requested"] =
        serde_json::json!({"scene_updates":[], "entities":[], "events":[event(18)]});
    v["return_confirmation"] = serde_json::json!({"capture_id":ALIVE, "entity":1, "event":SIGNAL});
    v["returning"] = batch(vec![spawned[3].clone(), cinematic], vec![DRIVING], 19);
    v["returned"] = batch(vec![spawned[2].clone()], vec![CINEMATIC], 20);
    Arc::new(GarageLogic::from_json(&v).unwrap())
}

/// A driver with a garage car, their client's frames and the server's ticks.
struct Drive {
    listener: PlayerListener,
    /// The world as the client last received it.
    known: Players,
    participant: u16,
    /// The startup scene, whose components are the participant's states.
    scene: u16,
    /// The car on the road.
    car: u16,
    frames: u16,
    /// Every entry sent since [`Drive::look`].
    sent: Vec<Entry>,
}

impl Drive {
    /// In the customization screen.
    fn new() -> Self {
        let Garage {
            mut players,
            population,
            content,
            inventory,
            persona,
            participant,
            scene,
            lifecycle,
            sequences,
            returns,
            roles,
            spawn_points,
        } = garage();
        let gameplay =
            sublevel::Content::new(vec![(101, sublevel::gameplay::profile().unwrap())]).unwrap();
        let creation = sublevel::ordinary::creation(
            74,
            101,
            None,
            Serial::new(0).unwrap(),
            &sublevel::ordinary::unpopulated(gameplay.profile(101).unwrap()).unwrap(),
            &gameplay,
        )
        .unwrap();
        players
            .create_scenes(&[74], vec![creation], &gameplay)
            .unwrap();
        let logic = presentation();
        let mut live = BTreeMap::new();
        for which in [Which::Spawn, Which::Entry] {
            logic
                .produce(which, &mut players, participant, &mut live)
                .unwrap();
        }
        let mut listener = PlayerListener::new(persona);
        // The first garage load ran up to its fallback.
        listener.world_ms = nfs_world::sequences::FALLBACK_MS;
        listener.players = players;
        listener.population = Some(population);
        listener.inventory = Some(inventory);
        listener.vehicles = Some(Arc::new(content));
        listener.participants = lifecycle;
        listener.sequences = Some(sequences);
        listener.returns = Some(returns);
        listener.roles = Some(roles);
        listener.spawn_points = spawn_points;
        listener.logic = Some(logic);
        listener.logic_ghosts = BTreeMap::from([(participant, live)]);
        Self {
            known: listener.players.clone(),
            listener,
            participant,
            scene,
            car: 0,
            frames: 0,
            sent: Vec::new(),
        }
    }

    /// Take the garage car out, up to free roam.
    fn drive_out(&mut self) {
        let (participant, scene) = (self.participant, self.scene);
        let l = &mut self.listener;
        let states = |l: &mut PlayerListener, selector, method| {
            l.participants
                .receive(request(scene, participant, selector, method).span(), |_| {
                    true
                })
                .unwrap();
        };
        states(l, 96, 0);
        l.participants.take_exited();
        let content = l.vehicles.clone().unwrap();
        self.car = l
            .population
            .as_mut()
            .unwrap()
            .spawn_world(
                &mut l.players,
                crate::vehicle_content::population::Owner {
                    connection: HOST_SELECTOR as u8,
                    persona: l.persona,
                    participant,
                },
                l.inventory.as_ref().unwrap(),
                &content.vehicles,
                &content.layout,
            )
            .unwrap()
            .records[0]
            .id;
        l.players
            .bind_player_vehicle(HOST_SELECTOR as u8, l.persona, participant, Some(self.car))
            .unwrap();
        let token = l.spawn_points.next_value(participant);
        l.spawn_points.assign(participant, token).unwrap();
        l.spawn_points
            .set_presentation_ready(participant, true)
            .unwrap();
        l.world_cars = BTreeMap::from([(self.car, (participant, true))]);
        let logic = l.logic.clone().unwrap();
        for which in [Which::Exit, Which::Arrive, Which::Arrived] {
            logic
                .produce(
                    which,
                    &mut l.players,
                    participant,
                    l.logic_ghosts.get_mut(&participant).unwrap(),
                )
                .unwrap();
        }
        states(l, 76, 3);
        states(l, 80, 0);
        l.participants.take_arriving();
        l.participants.arrived(participant);
        assert_eq!(l.participants.stage(participant), Some(Stage::FreeRoam));
        self.known = self.listener.players.clone();
    }

    fn stage(&self) -> Option<Stage> {
        self.listener.participants.stage(self.participant)
    }

    fn frame(&mut self, index: u8, body: BitSpan<'_>) {
        let sequence = self.frames;
        self.frames += 1;
        let wire = frame::Builder::new()
            .messages(
                None,
                vec![frame::Group {
                    channel: 0,
                    sequence: Some(sequence as u8),
                    messages: vec![frame::Message::Opaque { index, body }],
                }],
            )
            .build()
            .unwrap();
        assert!(self.listener.frame(Queued {
            advertised: None,
            frame: sequence,
            data: wire.span(),
        }));
    }

    /// What the client sends when the driver picks the garage.
    fn signal(&mut self) {
        let body = Logic::Reached {
            event: SIGNAL,
            player: 0,
            target: EntityRef {
                ghost: self.listener.logic_ghosts[&self.participant][&ALIVE],
                entity: 1,
            },
        }
        .encode()
        .unwrap();
        self.frame(82, body.span());
        let unsupported = self
            .listener
            .observation(0, 0, 0, false)
            .health
            .unsupported_operations;
        assert_eq!(unsupported, 0, "the server knows the message");
    }

    /// Run the server for `ms`, tick by tick, and send what it queues.
    fn run(&mut self, ms: u64) {
        for _ in 0..ms.div_ceil(TICK_MS) {
            self.tick(TICK_MS);
        }
    }

    fn tick(&mut self, ms: u64) {
        let now = self.listener.world_ms + ms;
        self.listener.advance_sequences(now).unwrap();
        self.send();
    }

    fn send(&mut self) {
        let owner = crate::vehicle_content::population::Owner {
            connection: HOST_SELECTOR as u8,
            persona: self.listener.persona,
            participant: self.participant,
        };
        // A session that knows what the client knows refuses a frame that
        // names anything else.
        let mut host = transport_with_snapshot(&self.known);
        while let Some((section, calls)) = self.listener.outbound.entries.pop_front() {
            assert!(
                nfs_world::session::replication_frame(&section, &calls, 0)
                    .is_ok_and(|wire| wire.len() <= nfs_world::application::OUTBOUND_FRAME_BITS)
            );
            host.queue_replication_after(section.clone(), calls.clone())
                .unwrap();
            for call in &calls {
                // The client reports each announced car as loaded.
                if let HostRpc::Vehicle(binding) = call {
                    self.listener
                        .population
                        .as_mut()
                        .unwrap()
                        .acknowledge(&self.listener.players, owner, binding.expected())
                        .unwrap();
                }
            }
            self.sent.push((section, calls));
        }
        test_wire::flush(&mut self.listener, &mut host).unwrap();
        self.known = self.listener.players.clone();
    }

    /// What was sent since the last look.
    fn look(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.sent)
    }

    /// The client finishes the loading screen and reports it.
    fn finish_loading(&mut self) {
        assert_eq!(self.stage(), Some(Stage::LoadingGarage));
        let sequence = self
            .listener
            .sequences
            .as_ref()
            .unwrap()
            .ghost(self.participant)
            .unwrap();
        assert!(self.listener.players.objects().get(sequence).is_some());
        // No streaming gate in this content: the host stops the sequence on
        // its fallback.
        self.tick(nfs_world::sequences::FALLBACK_MS);
        let body = Completed {
            sequence,
            participant: self.participant,
        }
        .encode()
        .unwrap();
        self.frame(47, body.span());
        self.send();
    }

    /// The garage's car, the inventory's occupied slot (the constructed
    /// garage parks it in slot 2, as the return fixture does).
    fn garage_car(&self) -> Option<u16> {
        let inventory = self.listener.inventory.as_ref().unwrap();
        let item = inventory.slots.values().into_iter().flatten().next()?;
        self.listener.players.owned_vehicle(
            HOST_SELECTOR as u8,
            self.listener.persona,
            self.participant,
            item,
        )
    }

    fn on_the_road(&self) -> bool {
        self.stage() == Some(Stage::FreeRoam)
            && self.listener.world_cars.contains_key(&self.car)
            && self.listener.players.objects().get(self.car).is_some()
    }
}

/// The participant's state components the calls of `sent` address, each once
/// per run of calls.
fn states(sent: &[Entry], scene: u16) -> Vec<u16> {
    let mut states: Vec<u16> = sent
        .iter()
        .flat_map(|(_, calls)| calls)
        .filter_map(|call| match call {
            HostRpc::Participant(n) if n.endpoint.scene == scene => Some(n.endpoint.selector),
            _ => None,
        })
        .collect();
    states.dedup();
    states
}

// Executes: GAR-JUMP-001
// Spec: GAR-JUMP-001
#[test]
fn executes_gar_jump_001() {
    test_wire::with_native_padding(|| {
        crate::feature_steps::run(
            FEATURE,
            "GAR-JUMP-001",
            Drive::new,
            |drive, keyword, step| {
                match (keyword, step) {
                    (
                        "Given",
                        "the driver is in free roam with their car, outside the garage zone",
                    ) => {
                        drive.drive_out();
                        assert!(drive.on_the_road());
                    }
                    (
                        "When",
                        "the client reports the garage return signal with no return pending",
                    ) => {
                        assert!(drive.listener.pending_returns.is_empty());
                        drive.signal();
                    }
                    ("Then", "the server begins the garage entry with the waiting sequence") => {
                        let live =
                            |drive: &Drive| drive.listener.logic_ghosts[&drive.participant].clone();
                        let driving = live(drive)[&DRIVING];
                        drive.run(STAGING_DELAY_MS - TICK_MS);
                        assert!(drive.look().is_empty() && drive.on_the_road());
                        // The garage car and the loading presentation take the
                        // place of the driving logic; the cinematic's never shows.
                        drive.run(TICK_MS);
                        let first = drive.look();
                        let deleted: Vec<u16> =
                            first.iter().flat_map(|(s, _)| s.deleted.clone()).collect();
                        assert_eq!(deleted, [driving]);
                        assert!(!live(drive).contains_key(&CINEMATIC));
                        let created = |kind: fn(&replication::Initial) -> bool| {
                            first
                                .iter()
                                .flat_map(|(s, _)| &s.records)
                                .filter(|r| r.initial.as_ref().is_some_and(kind))
                                .count()
                        };
                        assert_eq!(
                            created(|i| matches!(i, replication::Initial::Vehicle { .. })),
                            1
                        );
                        assert!(states(&first, drive.scene).is_empty());
                        assert!(drive.listener.world_cars.contains_key(&drive.car));
                        // The official order of the garage states (mro-easy
                        // 3220.281 to 3220.381 s), then the waiting sequence.
                        drive.run(COMPLETION_DELAY_MS - STAGING_DELAY_MS - TICK_MS);
                        assert!(drive.look().is_empty());
                        drive.run(TICK_MS);
                        let second = drive.look();
                        assert_eq!(
                            states(&second, drive.scene),
                            [1, 61, 63, 65, 73, 67, 68, 70, 60, 94, 89]
                        );
                        let gone: Vec<u16> =
                            second.iter().flat_map(|(s, _)| s.deleted.clone()).collect();
                        assert_eq!(gone, [drive.car], "the car leaves the road");
                        let waiting = drive.listener.sequences.as_ref().unwrap();
                        let waiting = waiting.ghost(drive.participant).unwrap();
                        let (last, _) = second.last().unwrap();
                        assert_eq!(
                            last.records.iter().map(|r| r.id).collect::<Vec<_>>(),
                            [waiting]
                        );
                        assert_eq!(drive.stage(), Some(Stage::LoadingGarage));
                    }
                    (
                        "Then",
                        "the driver reaches the customization screen with the active garage car",
                    ) => {
                        drive.finish_loading();
                        assert_eq!(drive.stage(), Some(Stage::Customization));
                        let car = drive.garage_car().expect("a car in the garage");
                        assert_ne!(car, drive.car);
                        assert!(drive.listener.players.objects().get(car).is_some());
                        assert!(drive.listener.world_cars.is_empty());
                        assert!(!drive.listener.spawn_points.subscribed(drive.participant));
                        assert!(drive.listener.garage_jumps.is_empty());
                    }
                    _ => return false,
                }
                true
            },
        );
    });
}

// Executes: GAR-JUMP-002
// Spec: GAR-JUMP-002
#[test]
fn executes_gar_jump_002() {
    let jump = |drive: &mut Drive| {
        drive.signal();
        drive.run(COMPLETION_DELAY_MS);
        drive.finish_loading();
    };
    test_wire::with_native_padding(|| {
        crate::feature_steps::run(
            FEATURE,
            "GAR-JUMP-002",
            Drive::new,
            |drive, keyword, step| {
                match (keyword, step) {
                    (
                        "Given",
                        "the driver has jumped to the garage and reached the customization screen",
                    ) => {
                        drive.drive_out();
                        jump(drive);
                        assert_eq!(drive.stage(), Some(Stage::Customization));
                    }
                    ("When", "the driver takes the car out and jumps to the garage again") => {
                        let objects = drive.listener.players.objects().len();
                        for _ in 0..3 {
                            drive.drive_out();
                            jump(drive);
                            // A jump leaves nothing behind in the world.
                            assert_eq!(drive.listener.players.objects().len(), objects);
                        }
                    }
                    ("Then", "the driver reaches the customization screen with the same car") => {
                        assert_eq!(drive.stage(), Some(Stage::Customization));
                        assert!(drive.garage_car().is_some());
                    }
                    _ => return false,
                }
                true
            },
        );
    });
}

// Executes: GAR-JUMP-004
// Spec: GAR-JUMP-004
#[test]
fn executes_gar_jump_004() {
    test_wire::with_native_padding(|| {
        crate::feature_steps::run(
            FEATURE,
            "GAR-JUMP-004",
            Drive::new,
            |drive, keyword, step| {
                match (keyword, step) {
                    (
                        "Given",
                        "the driver is in free roam and the server cannot load the garage for them",
                    ) => {
                        drive.drive_out();
                        // Only the jump's second step needs the waiting sequence.
                        drive.listener.sequences = None;
                    }
                    (
                        "When",
                        "the client reports the garage return signal with no return pending",
                    ) => drive.signal(),
                    ("Then", "nothing changes and the driver keeps driving") => {
                        let before = drive.listener.players.clone();
                        let logic = drive.listener.logic_ghosts.clone();
                        drive.run(2 * COMPLETION_DELAY_MS);
                        assert!(drive.look().is_empty() && drive.on_the_road());
                        assert_eq!(
                            drive.listener.players.objects().snapshot(),
                            before.objects().snapshot()
                        );
                        assert_eq!(drive.listener.logic_ghosts, logic);
                        assert!(drive.listener.garage_jumps.is_empty());
                    }
                    _ => return false,
                }
                true
            },
        );
    });
}

/// The client repeats its signal until the driving logic is gone.
// Spec: GAR-JUMP-001 (partly: a repeated signal)
#[test]
fn a_repeated_signal_makes_one_jump() {
    test_wire::with_native_padding(|| {
        let mut drive = Drive::new();
        drive.drive_out();
        for _ in 0..3 {
            drive.signal();
        }
        assert_eq!(drive.listener.garage_jumps.len(), 1);
        drive.run(STAGING_DELAY_MS);
        // Between the steps, and while the garage loads.
        drive.signal();
        drive.run(COMPLETION_DELAY_MS - STAGING_DELAY_MS);
        drive.signal();
        drive.run(1_000);
        assert!(drive.listener.garage_jumps.is_empty());
        let cars = drive
            .look()
            .iter()
            .flat_map(|(section, _)| section.records.clone())
            .filter(|r| matches!(r.initial, Some(replication::Initial::Vehicle { .. })))
            .count();
        assert_eq!(cars, 1, "one garage car");
        drive.finish_loading();
        assert_eq!(drive.stage(), Some(Stage::Customization));
    });
}

/// At the entrance the client first asks for the prompt; the driver's choice
/// then arrives as the same signal, with no return under way.
// Spec: GAR-JUMP-001 (partly: at the garage entrance)
#[test]
fn the_signal_also_enters_the_garage_from_the_entrance_prompt() {
    test_wire::with_native_padding(|| {
        let mut drive = Drive::new();
        drive.drive_out();
        let ask = request(drive.scene, drive.participant, 100, 0);
        drive.frame(47, ask.span());
        assert_eq!(drive.stage(), Some(Stage::ReturnPrompted));
        assert!(drive.listener.pending_returns.is_empty());
        drive.signal();
        drive.run(COMPLETION_DELAY_MS);
        drive.finish_loading();
        assert_eq!(drive.stage(), Some(Stage::Customization));
    });
}

/// A full queue delays each step; neither runs in part.
// Spec: GAR-JUMP-001 (partly: with full queues)
#[test]
fn a_jump_waits_for_room_in_the_queue() {
    test_wire::with_native_padding(|| {
        let mut drive = Drive::new();
        drive.drive_out();
        drive.signal();
        let fill = |drive: &mut Drive| {
            while drive.listener.outbound.entries.len() < MAX_PENDING {
                drive
                    .listener
                    .queue_entries(vec![(empty_section(), Vec::new())]);
            }
        };
        let step = |drive: &mut Drive, ms| {
            fill(drive);
            drive.listener.advance_returns(drive.listener.world_ms + ms);
            drive.listener.outbound.entries.clear();
        };
        step(&mut drive, STAGING_DELAY_MS);
        assert!(drive.on_the_road(), "not staged yet");
        drive.run(STAGING_DELAY_MS);
        assert_eq!(drive.stage(), Some(Stage::ReturningToGarage));
        step(&mut drive, COMPLETION_DELAY_MS);
        assert_eq!(drive.stage(), Some(Stage::ReturningToGarage));
        assert!(drive.listener.world_cars.contains_key(&drive.car));
        drive.run(COMPLETION_DELAY_MS);
        drive.finish_loading();
        assert_eq!(drive.stage(), Some(Stage::Customization));
    });
}

/// The loading screen ends 8 s after the garage is loaded.
#[test]
fn a_jumps_loading_screen_is_shorter_than_the_first_garage_load() {
    test_wire::with_native_padding(|| {
        let mut drive = Drive::new();
        drive.drive_out();
        drive.signal();
        drive.run(COMPLETION_DELAY_MS);
        let owner = Owner {
            connection: HOST_SELECTOR as u8,
            persona: drive.listener.persona,
            participant: drive.participant,
        };
        // The client streams the garage in and reports it.
        let gate = drive.listener.logic_ghosts[&drive.participant][&ALIVE];
        let asset = Asset {
            bundle: 4,
            type_id: 10,
            local_index: 0,
        };
        let sequences = drive.listener.sequences.as_mut().unwrap();
        sequences
            .bind_streaming(&drive.listener.players, owner, gate, asset)
            .unwrap();
        sequences.garage_loaded(owner, true).unwrap();
        assert_eq!(sequences.readiness()[0].ready_at, None, "not streamed in");
        let loaded = Logic::Reached {
            event: nfs_world::sequences::STREAMING_LOADED,
            player: 0,
            target: EntityRef {
                ghost: gate,
                entity: 1,
            },
        };
        assert!(sequences.streaming_event(&loaded).unwrap());
        let ready = sequences.readiness()[0].ready_at.unwrap();
        assert_eq!(ready, drive.listener.world_ms + READY_DELAY_MS);
        const { assert!(READY_DELAY_MS < nfs_world::sequences::FIRST_READY_MS) };
    });
}
