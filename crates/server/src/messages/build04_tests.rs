// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Build 04 after invitation 681 (#409): the installed chapter graph for
//! `Obj01 Sprint race`, the 10 s `Obj02 Delay`, `Obj02 Sprint race`, the
//! two narrative sprints, the 30 s `FMV Delay` and Build 04's garage movie.
//! Gated on `AFTERHOURS_GAME_DIR`.
//!
//! READ: the installed chapter graph (`missionchapters/build04`).
//!
//! Spec: DRAFT specs/story/build-04-sprints.feature (STY-B04-001..006).
use super::*;
use chapters::build04::{
    BUILD_FMV05, FMV_DELAY, FMV_INVITATION, OBJ01, OBJ01_DELAY, OBJ01_EVENT, OBJ01_INVITATION,
    OBJ02, OBJ02_DELAY, OBJ02_EVENT, OBJ02_INVITATION,
};
use nfs_content::{Options, assets::AssetIndex};
use std::{collections::BTreeSet, path::Path, time::Duration};

const CHAPTER: &str = "gameplay/progression/missionchapters/build04";
const OBJ01_CATEGORY: u32 = 4_107_898_652;
const OBJ02_CATEGORY: u32 = 4_107_898_655;
/// Native end of `cinematics/build05statedemogaragecompositestatesequence`.
const MOVIE_END: (u32, u32) = (1, 13_377_931);
/// Completion of BuildFMV05 after the garage movie.
const MOVIE_COMPLETION: (u32, u32) = (85, 21_758_796);

fn open() -> Option<AssetIndex> {
    let dir = nfs_content::installed_fixture::game_dir()?;
    Some(AssetIndex::open(Path::new(&dir), &Options::default()).unwrap())
}

fn variant_categories(index: &mut AssetIndex, names: &[&str]) -> Vec<(String, BTreeSet<u32>)> {
    let roster = index.event_availability().unwrap();
    let mut out = Vec::new();
    for event in &roster.entries {
        if !names.contains(&event.id.as_str()) {
            continue;
        }
        let request = crate::event_logic::request::event(event).expect("supported event family");
        let composition = index.event_request(&request).unwrap();
        let prepared = index.event_with_progress(&composition, |_, _| {}).unwrap();
        out.push((event.id.clone(), prepared.categories));
    }
    out.sort();
    out
}

// Spec: STY-B04-001
// Spec: STY-B04-003
#[test]
pub(crate) fn installed_build04_runs_its_sprint_timers_and_invitations() {
    let run: BTreeSet<u64> = runtime_story_delays()
        .filter(|(chapter, _)| *chapter == CHAPTER)
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();
    assert_eq!(run, BTreeSet::from([OBJ01_DELAY, OBJ02_DELAY, FMV_DELAY]));
    assert!(ACTIVE_INVITATIONS.contains(&OBJ01_INVITATION));
    assert!(ACTIVE_INVITATIONS.contains(&OBJ02_INVITATION));
    let Some(mut index) = open() else {
        return;
    };
    let delays = index
        .objective_delays(
            CHAPTER,
            &BTreeSet::from([OBJ01_DELAY, OBJ02_DELAY, FMV_DELAY]),
        )
        .unwrap();
    let mut durations: Vec<_> = delays.iter().map(|d| (d.objective, d.duration)).collect();
    durations.sort_unstable();
    let mut expected = vec![
        (OBJ01_DELAY, Duration::from_secs(10)),
        (OBJ02_DELAY, Duration::from_secs(10)),
        (FMV_DELAY, Duration::from_secs(30)),
    ];
    expected.sort_unstable();
    assert_eq!(durations, expected);
    for (name, objective, hash) in [
        (OBJ01_INVITATION, OBJ01, 284_735_212),
        (OBJ02_INVITATION, OBJ02, 1_159_089_261),
    ] {
        let invitations = index
            .active_objective_messages(&BTreeSet::from([name.to_owned()]))
            .unwrap();
        let [invite] = invitations.as_slice() else {
            panic!("{name}: {invitations:?}");
        };
        assert_eq!(
            (invite.objective, invite.manager, invite.hash),
            (objective, 113, hash),
            "{name}"
        );
    }
    let catalog: serde_json::Value = serde_json::from_slice(
        &nfs_content::progression::build(&mut index, &"00".repeat(32)).unwrap(),
    )
    .unwrap();
    let activation = |id: u64| {
        catalog["restoration"]["branches"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| b["objectives"].as_array().unwrap())
            .find(|o| o["id"] == id)
            .map(|o| o["active"].clone())
            .unwrap()
    };
    assert_eq!(
        activation(OBJ01),
        serde_json::json!({ "completed": OBJ01_DELAY })
    );
    assert_eq!(
        activation(OBJ02_DELAY),
        serde_json::json!({ "completed": OBJ01 })
    );
    assert_eq!(
        activation(OBJ02),
        serde_json::json!({ "completed": OBJ02_DELAY })
    );
    assert_eq!(
        activation(FMV_DELAY),
        serde_json::json!({ "completed": OBJ02 })
    );
}

