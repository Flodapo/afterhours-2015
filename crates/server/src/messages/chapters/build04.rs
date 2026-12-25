// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! build04 (Amy, Build 04): the chapter start after the Build 03 garage
//! movie, through Amy's first two Build 04 sprints and the chapter-end
//! garage movie (#409).
//!
//! READ, installed `gameplay/progression/missionchapters/build04`
//! (production readers): BuildFMV04's completion activates [`OBJ01_DELAY`],
//! a 10 s world-time timer, whose completion activates [`OBJ01`], whose
//! `IsActive` sends [`OBJ01_INVITATION`] (manager 113, hash 284735212).
//! [`OBJ01`] completes on any reported result of the narrative
//! `corex_sprintrace_02_nar` (details #28, category 4107898652) while the
//! objective is active and 681 has been read. That completion activates
//! [`OBJ02_DELAY`], a 10 s timer, whose completion activates [`OBJ02`],
//! whose `IsActive` sends [`OBJ02_INVITATION`] (manager 113, hash
//! 1159089261). [`OBJ02`] completes only on first place in the narrative
//! `sprint_race_036_nar` (details #27, category 4107898655,
//! `positionscoretag == 1`) while the objective is active and that
//! invitation has been read.
//!
//! After the second sprint (READ, installed graph and out-driving reader):
//! [`OBJ02`]'s completion activates [`FMV_DELAY`], a 30 s timer, whose
//! completion activates [`BUILD_FMV05`]. That objective's out-driving
//! sender [`FMV_INVITATION`] (hash 1451880286, manager 113) sends after
//! 30 s of driving. Reading it enables Build 04's garage composite video
//! mission (sequence `build05statedemogaragecompositestatesequence`,
//! `Enabled` field 189, native end entity 1 event 13377931, completion
//! entity 85 event 21758796; `messages::OUT_DRIVING_COMPOSITES`). The
//! invitation is an out-driving sender, not a direct `IsActive` invitation.
//!
//! OBSERVED, official `Career - Amy - Medium` flow 21
//! (`r37/build03-lane/third-capture.json`, `check_third_capture.py`): the
//! client's Build 03 movie completion (entity 79, event 21758796) at
//! 2,686,616 ms, then flat 681 added at row 138631, 10,088 ms later.
//!
//! `BuildFMV05`'s completion activates Build 05's 120 s `Obj02 Delay`
//! (`chapters::build05`); that chapter's first sprint is built there.
use super::Chapter;

const NAME: &str = "gameplay/progression/missionchapters/build04";

/// `Obj01` delay (0x270a5704593396bd): the 10 s timer after Build 03's
/// garage movie.
pub const OBJ01_DELAY: u64 = 0x270a_5704_5933_96bd;
/// The objective (0x228dbcc9dd2ddd6c) whose activation sends
/// [`OBJ01_INVITATION`].
pub const OBJ01: u64 = 0x228d_bcc9_dd2d_dd6c;
/// Official flat 681 (`build_04_obj01_pho_invite_01`, hash 284735212).
pub const OBJ01_INVITATION: &str = "gameplay/progression/messages/build_04_obj01_pho_invite_01";
/// `Obj01 Sprint race`'s story event. Only this narrative variant carries
/// category 4107898652.
pub const OBJ01_EVENT: &str = "gameplay/gamemodes/corex_sprintrace_02_nar";
/// `Obj02 Delay` (2484388747740154721): the 10 s timer after the first
/// sprint.
pub const OBJ02_DELAY: u64 = 2_484_388_747_740_154_721;
/// `Obj02 Sprint race` (2730773353479766353): completed by first place in
/// [`OBJ02_EVENT`].
pub const OBJ02: u64 = 2_730_773_353_479_766_353;
/// `Obj02 Sprint race`'s invitation (`build_04_obj02_pho_invite_01`, hash
/// 1159089261).
pub const OBJ02_INVITATION: &str = "gameplay/progression/messages/build_04_obj02_pho_invite_01";
/// `Obj02 Sprint race`'s story event. Only this narrative variant carries
/// category 4107898655.
pub const OBJ02_EVENT: &str = "gameplay/gamemodes/sprint_race_036_nar";
/// `FMV Delay` (2682560153552695238): the 30 s timer after the second
/// sprint; its completion activates [`BUILD_FMV05`].
pub const FMV_DELAY: u64 = 2_682_560_153_552_695_238;
/// BuildFMV05 (2341240235654974069): Build 04's garage-movie objective,
/// completed by the composite video mission the out-driving invitation
/// enables (completion entity 85 event 21758796).
pub const BUILD_FMV05: u64 = 2_341_240_235_654_974_069;
/// The out-driving garage invitation (`build_04_pho_invitefmv_01`, hash
/// 1451880286).
pub const FMV_INVITATION: &str = "gameplay/progression/messages/build_04_pho_invitefmv_01";

pub const CHAPTER: Chapter = Chapter {
    delays: &[OBJ01_DELAY, OBJ02_DELAY, FMV_DELAY],
    invitations: &[OBJ01_INVITATION, OBJ02_INVITATION],
    // The garage FMV invitation, registered only with build04's composite
    // video mission (`messages::OUT_DRIVING_COMPOSITES`).
    out_driving: &[FMV_INVITATION],
    story_events: &[(OBJ01_EVENT, OBJ01), (OBJ02_EVENT, OBJ02)],
    ..Chapter::named(NAME)
};
