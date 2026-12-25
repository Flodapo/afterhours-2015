# Status: DRAFT (not approved)
# Local rule. The game loads a car model when the server names it, and the
# server cannot take a model back. A frame that needs a missing model holds
# every later frame of the session.

Feature: Keep the world moving while the game loads a computer driver's car

  # Evidence [OBSERVED]: local play logs of 2026-12-15 and 2026-12-25. About nineteen models loaded in under 0.4 s each. Later ones took up to 31 s, and two never arrived: a race opponent's and a roaming rival's. Races, their exits and the garage stopped answering from then on.
  @AI-CAR-LOAD-001
  Scenario: A rival appears once the game has its car model
    Given a rival is due near the driver and the game has not loaded its car model
    When the server prepares that rival
    Then it asks the game for the model and sends nothing that needs it
    When the game reports the model loaded
    Then the rival appears in its own car

  # Evidence [OBSERVED]: the same logs; the twentieth to twenty-second model of a session were the slow ones.
  @AI-CAR-LOAD-002
  Scenario: Rivals share loaded cars once the session has asked for enough models
    Given the session has asked the game for as many car models as rivals may use
    When a rival with another car model is due near the driver
    Then it appears in a car model the game has already loaded
    And the server asks the game for no further model

  # Evidence [CONSTRUCTED]: the rule of AI-CAR-LOAD-001 for the police. The installed dispatchers assign Crown Victorias and Chargers to their officers.
  @AI-CAR-LOAD-003
  Scenario: An officer keeps its post while the game loads its police car
    Given a police officer is due near the driver and the game has not loaded its police car
    When the server prepares that officer
    Then it asks the game for the model and the officer keeps its post
    When the game reports the model loaded
    Then the officer appears in its assigned police car

  # Evidence [OBSERVED]: local play log of 2026-12-15, circuit 005: the third race of a session began before its last opponent's model had loaded and could be neither finished nor left.
  @AI-CAR-LOAD-004
  Scenario: An accepted race starts once its opponents' cars are loaded
    Given the driver accepts a race and the game has not loaded its opponents' car models
    When the server prepares the race
    Then it asks the game for the models and the driver stays in free roam
    When the game reports the models loaded
    Then the race starts with every opponent in its own car

  # Evidence [OBSERVED]: the same logs; one model took 31 s and another never arrived.
  @AI-CAR-LOAD-005
  Scenario: A race does not wait for a car that stays away
    Given the driver accepted a race and one opponent's car model has not arrived in the time a start waits
    When another car model is loaded
    Then the race starts and that opponent drives a loaded car under its own name

  # Evidence [CONSTRUCTED]: local rule. An ordinary installed race has 16 to 28 eligible racers for its places, so there is a choice.
  @AI-CAR-LOAD-006
  Scenario: A later race uses racers whose cars are already loaded
    Given the session has asked the game for as many car models as race opponents may use
    When the driver accepts a race with eligible racers whose cars are loaded
    Then the race starts at once with those racers in their own cars
    And the server asks the game for no further model

  # Evidence [CONSTRUCTED]: local rule; an official start does not wait.
  @AI-CAR-LOAD-007
  Scenario: Leaving the start withdraws a race that still waits for cars
    Given the driver accepted a race that still waits for its opponents' cars
    When the driver leaves free roam and the cars arrive afterwards
    Then the race does not start
