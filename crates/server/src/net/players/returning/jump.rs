// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jump to Garage: the garage entry a driver picks on the phone, in the pause
//! menu or on the garage's map icon, from anywhere in free roam.
//!
//! OBSERVED (seven official jumps, `specs/proposals/map-travel-destinations.md`
//! section 4): the client sends one message, the return signal of its Alive
//! logic (`GarageLogic::return_confirmation`), with no request before it. The
//! host answers 0.13 s later with the garage car, the loading presentation
//! and the end of the driving logic, and about 1.1 s after that with the
//! participant's garage states. There is no entry cinematic and no teleport.
//! That is a zone return (`super`) without its first half, so the same
//! production steps do it.
//!
//! The same signal confirms a return already under way (`PendingReturn`),
//! which takes it first.
use super::*;

/// World ms from the signal to the garage car (official 0.13 s, mro-easy
/// 3219.051 to 3219.183 s).
pub(super) const STAGING_DELAY_MS: u64 = 100;
/// World ms from the signal to the garage states (official 1.23 s, mro-easy
/// 3219.051 to 3220.281 s).
pub(super) const COMPLETION_DELAY_MS: u64 = 1_200;
/// World ms from a loaded garage to the end of its loading screen. INFERRED:
/// the official client answered its waiting sequence 9.5 s after the
/// sequence was created (mro-easy 3219.183 to 3228.722 s), which the 16 s of
/// a session's first garage load rule out and the 8 s of both prologue
/// garage loads fit, with the garage streamed in 1.5 s.
pub(super) const READY_DELAY_MS: u64 = nfs_world::sequences::INTRO_FIRST_READY_MS;

/// A jump the server accepted.
#[derive(Clone, Debug)]
pub(in crate::net::players) struct Jump {
    participant: u16,
    requested_ms: u64,
    /// The calls that leave free roam, once the garage car is staged. Before
    /// that nothing has changed and the driver still drives.
    staged: Option<Vec<HostRpc>>,
}

/// What one step of a jump did.
enum Step {
    /// A queue has no room; the next tick tries again.
    NoRoom,
    Staged(Vec<HostRpc>),
    /// The jump is complete, or was withdrawn before it changed anything.
    Over,
}

/// The state after the world car went and the garage began to load.
struct Completion {
    players: Players,
    population: Population,
    participants: nfs_world::participants::Lifecycle,
    sequences: nfs_world::sequences::Sequences,
    arrivals: Option<Arrivals>,
    presence: nfs_world::garage::presence::Presence,
    spawn_points: nfs_world::spawn_points::SpawnPoints,
    crashes: Option<nfs_world::crash::Crashes>,
    world_cars: BTreeMap<u16, (u16, bool)>,
    entries: Vec<Entry>,
    removed: u16,
}

impl PlayerListener {
    /// The participant whose client reports the return signal, whatever its
    /// state: the message is this server's to answer.
    pub(in crate::net::players) fn garage_jump_signal(
        &self,
        players: &Players,
        ghosts: &BTreeMap<u16, BTreeMap<u16, u16>>,
        message: &nfs_world::logic::Message,
    ) -> Option<u16> {
        let nfs_world::logic::Message::Reached {
            target,
            event,
            player,
        } = message
        else {
            return None;
        };
        let logic = self.logic.as_deref()?;
        ghosts.iter().find_map(|(&participant, live)| {
            // Without a live Alive logic there is no signal to match.
            let expected = logic.return_confirmation(players, live).ok().flatten()?;
            (expected.target == *target
                && expected.event() == *event
                && players.local_slot(HOST_SELECTOR as u8, self.persona, participant)
                    == Some(*player))
            .then_some(participant)
        })
    }

    /// Take a jump the client asked for. A race, a pursuit or an activity
    /// that holds the driver keeps it, as it keeps a map travel.
    pub(in crate::net::players) fn request_garage_jump(&mut self, participant: u16) {
        // The client repeats its signal until the driving logic goes.
        if self
            .garage_jumps
            .iter()
            .any(|j| j.participant == participant)
            || self
                .pending_returns
                .iter()
                .any(|r| r.participant == participant)
        {
            return;
        }
        if !self.garage_jump_allowed(participant) {
            tracing::info!(
                participant,
                stage = ?self.participants.stage(participant),
                pursued = self.pursuit.holds_racer(participant),
                "jump to the garage not available now; the driver keeps driving"
            );
            return;
        }
        self.garage_jumps.push(Jump {
            participant,
            requested_ms: self.world_ms,
            staged: None,
        });
        self.return_trace_until = self.world_ms.saturating_add(RETURN_TRACE_MS);
        tracing::info!(participant, "jump to the garage requested from free roam");
    }

