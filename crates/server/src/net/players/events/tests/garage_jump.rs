// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jump to Garage (`returning::jump`) while an event or the police hold the
//! driver. The jump itself is tested with the garage return.
use super::*;
use crate::net::players::pursuits::tests::{host_pursuits, trigger_after_smashes};
use nfs_world::participants::Stage;

const FEATURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs/garage/jump-to-garage.feature"
));

/// A race under way, in a world that can also host police.
fn race() -> Harness {
    let mut h = ai::restartable_harness();
    ai::race(&mut h);
    restart::configure_lifecycle(&mut h);
    h
}

/// The driver back in free roam, chased from shortly after `now`.
fn pursuit(now: u64) -> Harness {
    let mut h = race();
    selection::abandon(&mut h, now);
    chase(&mut h, now + 200);
    h
}

fn chase(h: &mut Harness, now: u64) {
    let persona = h.listener.persona;
    let ([_, cops], _) = departures::official_traffic_cops_and_content(h, persona, 0, 1);
    host_pursuits(&mut h.listener, None);
    trigger_after_smashes(&mut h.listener, now, cops[0].participant, h.participant, 4);
    assert!(h.listener.advance_pursuit(now + 100).unwrap());
    assert!(h.listener.pursuit.holds_racer(h.participant));
}

/// The driver still drives the same car, and no jump is under way.
fn assert_driving(h: &Harness) {
    assert!(h.listener.garage_jumps.is_empty());
    assert_eq!(
        h.listener.participants.stage(h.participant),
        Some(Stage::FreeRoam)
    );
    assert!(h.listener.world_cars.contains_key(&h.car));
}

// Executes: GAR-JUMP-003
// Spec: GAR-JUMP-003
#[test]
fn executes_gar_jump_003() {
    crate::feature_steps::run(
        FEATURE,
        "GAR-JUMP-003",
        || None,
        |driver: &mut Option<Harness>, keyword, step| {
            match (keyword, step) {
                ("Given", "the driver is in a race") => {
                    let h = race();
                    assert!(h.listener.event_state.racing_in_event(h.participant));
                    *driver = Some(h);
                }
                ("Given", "the driver is in a pursuit") => *driver = Some(pursuit(5_100)),
                ("When", "the client reports the garage return signal") => {
                    let h = driver.as_mut().unwrap();
                    h.listener.request_garage_jump(h.participant);
                    h.listener.advance_returns(20_000);
                }
                ("Then", "the driver keeps driving the same car in a race") => {
                    let h = driver.as_ref().unwrap();
                    assert_driving(h);
                    assert!(h.listener.event_state.racing_in_event(h.participant));
                }
                ("Then", "the driver keeps driving the same car in a pursuit") => {
                    let h = driver.as_ref().unwrap();
                    assert_driving(h);
                    assert!(h.listener.pursuit.holds_racer(h.participant));
                }
                _ => return false,
            }
            true
        },
    );
}

/// The choice and a new chase can meet in one tick: the police win, and the
/// choice is not kept for later.
// Spec: GAR-JUMP-003 (partly: a pursuit that starts right after the choice)
#[test]
fn a_pursuit_that_starts_after_the_choice_withdraws_the_jump() {
    let mut h = race();
    selection::abandon(&mut h, 5_100);
    h.listener.request_garage_jump(h.participant);
    assert_eq!(h.listener.garage_jumps.len(), 1, "accepted in free roam");
    chase(&mut h, 5_300);
    let before = h.world().snapshot();
    let queued = h.listener.outbound.entries.len();
    h.listener.advance_returns(20_000);
    assert_driving(&h);
    assert_eq!(h.world().snapshot(), before);
    assert_eq!(h.listener.outbound.entries.len(), queued);
}
