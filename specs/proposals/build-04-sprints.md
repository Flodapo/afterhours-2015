# Build 04: Amy's two sprints and the chapter-end garage movie

Proposed for the owner's approval as a new feature file, `specs/story/build-04-sprints.feature`
(not written as an approved spec: a new feature is a DRAFT until approved). No approved or draft
file is changed. The draft `specs/story/build-03-dual-race.feature` (STY-B3D-006) covers only
Amy's first Build 04 invitation (681) ten seconds after the Build 03 garage movie.

Reason: invitation 681 is sent, but `Obj01 Sprint race` had no prepared story event, so the
chapter could not advance. This batch prepares `corex_sprintrace_02_nar` for that objective
(any reported result), runs the 10 s `Obj02 Delay`, sends `build_04_obj02_pho_invite_01`,
prepares `sprint_race_036_nar`, and completes `Obj02 Sprint race` only on first place.
After that it runs the 30 s `FMV Delay`, sends the out-driving invitation
`build_04_pho_invitefmv_01` after 30 s of driving, and attaches Build 04's garage composite
video mission so entering the garage can complete `BuildFMV05`.

Not built in this batch: the objective `BuildFMV05`'s completion activates (Build 05's
120 s `Obj02 Delay`). That next step is the draft `specs/story/build-05-sprint.feature`.

Evidence: the installed `missionchapters/build04` graph, read through the production
objective-result, delay, out-driving and composite readers. Official Amy Medium flow 21
recorded invitation 681 after the Build 03 movie; later official outcomes for the two
sprints and the Build 04 garage movie are not recorded in this checkout.

Unresolved for owner review: whether a lost first sprint should still advance (the installed
rule accepts any reported result), matching the authored content.