// Spec: STY-B04-002
// Spec: STY-B04-004
#[test]
pub(crate) fn installed_build04_sprints_complete_only_on_their_narrative_results() {
    use crate::event_logic::request::OPENING_STORY_EVENTS;
    use nfs_content::progression::conditions::Fact;
    use nfs_content::progression::results::Compare;
    assert!(OPENING_STORY_EVENTS.contains(&(OBJ01_EVENT, OBJ01)));
    assert!(OPENING_STORY_EVENTS.contains(&(OBJ02_EVENT, OBJ02)));
    for ordinary in [
        "gameplay/gamemodes/corex_sprintrace_02",
        "gameplay/gamemodes/sprint_race_036",
        "gameplay/gamemodes/corex_sprintrace_02_pres",
        "gameplay/gamemodes/sprint_race_036_pres",
    ] {
        assert!(
            !OPENING_STORY_EVENTS
                .iter()
                .any(|(event, _)| *event == ordinary),
            "{ordinary}"
        );
    }
    let Some(mut index) = open() else {
        return;
    };
    let obj01 = index
        .objective_results(&BTreeSet::from([OBJ01]))
        .unwrap()
        .remove(0);
    assert_eq!(obj01.categories, BTreeSet::from([OBJ01_CATEGORY]));
    assert!(obj01.requirement.is_none(), "{obj01:?}");
    assert!(obj01.feedback.is_empty(), "{obj01:?}");
    let obj02 = index
        .objective_results(&BTreeSet::from([OBJ02]))
        .unwrap()
        .remove(0);
    assert_eq!(obj02.categories, BTreeSet::from([OBJ02_CATEGORY]));
    let requirement = obj02.requirement.as_ref().unwrap();
    assert_eq!(
        requirement.tag,
        "gameplay/scoring/scoretags/positionscoretag"
    );
    assert_eq!(requirement.any, [(Compare::Equal, 1)]);
    assert!(requirement.accepts(1));
    assert!(!requirement.accepts(2));
    assert!(obj02.feedback.is_empty(), "{obj02:?}");
    for (rule, objective, hash) in [(obj01, OBJ01, 284_735_212), (obj02, OBJ02, 1_159_089_261)] {
        let facts: Vec<Fact> = rule.enabled.facts().collect();
        assert!(facts.contains(&Fact::Active(objective)), "{facts:?}");
        assert!(
            facts
                .iter()
                .any(|f| matches!(f, Fact::MessageRead { hash: h, .. } if *h == hash)),
            "{facts:?}"
        );
    }
    let variants = variant_categories(
        &mut index,
        &[
            OBJ01_EVENT,
            OBJ02_EVENT,
            "gameplay/gamemodes/corex_sprintrace_02",
            "gameplay/gamemodes/sprint_race_036",
            "gameplay/gamemodes/corex_sprintrace_02_pres",
            "gameplay/gamemodes/sprint_race_036_pres",
        ],
    );
    for (id, categories) in &variants {
        if *id == OBJ01_EVENT {
            assert!(categories.contains(&OBJ01_CATEGORY), "{id} {categories:?}");
            assert!(!categories.contains(&OBJ02_CATEGORY), "{id}");
        } else if *id == OBJ02_EVENT {
            assert!(categories.contains(&OBJ02_CATEGORY), "{id} {categories:?}");
            assert!(!categories.contains(&OBJ01_CATEGORY), "{id}");
        } else {
            assert!(
                !categories.contains(&OBJ01_CATEGORY) && !categories.contains(&OBJ02_CATEGORY),
                "{id} {categories:?}"
            );
        }
    }
    assert!(
        variants.iter().any(|(id, _)| id == OBJ01_EVENT),
        "{variants:?}"
    );
    assert!(
        variants.iter().any(|(id, _)| id == OBJ02_EVENT),
        "{variants:?}"
    );
}

