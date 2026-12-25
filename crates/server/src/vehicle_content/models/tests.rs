// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

/// A world whose startup content registered two levels.
fn world() -> (Models, Registry) {
    let mut registry = Registry::default();
    registry
        .prepare(&["traffic/van", "traffic/pickup"])
        .unwrap();
    (Models::new(&registry), registry)
}

/// The client reports every level registered so far.
fn report_all(models: &mut Models, registry: &Registry) {
    let levels = (1..=registry.level_count() as u16).collect();
    models.report(&levels);
}

// Spec: AI-CAR-LOAD-001
#[test]
fn a_model_is_ready_only_after_the_client_reported_it() {
    let (mut models, mut registry) = world();
    report_all(&mut models, &registry);
    let Model::Loading(messages) = models
        .claim(&mut registry, "cars/coupe", Claim::Roaming)
        .unwrap()
    else {
        panic!("the client does not have the coupe yet");
    };
    // The name table entry and the registration, once.
    assert_eq!(messages.len(), 2);
    assert_eq!(
        models.claim(&mut registry, "Cars/Coupe", Claim::Roaming),
        Ok(Model::Loading(vec![])),
        "asked for already"
    );
    assert!(!models.ready(&registry, "cars/coupe").unwrap());
    report_all(&mut models, &registry);
    assert_eq!(
        models.claim(&mut registry, "cars/coupe", Claim::Roaming),
        Ok(Model::Ready)
    );
    // A startup model needs no request.
    assert_eq!(
        models.claim(&mut registry, "traffic/van", Claim::Roaming),
        Ok(Model::Ready)
    );
}

// Spec: AI-CAR-LOAD-002
#[test]
fn each_claim_leaves_room_for_the_more_important_ones() {
    let (mut models, mut registry) = world();
    report_all(&mut models, &registry);
    let mut next = 0;
    let mut fill = |registry: &mut Registry, claim| {
        let mut got = 0;
        loop {
            next += 1;
            match models
                .claim(registry, &format!("cars/{next}"), claim)
                .unwrap()
            {
                Model::Loading(_) => got += 1,
                Model::Refused => return got,
                Model::Ready => panic!("a new model is not loaded"),
            }
        }
    };
    let roaming = fill(&mut registry, Claim::Roaming);
    let police = fill(&mut registry, Claim::Police);
    let opponents = fill(&mut registry, Claim::Opponent);
    let authored = fill(&mut registry, Claim::Authored);
    assert_eq!((roaming, police, opponents, authored), (8, 2, 3, 5));
    assert_eq!(models.added(&registry), SAFE_MODELS);
    // A refused claim registers nothing and says nothing to the client.
    let before = registry.clone();
    assert_eq!(
        models.claim(&mut registry, "cars/last", Claim::Authored),
        Ok(Model::Refused)
    );
    assert_eq!(registry, before);
}

/// The driver's own cars are never refused; they count towards the session.
// Spec: AI-CAR-LOAD-002 (partly: the driver's garage cars are registered directly here)
#[test]
fn the_drivers_cars_take_from_the_share_of_ai_cars() {
    let (mut models, mut registry) = world();
    report_all(&mut models, &registry);
    for car in 0..5 {
        registry.prepare(&[&format!("garage/{car}")]).unwrap();
    }
    let mut asked = 0;
    while let Model::Loading(_) = models
        .claim(&mut registry, &format!("cars/{asked}"), Claim::Roaming)
        .unwrap()
    {
        asked += 1;
    }
    assert_eq!(asked, 3);
    // A model of the driver's is as good as any for a rival.
    report_all(&mut models, &registry);
    assert_eq!(
        models.claim(&mut registry, "garage/0", Claim::Roaming),
        Ok(Model::Ready)
    );
}

#[test]
fn a_world_without_a_reporting_client_waits_for_nothing() {
    let (models, mut registry) = world();
    assert!(!models.reporting());
    for car in 0..2 * SAFE_MODELS {
        let before = registry.clone();
        assert_eq!(
            models.claim(&mut registry, &format!("cars/{car}"), Claim::Roaming),
            Ok(Model::Ready)
        );
        // Its creation registers the bundle, as before.
        assert_eq!(registry, before);
    }
}

#[test]
fn a_report_without_news_keeps_the_known_levels() {
    let (mut models, registry) = world();
    models.report(&BTreeSet::new());
    assert!(models.reporting());
    assert!(!models.loaded(1));
    report_all(&mut models, &registry);
    let known = models.reported.clone().unwrap();
    report_all(&mut models, &registry);
    assert!(Arc::ptr_eq(&known, models.reported.as_ref().unwrap()));
    assert!(models.loaded(2) && !models.loaded(3));
}

#[test]
fn an_invalid_bundle_name_is_an_error_and_registers_nothing() {
    let (mut models, mut registry) = world();
    report_all(&mut models, &registry);
    let before = registry.clone();
    for invalid in ["", "bad\0name"] {
        assert_eq!(
            models.claim(&mut registry, invalid, Claim::Roaming),
            Err(Error::Shape)
        );
    }
    assert_eq!(registry, before);
}
