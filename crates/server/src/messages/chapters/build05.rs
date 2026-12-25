// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! build05 (Amy, Build 05): the chapter start after the Build 04 garage
//! movie, through Amy's first Build 05 sprint.
//!
//! READ, installed `gameplay/progression/missionchapters/build05`
//! (production readers): BuildFMV05's completion activates [`OBJ02_DELAY`],
//! a 120 s world-time timer, whose completion activates [`OBJ02`], whose
//! `IsActive` sends [`OBJ02_INVITATION`] (manager 113, hash 667443821,
//! flat 181). [`OBJ02`] completes only on first place in the narrative
//! `sprint_race_038_nar` (details #48, category 2894631710,
//! `positionscoretag == 1`) while the objective is active and that
//! invitation has been read.
//!
//! Not built: the 120 s `Obj05 Delay` [`OBJ02`]'s completion activates, and
//! the `Obj05 Target speed` objective it activates. The installed
//! description is `Hit {0:s}` from `id_build05_obj05_desc` (89.408 m/s,
//! 200 mph). Complete is wired from CompareFloat `A<=B` on the car's speed,
//! not from a result reporter or Build 02's `A>=B` speed gate, so the
//! production result reader refuses the objective. Running the delay would
//! invite a trial the session cannot complete. Proposal
//! `specs/proposals/build-05-target-speed.md`.
use super::Chapter;

const NAME: &str = "gameplay/progression/missionchapters/build05";

/// `Obj02 Delay` (2675756082917878280): the 120 s timer after Build 04's
/// garage movie.
pub const OBJ02_DELAY: u64 = 2_675_756_082_917_878_280;
/// `Obj02 Sprint Race` (2695638481991924339): completed by first place in
/// [`OBJ02_EVENT`].
pub const OBJ02: u64 = 2_695_638_481_991_924_339;
/// `Obj02 Sprint Race`'s invitation (`build_05_obj02_pho_invite_01`, hash
/// 667443821, flat 181).
pub const OBJ02_INVITATION: &str = "gameplay/progression/messages/build_05_obj02_pho_invite_01";
/// `Obj02 Sprint Race`'s story event. Only this narrative variant carries
/// category 2894631710.
pub const OBJ02_EVENT: &str = "gameplay/gamemodes/sprint_race_038_nar";
/// `Obj05 Delay` (2534240594759337158): the 120 s timer after the sprint.
/// Held: the target-speed objective it activates is not built.
pub const OBJ05_DELAY: u64 = 2_534_240_594_759_337_158;

pub const CHAPTER: Chapter = Chapter {
    delays: &[OBJ02_DELAY],
    held_delays: &[OBJ05_DELAY],
    invitations: &[OBJ02_INVITATION],
    story_events: &[(OBJ02_EVENT, OBJ02)],
    ..Chapter::named(NAME)
};