// Spec: STY-B04-005
// Spec: STY-B04-006
#[test]
pub(crate) fn installed_build04_garage_movie_follows_the_second_sprint() {
    assert!(
        runtime_story_delays()
            .flat_map(|(_, ids)| ids.iter())
            .any(|id| *id == FMV_DELAY)
    );
    assert!(OUT_DRIVING.contains(&FMV_INVITATION));
    assert_eq!(
        OUT_DRIVING_COMPOSITES.last(),
        Some(&chapters::build04::CHAPTER.name)
    );
    let Some(mut index) = open() else {
        return;
    };
    let delays = index
        .objective_delays(CHAPTER, &BTreeSet::from([FMV_DELAY]))
        .unwrap();
    assert_eq!(
        delays
            .iter()
            .map(|d| (d.objective, d.duration))
            .collect::<Vec<_>>(),
        [(FMV_DELAY, Duration::from_secs(30))]
    );
    let catalog: serde_json::Value = serde_json::from_slice(
        &nfs_content::progression::build(&mut index, &"00".repeat(32)).unwrap(),
    )
    .unwrap();
    let activation = |id: u64| {
        catalog["restoration"]["branches"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| b["objectives"].as_array().unwrap())
            .find(|o| o["id"] == id)
            .map(|o| o["active"].clone())
            .unwrap()
    };
    assert_eq!(
        activation(FMV_DELAY),
        serde_json::json!({ "completed": OBJ02 })
    );
    assert_eq!(
        activation(BUILD_FMV05),
        serde_json::json!({ "completed": FMV_DELAY })
    );
    let senders = index
        .out_driving_messages(&BTreeSet::from([FMV_INVITATION.to_owned()]))
        .unwrap();
    let [sender] = senders.as_slice() else {
        panic!("{senders:?}");
    };
    assert_eq!(
        (
            sender.objective,
            sender.hash,
            sender.manager,
            sender.seconds
        ),
        (BUILD_FMV05, 1_451_880_286, 113, 30.0)
    );
    assert!(
        index
            .active_objective_messages(&BTreeSet::from([FMV_INVITATION.to_owned()]))
            .is_err(),
        "the garage invitation is an out-driving sender, not a direct activation"
    );
    let parent = nfs_world::replication::entity::creation::Asset {
        bundle: 4,
        type_id: 8,
        local_index: 0,
    };
    let composite = crate::prologue::composite::Content::prepare_in(
        &mut index,
        parent,
        CHAPTER,
        nfs_content::prologue::composite::Root::Main,
    )
    .unwrap();
    assert_eq!(composite.data.objective, BUILD_FMV05);
    assert_eq!(
        composite.data.sequence.blueprint,
        "cinematics/build05statedemogaragecompositestatesequence"
    );
    assert_eq!(
        (
            composite.data.completion.entity,
            composite.data.completion.event
        ),
        MOVIE_COMPLETION
    );
    let ends = nfs_content::prologue::sequences::direct_stop_signals(
        &mut index,
        &composite.data.sequence.blueprint,
    )
    .unwrap();
    assert_eq!(
        ends.iter().map(|b| (b.entity, b.event)).collect::<Vec<_>>(),
        [MOVIE_END]
    );
}

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/story/build-04-sprints.feature"
));

