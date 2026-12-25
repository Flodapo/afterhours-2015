# Status: DRAFT (not approved)

Feature: Build 04 opens with Amy's first two sprints and the chapter-end garage movie

  # Evidence [OBSERVED, TRACED]: The installed build04 chapter gives Obj01 Delay a 10 s timer whose completion activates Obj01 Sprint race, whose activation sends Amy's invitation (hash 284735212, build_04_obj01_pho_invite_01). The official Amy Medium career capture (flow 21) shows that invitation added 10,088 ms after the Build 03 garage-movie completion.
  @STY-B04-001
  Scenario: After the Build 03 garage movie Amy invites the driver to the first Build 04 sprint
    Given the driver has watched the Build 03 garage movie
    When 10 seconds have passed
    Then the driver receives Amy's first Build 04 sprint invitation

  # Evidence [TRACED]: The installed Obj01 Sprint race result rule accepts any reported result of the narrative corex_sprintrace_02_nar (category 4107898652), only while the objective is active and its invitation has been read. Ordinary and Prestige variants of that sprint do not carry the story category.
  @STY-B04-002
  Scenario: Any finish of the first story sprint completes Amy's objective
    Given the driver has read Amy's first Build 04 sprint invitation
    When the driver finishes the first story sprint
    Then Amy's first Build 04 sprint objective is completed
    And a finish of the ordinary or Prestige version of that sprint leaves it open

  # Evidence [TRACED]: Completing Obj01 Sprint race activates the 10 s Obj02 Delay; its completion activates Obj02 Sprint race, whose activation sends Amy's next invitation (hash 1159089261, build_04_obj02_pho_invite_01).
  @STY-B04-003
  Scenario: Ten seconds after the first sprint Amy sends her next invitation
    Given the driver has completed Amy's first Build 04 sprint objective
    When 10 seconds have passed
    Then the driver receives Amy's second Build 04 sprint invitation

  # Evidence [TRACED]: The installed Obj02 Sprint race result rule accepts only first place in the narrative sprint_race_036_nar (category 4107898655), only while the objective is active and its invitation has been read. Ordinary and Prestige variants of that sprint do not carry the story category.
  @STY-B04-004
  Scenario: Only first place in the second story sprint completes Amy's objective
    Given the driver has read Amy's second Build 04 sprint invitation
    When the driver finishes the second story sprint in first place
    Then Amy's second Build 04 sprint objective is completed
    And a first place in the ordinary or Prestige version of that sprint, or a lower place in the story one, leaves it open

  # Evidence [TRACED]: Completing Obj02 Sprint race activates the 30 s FMV Delay (2682560153552695238); its completion activates BuildFMV05 (2341240235654974069). BuildFMV05's out-driving sender build_04_pho_invitefmv_01 (hash 1451880286, manager 113) sends after 30 s of driving. The invitation is not a direct IsActive sender.
  @STY-B04-005
  Scenario: Thirty seconds after the second sprint Amy's garage invitation can follow
    Given the driver has completed Amy's second Build 04 sprint objective
    When 30 seconds have passed
    Then Build 04's garage-movie objective is active
    And after 30 seconds of driving the driver receives Amy's Build 04 garage invitation

  # Evidence [TRACED]: installed build04 composite: sequence cinematics/build05statedemogaragecompositestatesequence, Enabled main ghost field 189, native end entity 1 event 13377931, completion entity 85 event 21758796. What BuildFMV05's completion activates is Build 05's first delay, covered by the draft build-05-sprint feature.
  @STY-B04-006
  Scenario: Reading the garage invitation lets Build 04's garage movie complete the chapter-end objective
    Given the driver has read Amy's Build 04 garage invitation and Build 04's garage-movie objective is active
    When the driver enters the garage
    Then the server starts Build 04's garage movie
    And the movie ends on the game's native end and completes on entity 85's completion signal
