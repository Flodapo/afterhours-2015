// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::{traffic_content::population::tests::cop_fixture, vehicle_content::registrations};
use nfs_world::{
    content::{Message, bindings::name_key},
    replication::{
        Initial, Record, Update,
        entity::creation::{Asset, Catalog, Content as EntityContent},
        vehicle,
    },
};
use std::sync::Arc;

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/police/dispatched-police-cars.feature"
));

const CROWN: &str = "Vehicles/player/Car_Ford_CrownVictoriaPoliceInterceptor_2008/Car_Ford_CrownVictoriaPoliceInterceptor_2008_Bundle";
const CHARGER: &str =
    "Vehicles/player/Car_Dodge_ChargerSRT8_2013/Car_Dodge_ChargerSRT8_2013_Bundle";

fn district_world(
    installed: &crate::event_logic::installed_tests::Installed,
    original: &nfs_content::pursuit::slots::CopSlots,
    points: &[usize],
) -> (
    PlayerListener,
    Arc<nfs_content::traffic::Content>,
    crate::net::InventoryProfile,
) {
    let connection = HOST_SELECTOR as u8;
    let (mut population, world, traffic) = cop_fixture(connection);
    let mut slots = original.clone();
    slots.districts.truncate(1);
    let district = &mut slots.districts[0];
    district.patrols.clear();
    district.scene = traffic.managers.scene;
    // Keep the installed drivers and equipment. Place these three test points
    // within the test racer's view so the server publishes each new car.
    district.points = points
        .iter()
        .copied()
        .enumerate()
        .map(|(i, index)| {
            let mut point = original.districts[0].points[index].clone();
            point.auto_spawn = true;
            point.required_heat = 0;
            point.position = [515. + 25. * i as f32, 2., -80.];
            point
        })
        .collect();
    population.set_cop_slots(Arc::new(slots));
    let ambient = traffic.vehicles.values().next().unwrap().bundle.clone();
    let mut registry = registrations::Registry::default();
    let initial = registry
        .prepare(&[
            "constructed/gameplay",
            &ambient,
            "constructed/cops",
            "constructed/event",
        ])
        .unwrap();
    let mut listener = PlayerListener::new(100);
    listener.vehicles = Some(Arc::new(GarageContent {
        vehicles: installed.vehicles.clone(),
        layout: crate::vehicle_content::layout::Layout::load(&installed.generated.garage_layout)
            .unwrap(),
    }));
    listener.population = Some(Population::new(&initial.messages).unwrap());
    listener.players = world;
    let human = listener.players.player_participants().next().unwrap();
    let car = crate::net::players::crashing::tests::car(
        &mut listener,
        nfs_world::sequences::Owner {
            connection,
            persona: 100,
            participant: human,
        },
    );
    listener.world_cars.insert(car, (human, true));
    crate::net::players::events::tests::enter_free_roam(&mut listener, human);
    let traffic = Arc::new(traffic);
    listener = listener.with_traffic(Some(traffic.clone()), None);
    listener.traffic_population = Some(population);
    let profile = crate::net::items::Service::new(
        Arc::new(nfs_storage::MemoryRepository::default()),
        Arc::new(installed.items.inventory().unwrap().clone()),
    )
    .with_purchase_offers(installed.items.purchase_offers().unwrap().clone())
    .bind(nfs_storage::AccountId::from_owned_config([1; 16]).unwrap());
    (listener, traffic, profile)
}

fn check_models() {
    check_models_with(|_| ());
}