    fn garage_jump_allowed(&self, participant: u16) -> bool {
        self.map_travel_allowed(
            &self.event_state,
            &self.participants,
            &self.pursuit,
            participant,
        )
    }

    /// Run the due steps of the accepted jumps (world ms).
    pub(super) fn advance_garage_jumps(&mut self, world_ms: u64) {
        let mut index = 0;
        while index < self.garage_jumps.len() {
            let jump = self.garage_jumps[index].clone();
            let delay = match jump.staged {
                None => STAGING_DELAY_MS,
                Some(_) => COMPLETION_DELAY_MS,
            };
            if world_ms < jump.requested_ms.saturating_add(delay) {
                index += 1;
                continue;
            }
            let step = match &jump.staged {
                None => self.stage_jump(jump.participant),
                Some(leaving) => self.complete_jump(jump.participant, leaving),
            };
            match step {
                Ok(Step::NoRoom) => index += 1,
                Ok(Step::Staged(leaving)) => {
                    self.garage_jumps[index].staged = Some(leaving);
                    index += 1;
                }
                Ok(Step::Over) => {
                    self.garage_jumps.remove(index);
                }
                Err(error) => {
                    tracing::warn!(
                        participant = jump.participant,
                        ?error,
                        staged = jump.staged.is_some(),
                        "jump to the garage failed and is dropped"
                    );
                    self.garage_jumps.remove(index);
                }
            }
        }
    }

    /// The first step: the garage car and the loading presentation take the
    /// place of the driving logic.
    fn stage_jump(&mut self, participant: u16) -> Result<Step, replication::Error> {
        if !self.garage_jump_allowed(participant) {
            tracing::info!(
                participant,
                stage = ?self.participants.stage(participant),
                "jump to the garage withdrawn: something else took the driver"
            );
            return Ok(Step::Over);
        }
        let (Some(population), Some(inventory), Some(content), Some(returns)) = (
            self.population.as_ref(),
            self.inventory.as_ref(),
            self.vehicles.as_deref(),
            self.returns.as_ref(),
        ) else {
            return Err(replication::Error::Unsupported);
        };
        let mut players = self.players.clone();
        let mut population = population.clone();
        let mut returns = returns.clone();
        let mut ghosts = self.logic_ghosts.clone();
        let mut participants = self.participants.clone();
        let Outcome::Advanced(leaving) = participants.jump_to_garage(participant) else {
            return Err(replication::Error::Shape);
        };
        let leaving: Vec<HostRpc> = leaving.into_iter().map(HostRpc::Participant).collect();
        let owner = self.owner_of(participant);
        returns.reset(&players, owner)?;
        let staged = population.prepare_return(
            &mut players,
            crate::vehicle_content::population::Owner {
                connection: owner.connection,
                persona: owner.persona,
                participant,
            },
            inventory.clone(),
            &content.vehicles,
            &content.layout,
        )?;
        let produced = Self::arrive_logic(
            self.logic.as_deref(),
            Which::Jumped,
            &mut players,
            participant,
            &mut ghosts,
        )?;
        let mut records = produced.records;
        records.extend(staged.records);
        records.extend(players.actor_arriving(owner.connection, owner.persona, participant)?);
        let mut entries = Self::garage_entries(
            records,
            produced.deleted,
            produced.events.into_iter().map(HostRpc::Event).collect(),
        )?;
        // The car's slot is announced after its creation.
        if !staged.bindings.is_empty() {
            entries.push((
                empty_section(),
                staged.bindings.into_iter().map(HostRpc::Vehicle).collect(),
            ));
        }
        // What the second step will do must work before the first one changes
        // anything: there is no way back to the road from between them.
        self.jump_completion(&players, &population, &participants, participant, &leaving)?;
        if entries.len() > MAX_PENDING.saturating_sub(self.outbound.entries.len())
            || staged.messages.len() > MAX_PENDING.saturating_sub(self.pending_content.len())
        {
            return Ok(Step::NoRoom);
        }
        self.players = players;
        self.population = Some(population);
        self.returns = Some(returns);
        self.logic_ghosts = ghosts;
        self.participants = participants;
        self.pending_content.extend(staged.messages);
        self.queue_entries(entries);
        tracing::info!(
            participant,
            "jump to the garage: garage car and loading presentation queued"
        );
        Ok(Step::Staged(leaving))
    }

