// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Build 05 after the Build 04 garage movie (#409): the installed chapter
//! graph for the 120 s `Obj02 Delay`, `Obj02 Sprint Race` and the narrative
//! `sprint_race_038_nar`. Gated on `AFTERHOURS_GAME_DIR`.
//!
//! READ: the installed chapter graph (`missionchapters/build05`).
//!
//! Spec: DRAFT specs/story/build-05-sprint.feature (STY-B05-001..002).
use super::*;
use chapters::build05::{OBJ02, OBJ02_DELAY, OBJ02_EVENT, OBJ02_INVITATION, OBJ05_DELAY};
use nfs_content::{Options, assets::AssetIndex};
use std::{collections::BTreeSet, path::Path, time::Duration};

const CHAPTER: &str = "gameplay/progression/missionchapters/build05";
const OBJ02_CATEGORY: u32 = 2_894_631_710;
const BUILD_FMV05: u64 = chapters::build04::BUILD_FMV05;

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

// Spec: STY-B05-001
#[test]
pub(crate) fn installed_build05_runs_its_sprint_timer_and_invitation() {
    let run: BTreeSet<u64> = runtime_story_delays()
        .filter(|(chapter, _)| *chapter == CHAPTER)
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();
    assert_eq!(run, BTreeSet::from([OBJ02_DELAY]));
    assert!(!run.contains(&OBJ05_DELAY));
    assert!(ACTIVE_INVITATIONS.contains(&OBJ02_INVITATION));
    let Some(mut index) = open() else {
        return;
    };
    let delays = index
        .objective_delays(CHAPTER, &BTreeSet::from([OBJ02_DELAY]))
        .unwrap();
    assert_eq!(
        delays
            .iter()
            .map(|d| (d.objective, d.duration))
            .collect::<Vec<_>>(),
        [(OBJ02_DELAY, Duration::from_secs(120))]
    );
    let invitations = index
        .active_objective_messages(&BTreeSet::from([OBJ02_INVITATION.to_owned()]))
        .unwrap();
    let [invite] = invitations.as_slice() else {
        panic!("{invitations:?}");
    };
    assert_eq!(
        (invite.objective, invite.manager, invite.hash),
        (OBJ02, 113, 667_443_821)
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
        activation(OBJ02_DELAY),
        serde_json::json!({ "completed": BUILD_FMV05 })
    );
    assert_eq!(
        activation(OBJ02),
        serde_json::json!({ "completed": OBJ02_DELAY })
    );
    assert_eq!(
        activation(OBJ05_DELAY),
        serde_json::json!({ "completed": OBJ02 })
    );
}

// Spec: STY-B05-002
#[test]
pub(crate) fn installed_build05_sprint_completes_only_on_its_narrative_result() {
    use crate::event_logic::request::OPENING_STORY_EVENTS;
    use nfs_content::progression::conditions::Fact;
    use nfs_content::progression::results::Compare;
    assert!(OPENING_STORY_EVENTS.contains(&(OBJ02_EVENT, OBJ02)));
    for ordinary in [
        "gameplay/gamemodes/sprint_race_038",
        "gameplay/gamemodes/sprint_race_038_pres",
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
    let rule = index
        .objective_results(&BTreeSet::from([OBJ02]))
        .unwrap()
        .remove(0);
    assert_eq!(rule.categories, BTreeSet::from([OBJ02_CATEGORY]));
    let requirement = rule.requirement.as_ref().unwrap();
    assert_eq!(
        requirement.tag,
        "gameplay/scoring/scoretags/positionscoretag"
    );
    assert_eq!(requirement.any, [(Compare::Equal, 1)]);
    assert!(requirement.accepts(1));
    assert!(!requirement.accepts(2));
    assert!(rule.feedback.is_empty(), "{rule:?}");
    let facts: Vec<Fact> = rule.enabled.facts().collect();
    assert!(facts.contains(&Fact::Active(OBJ02)), "{facts:?}");
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::MessageRead { hash, .. } if *hash == 667_443_821)),
        "{facts:?}"
    );
    let variants = variant_categories(
        &mut index,
        &[
            OBJ02_EVENT,
            "gameplay/gamemodes/sprint_race_038",
            "gameplay/gamemodes/sprint_race_038_pres",
        ],
    );
    for (id, categories) in &variants {
        if *id == OBJ02_EVENT {
            assert!(categories.contains(&OBJ02_CATEGORY), "{id} {categories:?}");
        } else {
            assert!(!categories.contains(&OBJ02_CATEGORY), "{id} {categories:?}");
        }
    }
    assert!(
        variants.iter().any(|(id, _)| id == OBJ02_EVENT),
        "{variants:?}"
    );
}

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/story/build-05-sprint.feature"
));

// Executes: STY-B05-001
// Spec: STY-B05-001 (partly: the installed 120 s delay and sprint invitation; not a connected replay)
#[test]
fn executes_sty_b05_001() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B05-001",
        &[
            "Given the driver has watched the Build 04 garage movie",
            "When 120 seconds have passed",
            "Then the driver receives Amy's first Build 05 sprint invitation",
        ],
        installed_build05_runs_its_sprint_timer_and_invitation,
    );
}

// Executes: STY-B05-002
// Spec: STY-B05-002 (partly: the installed first-place rule and event categories; not a connected finish)
#[test]
fn executes_sty_b05_002() {
    crate::feature_steps::example(
        FEATURE,
        "STY-B05-002",
        &[
            "Given the driver has read Amy's first Build 05 sprint invitation",
            "When the driver finishes the story sprint in first place",
            "Then Amy's Build 05 sprint objective is completed",
            "Then a first place in the ordinary or Prestige version of that sprint, or a lower place in the story one, leaves it open",
        ],
        installed_build05_sprint_completes_only_on_its_narrative_result,
    );
}