fn check_models_with(extra: impl Fn(&[Option<vehicle::Update>])) {
    let mut installed = crate::event_logic::installed_tests::installed()
        .expect("installed police vehicles are required");
    let original = installed.index.cop_slots().unwrap();
    let (mut listener, traffic, profile) = district_world(&installed, &original, &[4, 8, 9]);
    let before = listener.players.objects().len();
    assert!(matches!(
        listener.advance_traffic(0),
        Err(replication::Error::Unsupported)
    ));
    assert_eq!(listener.players.objects().len(), before);
    listener = listener.with_traffic(Some(traffic.clone()), Some(&profile));
    let expected = [
        ("FastCopCrownVic", 2, CROWN, 11),
        ("FastCopDodgeCharger", 3, CHARGER, 10),
        ("FastCopDodgeCharger", 3, CHARGER, 10),
    ];
    let mut old_scene = None;
    let mut officers = std::collections::BTreeSet::new();
    for (i, (name, ordinal, bundle, light_selector)) in expected.into_iter().enumerate() {
        listener.advance_traffic(i as u64 * 50).unwrap();
        let mut records = Vec::new();
        while let Some((section, _)) = listener.outbound.entries.pop_front() {
            records.extend(section.records);
        }
        let messages: Vec<_> = listener.pending_content.drain(..).collect();
        let find = |kind| {
            records
                .iter()
                .find(|r| r.initial.as_ref().is_some_and(|v| v.kind() == kind))
                .unwrap()
                .id
        };
        let participant_id = find(replication::Kind::Participant);
        let actor_id = find(replication::Kind::Actor);
        let car_id = records
            .iter()
            .find(|r| matches!(r.initial, Some(Initial::Vehicle { .. })))
            .unwrap()
            .id;
        assert!(officers.insert(participant_id));
        let key = name_key(bundle.as_bytes()).unwrap();
        let scene = listener
            .players
            .objects()
            .scene(key)
            .expect("registered police model scene");
        let scene_record = records.iter().position(|r| r.id == scene);
        let at = |id| records.iter().position(|r| r.id == id).unwrap();
        if i < 2 {
            let at_scene = scene_record.unwrap();
            assert!(at(actor_id) < at_scene && at_scene < at(car_id));
            assert!(messages.iter().any(|m| matches!(m, Message::Names(batch)
                if batch.entries.iter().any(|(_, n)| n.eq_ignore_ascii_case(bundle.as_bytes())))));
        } else {
            assert_eq!(old_scene, Some(scene));
            assert!(scene_record.is_none() && messages.is_empty());
        }
        old_scene = Some(scene);
        let record = |id| &records[at(id)];
        let participant =
            Record::decode(record(participant_id).encode().unwrap().span(), None).unwrap();
        assert!(
            matches!(participant.record.initial, Some(Initial::Participant(p)) if p.identity.name == name.as_bytes())
        );
        let actor = Record::decode(record(actor_id).encode().unwrap().span(), None).unwrap();
        assert!(matches!(actor.record.initial, Some(Initial::Actor(a)) if
            a.participant == participant_id && [a.word_a, a.word_b] == [ordinal, 1]));
        let nfs_content::pursuit::slots::CopVehicle::Assigned(provider) =
            &original.districts[0].points[[4, 8, 9][i]].persona
        else {
            panic!("assigned officer")
        };
        let definition = installed
            .vehicles
            .definition(&provider.preset.vehicle)
            .unwrap();
        let owner = listener.population.as_ref().unwrap();
        let mut registry = owner.registrations().clone();
        let resolved = registry.prepare(&[bundle]).unwrap();
        assert!(resolved.messages.is_empty());
        let binding = resolved.bindings[0];
        let asset = Asset {
            bundle: binding.asset_bundle,
            type_id: 3410,
            local_index: 0,
        };
        let catalog = EntityContent::new(
            vec![Catalog::new(asset.bundle, &definition.catalog).unwrap()],
            vec![],
        )
        .unwrap()
        .with_vehicles(vec![(asset, definition.profile.clone())])
        .unwrap();
        let encoded = record(car_id).encode().unwrap();
        let read =
            Record::decode_context(encoded.span(), None, None, None, Some(&catalog), None).unwrap();
        assert_eq!(read.bits, encoded.len());
        let Some(Initial::Vehicle { prefix, creation }) = read.record.initial else {
            panic!("police vehicle")
        };
        assert_eq!(
            (prefix.asset, prefix.sub_id, prefix.owner),
            (asset, 2, None)
        );
        assert_eq!(prefix.parent.unwrap().reference, Some(scene));
        assert_eq!(
            Some(prefix.blueprint),
            listener.players.objects().scene(traffic.managers.scene)
        );
        let Update::Vehicle { fields, .. } = read.record.update else {
            panic!("police components")
        };
        check_equipment(&creation, &fields, light_selector);
        extra(&fields);
        let Update::Vehicle { fields, .. } =
            &listener.players.objects().get(car_id).unwrap().current
        else {
            panic!("retained police car")
        };
        assert!(fields.iter().flatten().any(|f| matches!(
            f,
            vehicle::Update::Siren {
                flags: [Some(false), Some(false)],
                trigger: false
            }
        )));

        assert!(
            records
                .iter()
                .any(|r| matches!(r.initial, Some(Initial::LookForLawbreakersGoal(_))))
        );
    }
}

