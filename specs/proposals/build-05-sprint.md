# Build 05: Amy's first sprint after the Build 04 garage movie

Proposed for the owner's approval as a new feature file, `specs/story/build-05-sprint.feature`
(not written as an approved spec: a new feature is a DRAFT until approved). No approved or draft
file is changed. The draft `specs/story/build-04-sprints.feature` (STY-B04-006) ends at
Build 04's garage movie.

Reason: `BuildFMV05`'s completion activates Build 05's 120 s `Obj02 Delay`. Without that timer
the chapter cannot advance. This batch runs the delay, sends `build_05_obj02_pho_invite_01`,
prepares `sprint_race_038_nar`, and completes `Obj02 Sprint Race` only on first place.

Not built in this batch: the 120 s `Obj05 Delay` the sprint's completion activates, and the
`Obj05 Target speed` objective it activates. The production result reader refuses that
objective, so the delay stays held. The completion wiring is recorded in
`specs/proposals/build-05-target-speed.md`.

Evidence: the installed `missionchapters/build05` graph, read through the production
objective-result and delay readers. Official outcomes for this sprint are not recorded in
this checkout.

Unresolved for owner review: none beyond the held target-speed step.