    /// The second step: the participant's states move into the garage, the
    /// world car goes and the client is asked to report the garage loaded.
    fn complete_jump(
        &mut self,
        participant: u16,
        leaving: &[HostRpc],
    ) -> Result<Step, replication::Error> {
        let population = self
            .population
            .as_ref()
            .ok_or(replication::Error::Unsupported)?;
        let done = self.jump_completion(
            &self.players,
            population,
            &self.participants,
            participant,
            leaving,
        )?;
        if done.entries.len() > MAX_PENDING.saturating_sub(self.outbound.entries.len()) {
            return Ok(Step::NoRoom);
        }
        self.players = done.players;
        self.population = Some(done.population);
        self.participants = done.participants;
        self.sequences = Some(done.sequences);
        self.arrivals = done.arrivals;
        self.garage_presence = done.presence;
        self.spawn_points = done.spawn_points;
        self.crashes = done.crashes;
        self.world_cars = done.world_cars;
        self.world_car_taken(participant, done.removed);
        self.queue_entries(done.entries);
        tracing::info!(
            participant,
            world_car = done.removed,
            "jump to the garage: world car removed; garage loading begins"
        );
        Ok(Step::Over)
    }

    fn jump_completion(
        &self,
        players: &Players,
        population: &Population,
        participants: &nfs_world::participants::Lifecycle,
        participant: u16,
        leaving: &[HostRpc],
    ) -> Result<Completion, replication::Error> {
        let (Some(inventory), Some(content), Some(sequences)) = (
            self.inventory.as_ref(),
            self.vehicles.as_deref(),
            self.sequences.as_ref(),
        ) else {
            return Err(replication::Error::Unsupported);
        };
        let owner = self.owner_of(participant);
        let mut players = players.clone();
        let mut population = population.clone();
        let mut participants = participants.clone();
        let mut sequences = sequences.clone();
        let mut arrivals = self.arrivals.clone();
        let mut presence = self.garage_presence.clone();
        let mut spawn_points = self.spawn_points.clone();
        let mut crashes = self.crashes.clone();
        let mut world_cars = self.world_cars.clone();
        let records: Vec<_> = players
            .bind_player_vehicle(owner.connection, owner.persona, participant, None)?
            .into_iter()
            .collect();
        let removed = population.finish_return(
            &mut players,
            crate::vehicle_content::population::Owner {
                connection: owner.connection,
                persona: owner.persona,
                participant,
            },
            inventory,
            &content.layout,
        )?;
        if world_cars.remove(&removed).is_none() {
            return Err(replication::Error::UnknownObject);
        }
        sequences.reset(&players, owner)?;
        if let Some(arrivals) = &mut arrivals {
            arrivals.reset(&players, owner)?;
        }
        if let Some(crashes) = &mut crashes {
            crashes.discard_pending(participant);
            crashes.retire(participant)?;
        }
        let mut calls = leaving.to_vec();
        calls.extend(Self::garage_states(
            &mut participants,
            &players,
            &mut presence,
            self.roles.as_ref(),
            owner,
        )?);
        let mut entries = with_world_car_revoke(
            Self::garage_entries(records, vec![removed], calls)?,
            removed,
            Self::garage_entry_revoke(
                &mut spawn_points,
                &world_cars,
                participant,
                "jump to the garage",
            )?,
        )?;
        let waiting = sequences
            .start_with_delay(&mut players, owner, READY_DELAY_MS)?
            .ok_or(replication::Error::Shape)?;
        entries.extend(
            split_scenes(vec![waiting], nfs_world::application::OUTBOUND_FRAME_BITS)?
                .into_iter()
                .map(|section| (section, Vec::new())),
        );
        Ok(Completion {
            players,
            population,
            participants,
            sequences,
            arrivals,
            presence,
            spawn_points,
            crashes,
            world_cars,
            entries,
            removed,
        })
    }

    fn owner_of(&self, participant: u16) -> Owner {
        Owner {
            connection: HOST_SELECTOR as u8,
            persona: self.persona,
            participant,
        }
    }
}