fn check_equipment(
    creation: &vehicle::Creation,
    fields: &[Option<vehicle::Update>],
    light_selector: u16,
) {
    let wheels: Vec<_> = creation
        .fields
        .iter()
        .filter_map(|f| match f {
            vehicle::Initial::Wheel { rpc, .. } => Some(rpc.selector),
            _ => None,
        })
        .collect();
    assert_eq!(wheels, [3, 4, 5, 6]);
    assert!(creation.fields.iter().any(
        |f| matches!(f, vehicle::Initial::Siren {rpc,flags:[false,false]} if rpc.selector == 9)
    ));
    assert!(creation.fields.iter().any(|f| matches!(f, vehicle::Initial::SearchLight {rpc,enabled:false} if rpc.selector == light_selector)));
    for expected in [
        vehicle::Update::SearchLight(Some(false)),
        vehicle::Update::Siren {
            flags: [Some(false); 2],
            trigger: true,
        },
        vehicle::Update::Index {
            index: Some(0),
            value: Some(0),
        },
    ] {
        assert!(
            fields.contains(&Some(expected.clone())),
            "missing {expected:?}"
        );
    }
    assert!(
        fields
            .iter()
            .flatten()
            .any(|f| matches!(f,vehicle::Update::NibblesGuid(Some(audio)) if audio.tail == [0;6]))
    );
    assert!(
        fields
            .iter()
            .flatten()
            .any(|f| matches!(f, vehicle::Update::Appearance(_)))
    );
    assert!(
        fields
            .iter()
            .flatten()
            .any(|f| matches!(f,vehicle::Update::Mesh(Some(mesh)) if !mesh.meshes.is_empty()))
    );
}

// A newly required vehicle bundle consumes content capacity even when no
// replication records are pending. A rejected publication must retain the
// event's one-shot client request along with the untouched dispatch pool.
fn check_requested_event_patrol() {
    let mut installed = crate::event_logic::installed_tests::installed().expect("installed TT020");
    let slots = installed.index.cop_slots().unwrap();
    let (listener, traffic, profile) = district_world(&installed, &slots, &[]);
    let mut listener = listener.with_traffic(Some(traffic.clone()), Some(&profile));
    let event_scene = "levels/genesis01/district05_timetrials";
    let area = (format!("{event_scene}/layer2_time_trial_020_content"), 6);
    let mut instance = installed
        .index
        .pursuit_event_instance(event_scene, &area)
        .unwrap()
        .unwrap();
    let patrol = instance
        .patrols
        .iter_mut()
        .find(|p| p.object == 53)
        .unwrap();
    assert!(!patrol.patrol.auto_spawn);
    patrol.patrol.samples[0].position = [170., 2., -80.];
    let route = patrol.patrol.local_index;
    let serializer = patrol.serializer;
    let mode = 42;
    let scene = traffic.managers.scene;
    let instance = Some((mode, scene, Arc::new(instance)));
    let queued = nfs_content::events::discovery::Endpoint {
        scene_key: scene,
        serializer,
    };
    listener.queue_patrol(mode, queued);
    let original = listener.players.objects().len();
    let mut registry = registrations::Registry::default();
    let message = registry
        .prepare(&["constructed/waiting"])
        .unwrap()
        .messages
        .remove(0);
    listener
        .pending_content
        .extend(std::iter::repeat_n(message, MAX_PENDING));
    listener
        .advance_traffic_instance(0, instance.clone())
        .unwrap();
    assert_eq!(listener.players.objects().len(), original);
    assert!(listener.outbound.entries.is_empty());
    assert_eq!(listener.traffic_population.as_ref().unwrap().count(), 0);

    listener.pending_content.clear();
    listener
        .advance_traffic_instance(50, instance.clone())
        .unwrap();
    let mut records = Vec::new();
    while let Some((section, _)) = listener.outbound.entries.pop_front() {
        records.extend(section.records);
    }
    assert!(
        records.iter().any(|r| matches!(&r.initial,
        Some(Initial::TrafficGoal(goal)) if goal.asset.local_index == route)),
        "the original requested patrol must be published on retry"
    );
    assert_eq!(
        listener.traffic_population.as_ref().unwrap().cops().len(),
        1
    );
    assert!(listener.pursuit.patrols.is_empty());
    listener.pending_content.clear();
    listener.advance_traffic_instance(100, instance).unwrap();
    assert!(listener.outbound.entries.is_empty());
}