// Executes: STY-B04-001
// Spec: STY-B04-001 (partly: the installed 10 s delay and invitation 681; not a connected replay)
#[test]
fn executes_sty_b04_001() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B04-001",
        &[
            "Given the driver has watched the Build 03 garage movie",
            "When 10 seconds have passed",
            "Then the driver receives Amy's first Build 04 sprint invitation",
        ],
        || {
            crate::messages::build03_dual_race_tests::installed_build04_invitation_681_follows_the_build03_movie();
            installed_build04_runs_its_sprint_timers_and_invitations();
        },
    );
}

// Executes: STY-B04-002
// Spec: STY-B04-002 (partly: the installed result rule and event categories; not a connected finish)
#[test]
fn executes_sty_b04_002() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B04-002",
        &[
            "Given the driver has read Amy's first Build 04 sprint invitation",
            "When the driver finishes the first story sprint",
            "Then Amy's first Build 04 sprint objective is completed",
            "Then a finish of the ordinary or Prestige version of that sprint leaves it open",
        ],
        installed_build04_sprints_complete_only_on_their_narrative_results,
    );
}

// Executes: STY-B04-003
// Spec: STY-B04-003 (partly: the installed 10 s delay and Obj02 invitation; not a connected replay)
#[test]
fn executes_sty_b04_003() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B04-003",
        &[
            "Given the driver has completed Amy's first Build 04 sprint objective",
            "When 10 seconds have passed",
            "Then the driver receives Amy's second Build 04 sprint invitation",
        ],
        installed_build04_runs_its_sprint_timers_and_invitations,
    );
}

// Executes: STY-B04-004
// Spec: STY-B04-004 (partly: the installed first-place rule and event categories; not a connected finish)
#[test]
fn executes_sty_b04_004() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B04-004",
        &[
            "Given the driver has read Amy's second Build 04 sprint invitation",
            "When the driver finishes the second story sprint in first place",
            "Then Amy's second Build 04 sprint objective is completed",
            "Then a first place in the ordinary or Prestige version of that sprint, or a lower place in the story one, leaves it open",
        ],
        installed_build04_sprints_complete_only_on_their_narrative_results,
    );
}

// Executes: STY-B04-005
// Spec: STY-B04-005 (partly: the installed 30 s delay, activation and out-driving invitation; not a connected replay)
#[test]
fn executes_sty_b04_005() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B04-005",
        &[
            "Given the driver has completed Amy's second Build 04 sprint objective",
            "When 30 seconds have passed",
            "Then Build 04's garage-movie objective is active",
            "Then after 30 seconds of driving the driver receives Amy's Build 04 garage invitation",
        ],
        installed_build04_garage_movie_follows_the_second_sprint,
    );
}

// Executes: STY-B04-006
// Spec: STY-B04-006 (partly: the installed composite sequence, native end and completion; not a connected garage entry)
#[test]
fn executes_sty_b04_006() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B04-006",
        &[
            "Given the driver has read Amy's Build 04 garage invitation and Build 04's garage-movie objective is active",
            "When the driver enters the garage",
            "Then the server starts Build 04's garage movie",
            "Then the movie ends on the game's native end and completes on entity 85's completion signal",
        ],
        || {
            installed_build04_garage_movie_follows_the_second_sprint();
            crate::prologue::composite::tests::installed_build01_and_build02_garage_composites_attach_together();
        },
    );
}
