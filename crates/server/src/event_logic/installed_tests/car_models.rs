// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The installed computer drivers' cars against what a client can be asked
//! to load (`vehicle_content::models`). Gated on `AFTERHOURS_GAME_DIR`.
use super::{super::request, Installed, installed};
use crate::{event_ai::StandIn, vehicle_content};
use nfs_world::{content::Message, replication::vehicle};
use std::collections::BTreeSet;

/// The bundle every car takes its customized parts from. The driver's own
/// car brings it at the start of a session.
const SHARED_PARTS: &str = "vehicles/sharedcustomizedparts/sharedparts_partsbundle";

/// The bundles the server registers to create `car`, on a fresh session.
fn bundles(installed: &Installed, car: &StandIn) -> Vec<String> {
    let (_, mut world, mut registry, _) = crate::rival_content::population::tests::fixture(1);
    let gameplay =
        nfs_world::content::bindings::name_key(b"constructed/gameplay").expect("a scene name");
    let prepared = vehicle_content::ai::prepare(
        &installed.vehicles,
        &mut world,
        &mut registry,
        &mut vehicle::authority::Registry::default(),
        vehicle_content::ai::Spawn {
            key: 1,
            manager_scene: gameplay,
            provider: &car.provider,
            preset: &car.preset,
            locator: [0.; 3],
            basis: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            speed: 0.,
            placement: vehicle_content::Placement::Rival,
        },
    )
    .unwrap_or_else(|e| panic!("{}: {e:?}", car.provider.name));
    prepared
        .messages
        .iter()
        .filter_map(|message| match message {
            Message::Names(names) => Some(&names.entries),
            _ => None,
        })
        .flatten()
        .map(|(_, name)| String::from_utf8_lossy(name).to_ascii_lowercase())
        .collect()
}

/// One car is one model for the client: the counts of
/// `vehicle_content::models` are counts of cars.
// Spec: AI-CAR-LOAD-002 (partly: what one racer's car asks of the game)
#[test]
fn every_event_racers_car_needs_its_own_bundle_and_the_shared_parts() {
    let Some(mut installed) = installed() else {
        return;
    };
    let mut seen = BTreeSet::new();
    for mode in request::PLAYABLE_MODES {
        let ids = installed.family(mode);
        let prepared = installed.prepare(&ids.iter().map(String::as_str).collect::<Vec<_>>());
        for ai in prepared.contents().filter_map(|content| content.ai()) {
            for persona in 0..ai.roster().personas.len() {
                let car = ai.stand_in(persona).unwrap();
                if !seen.insert(car.provider.name.clone()) {
                    continue;
                }
                let own = ai.bundle(&car.provider).unwrap().to_ascii_lowercase();
                assert_eq!(
                    bundles(&installed, &car),
                    [own.as_str(), SHARED_PARTS],
                    "{}",
                    car.provider.name
                );
            }
        }
    }
    eprintln!("{} event racers", seen.len());
    assert!(!seen.is_empty());
}