// Executes: PUR-CAR-MODEL-001
// Spec: PUR-CAR-MODEL-001
#[test]
#[ignore = "requires installed vehicle profiles and dispatchers"]
fn executes_pur_car_model_001() {
    crate::feature_steps::example(
        FEATURE,
        "PUR-CAR-MODEL-001",
        &[
            "Given the district assigns a Crown Victoria to one officer and Chargers to two others",
            "When those officers enter the racer's view",
            "Then the racer sees each officer in the assigned police car with its siren and searchlight fitted",
            "Then the second Charger uses the same model as the first and belongs to a different officer",
        ],
        check_models,
    );
}

/// Every mesh slot of an officer's car selects its first variant, so the
/// body (doors, lights, bumpers) the model fixes is shown: OBSERVED, 253 of
/// 253 official police car creations (outlaw-drag, outlaw-medium-long,
/// outlaw-medium-short decodes) carry index 0 in every slot. Before, the
/// slots no installed part named stayed at -1 (r37 livechase wire check:
/// 30 of 38 Crown Victoria slots in won-outlaw-01-stage).
fn check_body_meshes(fields: &[Option<vehicle::Update>]) {
    let meshes = fields
        .iter()
        .flatten()
        .find_map(|f| match f {
            vehicle::Update::Mesh(Some(mesh)) => Some(mesh),
            _ => None,
        })
        .expect("the officer car's meshes");
    assert!(!meshes.meshes.is_empty());
    let unselected: Vec<usize> = meshes
        .meshes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.index != 0)
        .map(|(i, _)| i)
        .collect();
    assert!(
        unselected.is_empty(),
        "slots without variant 0: {unselected:?}"
    );
    assert_eq!(
        meshes.assets.len(),
        1,
        "one shared parts asset: {:?}",
        meshes.assets
    );
}

// Proposal: police-car-body-meshes.md PUR-CAR-MESH-001
#[test]
#[ignore = "requires installed vehicle profiles and dispatchers"]
fn an_officers_car_shows_every_body_mesh_of_its_model() {
    check_models_with(check_body_meshes);
}

// Executes: PUR-CAR-MODEL-003
// Spec: PUR-CAR-MODEL-003
#[test]
#[ignore = "requires installed TT020 patrols and police vehicles"]
fn executes_pur_car_model_003() {
    crate::feature_steps::example(
        FEATURE,
        "PUR-CAR-MODEL-003",
        &[
            "Given the time trial requests a patrol while the server is busy sending car models",
            "When there is room to send the patrol car",
            "Then one officer arrives on the requested route without the racer requesting the patrol again",
        ],
        check_requested_event_patrol,
    );
}

const CAR_MODELS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/traffic/computer-drivers-car-models.feature"
));

/// The district's officers near the driver, and a client that loads a car
/// model only when the test says so.
struct Post {
    listener: PlayerListener,
    loaded: BTreeSet<u16>,
    now: u64,
    /// Bundles of police cars asked for so far.
    asked: Vec<String>,
    /// The scene bundles of the police cars that appeared, in order.
    appeared: Vec<u32>,
}

