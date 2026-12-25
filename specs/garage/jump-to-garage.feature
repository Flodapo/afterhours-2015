# Status: DRAFT (not approved)

Feature: Jumping to the garage from the phone, the pause menu or the map

  # Evidence [OBSERVED]: seven official jumps, listed with their steps in specs/proposals/map-travel-destinations.md section 4. Local play logs of 2026-12-15 hold the same message five times, sent far from the garage and at its entrance, and never answered.
  @GAR-JUMP-001
  Scenario: Jump to Garage enters the garage without driving to it
    Given the driver is in free roam with their car, outside the garage zone
    When the client reports the garage return signal with no return pending
    Then the server begins the garage entry with the waiting sequence
    And the driver reaches the customization screen with the active garage car

  # Evidence [CONSTRUCTED]: local rule; the return by the entrance (GAR-RET-001) also repeats within a session.
  @GAR-JUMP-002
  Scenario: The driver can take the car out and jump back again
    Given the driver has jumped to the garage and reached the customization screen
    When the driver takes the car out and jumps to the garage again
    Then the driver reaches the customization screen with the same car

  # Evidence [CONSTRUCTED]: local rule. Map travel is closed in the same situations (PUR-CHOICE-001).
  @GAR-JUMP-003
  Scenario Outline: A race or a pursuit keeps the driver on the road
    Given the driver is in <situation>
    When the client reports the garage return signal
    Then the driver keeps driving the same car in <situation>

    Examples:
      | situation |
      | a race    |
      | a pursuit |

  # Evidence [CONSTRUCTED]: local rule; there is no way back to the road once the driving display is gone.
  @GAR-JUMP-004
  Scenario: A jump the server cannot carry out leaves the driver on the road
    Given the driver is in free roam and the server cannot load the garage for them
    When the client reports the garage return signal with no return pending
    Then nothing changes and the driver keeps driving
