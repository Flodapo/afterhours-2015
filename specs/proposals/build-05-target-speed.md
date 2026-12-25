# Build 05: Amy's target-speed objective

Owner review of the next Build 05 step after the draft
`specs/story/build-05-sprint.feature`. No spec is approved or edited here.
The chapter currently holds the 120 s `Obj05 Delay` so the session does not
invite a trial it cannot complete.

## What the installation shows

READ, installed `gameplay/progression/missionchapters/build05` and
`gameplay/progression/missionprefabs/id_build05_obj05_desc`, plus the
English text database of the supported build:

- `Obj02 Sprint Race` completing activates `Obj05 Delay` (120 s). That
  delay completing activates `Obj05 Target speed` (2807847125616124225).
- `Obj05 Target speed` `IsActive` sends `build_05_obj05_pho_invite_01`
  (hash 1546397806, manager 113).
- The objective description is `Hit {0:s}`. The prefab float is
  89.40799713134766 m/s, which is 200 mph.
- CompareFloat #40 takes A from the length of
  `RaceVehiclePhysicsQuery` #74's velocity and B from that float.
- `Obj05 Target speed` `Complete` is wired from CompareFloat #40's
  `A<=B` event (2088725063). The same event also enters
  `gatebyproperty` #18, whose Bool is the objective's `IsActive`.
- Build 02's `Obj02 Time Trial + target speed` uses CompareFloat `A>=B`
  (2088727237) behind an EventAndGate with the trial result. Build 05
  has no such gate and no result reporter on this objective.
- The production result reader therefore refuses `Obj05 Target speed`
  (`unsupported objective result reporter policy`).

The later Build 05 steps are readable once this objective can complete:
`Obj03 Delay` (120 s), `Obj03 TimeTrial` (first place in
`drag_time_trial_001_nar`), `Obj06 Delay` (60 s), `Obj06 Time Attack`
(any result of `timeattack_015_nar`), then the 120 s `FMV Delay` and
`BuildFMV06`. Those steps stay unreachable while `Obj05 Delay` is held.

## Why this is held

The description asks the driver to hit 200 mph. Completing when speed is
at or below 200 mph would finish the objective for a standing or ordinary
drive. Completing when speed is at or above 200 mph would match the
description and Build 02's speed comparison, and would disagree with the
installed `A<=B` wire.

No official capture of this objective's completion is recorded in this
checkout.

## Question for the owner

Which completion should the server use for `Obj05 Target speed`?

1. The installed Complete wire: CompareFloat `A<=B` on the car's speed
   against 89.408 m/s, while the objective is active.
2. The description and Build 02 pattern: the car's speed reaches at least
   89.408 m/s while the objective is active.
3. Hold the step until an official completion is observed.