impl Post {
    /// The nearest officer stands at the first of the district's `points`.
    fn new(points: &[usize]) -> Self {
        let mut installed = crate::event_logic::installed_tests::installed()
            .expect("installed police vehicles are required");
        let original = installed.index.cop_slots().unwrap();
        let (listener, traffic, profile) = district_world(&installed, &original, points);
        let mut listener = listener.with_traffic(Some(traffic), Some(&profile));
        let registrations = listener.population.as_ref().unwrap().registrations();
        listener.models = crate::vehicle_content::models::Models::new(registrations);
        let loaded = (1..=registrations.level_count() as u16).collect();
        Self {
            listener,
            loaded,
            now: 0,
            asked: Vec::new(),
            appeared: Vec::new(),
        }
    }
    fn load(&mut self, bundle: &str) {
        let registrations = self.listener.population.as_ref().unwrap().registrations();
        let level = registrations.registered(bundle).unwrap();
        self.loaded.insert(level.expect("the server asked for it"));
    }
    fn tick(&mut self) {
        self.listener.take_levels(&self.loaded, self.now);
        self.listener.advance_traffic(self.now).unwrap();
        self.now += 50;
        for message in self.listener.pending_content.drain(..) {
            if let Message::Names(names) = message {
                let names = names.entries.into_iter().map(|(_, name)| name);
                self.asked.extend(
                    names
                        .map(|name| String::from_utf8(name).unwrap())
                        .filter(|name| name.starts_with("Vehicles/player/")),
                );
            }
        }
        while let Some((section, _)) = self.listener.outbound.entries.pop_front() {
            for record in &section.records {
                match &record.initial {
                    // The session holds every later frame for this level.
                    Some(Initial::SubLevel { prefix, .. }) => assert!(
                        prefix.level_id == 0 || self.loaded.contains(&prefix.level_id),
                        "a frame waits for level {}",
                        prefix.level_id
                    ),
                    Some(Initial::Vehicle { prefix, .. }) => {
                        let scene = prefix.parent.as_ref().unwrap().reference.unwrap();
                        let objects = self.listener.players.objects();
                        let Initial::SubLevel { prefix, .. } = &objects.get(scene).unwrap().initial
                        else {
                            panic!("a car's scene");
                        };
                        self.appeared.push(prefix.content_key);
                    }
                    _ => {}
                }
            }
        }
    }
}

fn key(bundle: &str) -> u32 {
    name_key(bundle.as_bytes()).unwrap()
}

// Executes: AI-CAR-LOAD-003
// Spec: AI-CAR-LOAD-003
#[test]
#[ignore = "requires installed vehicle profiles and dispatchers"]
fn executes_ai_car_load_003() {
    crate::feature_steps::run(
        CAR_MODELS,
        "AI-CAR-LOAD-003",
        || Post::new(&[4]),
        |post, keyword, step| {
            match (keyword, step) {
                (
                    "Given",
                    "a police officer is due near the driver and the game has not loaded its police car",
                ) => {
                    let registrations = post.listener.population.as_ref().unwrap().registrations();
                    assert_eq!(registrations.registered(CROWN).unwrap(), None);
                }
                ("When", "the server prepares that officer") => post.tick(),
                ("Then", "it asks the game for the model and the officer keeps its post") => {
                    assert_eq!(post.asked, [CROWN]);
                    for _ in 0..10 {
                        post.tick();
                    }
                    assert_eq!(post.asked, [CROWN], "asked once");
                    assert!(post.appeared.is_empty());
                    let traffic = post.listener.traffic_population.as_ref().unwrap();
                    assert!(traffic.cops().is_empty(), "not in the driver's world yet");
                }
                ("When", "the game reports the model loaded") => {
                    post.load(CROWN);
                    post.tick();
                }
                ("Then", "the officer appears in its assigned police car") => {
                    assert_eq!(post.appeared, [key(CROWN)]);
                    let traffic = post.listener.traffic_population.as_ref().unwrap();
                    assert_eq!(traffic.cops().len(), 1);
                }
                _ => return false,
            }
            true
        },
    );
}

/// A Charger that does not load keeps neither the next officer away nor its
/// own driver: that one takes the traffic's police car in the end.
// Spec: AI-CAR-LOAD-003 (partly: a police car that stays away)
#[test]
#[ignore = "requires installed vehicle profiles and dispatchers"]
fn a_police_car_that_never_loads_keeps_no_officer_away() {
    let mut post = Post::new(&[8, 4]);
    post.tick();
    assert_eq!(post.asked, [CHARGER, CROWN]);
    post.load(CROWN);
    post.tick();
    assert_eq!(post.appeared, [key(CROWN)], "the farther officer");
    while post.now <= crate::vehicle_content::models::PATIENCE_MS {
        assert_eq!(post.appeared.len(), 1);
        post.tick();
    }
    post.tick();
    assert_eq!(post.appeared.len(), 2, "the Charger's officer");
    assert_ne!(post.appeared[1], key(CHARGER));
    let traffic = post.listener.traffic_population.as_ref().unwrap();
    assert_eq!(traffic.cops().len(), 2);
}
