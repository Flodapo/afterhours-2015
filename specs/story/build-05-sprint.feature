# Status: DRAFT (not approved)

Feature: Build 05 opens with Amy's first sprint

  # Evidence [TRACED]: Completing BuildFMV05 activates the 120 s Obj02 Delay (2675756082917878280) on the installed build05 chapter; its completion activates Obj02 Sprint Race, whose activation sends Amy's invitation (hash 667443821, flat 181, build_05_obj02_pho_invite_01).
  @STY-B05-001
  Scenario: Two minutes after the Build 04 garage movie Amy invites the driver to the first Build 05 sprint
    Given the driver has watched the Build 04 garage movie
    When 120 seconds have passed
    Then the driver receives Amy's first Build 05 sprint invitation

  # Evidence [TRACED]: The installed Obj02 Sprint Race result rule accepts only first place in the narrative sprint_race_038_nar (category 2894631710), only while the objective is active and its invitation has been read. Ordinary and Prestige variants of that sprint do not carry the story category.
  @STY-B05-002
  Scenario: Only first place in the story sprint completes Amy's Build 05 objective
    Given the driver has read Amy's first Build 05 sprint invitation
    When the driver finishes the story sprint in first place
    Then Amy's Build 05 sprint objective is completed
    And a first place in the ordinary or Prestige version of that sprint, or a lower place in the story one, leaves it open
