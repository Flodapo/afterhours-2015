// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An accepted event start and its opponents' cars.
//!
//! The driver's accept chooses the opponents and asks the client for the car
//! models it does not have (`vehicle_content::models`). The event starts once
//! the client has loaded them, so no frame of the start waits for a model:
//! such a frame holds every later one of the session, the race and its exit
//! included. A client with room loads a full grid in well under a second.
//!
//! An ordinary event has 16 to 28 eligible racers for its 1 to 7 places
//! (READ, installed events). While the session may ask for more models the
//! grid is the native one; after that it is filled with eligible racers whose
//! cars the client has. A story race names its racers, and those may ask for
//! more models than others. A racer that still has no car drives another
//! racer's. With no car loaded at all the start keeps waiting and the driver
//! keeps driving.
use super::*;
use crate::{
    event_ai::{Selection, StandIn},
    vehicle_content::models::{Claim, Model},
};
use nfs_content::rivals::Persona;

/// How long an accepted start waits for the opponents' own cars before the
/// late ones get a stand-in.
pub(super) const PATIENCE_MS: u64 = 6_000;

/// A start the driver accepted, waiting for its opponents' cars.
#[derive(Clone, Debug)]
pub(super) struct Starting {
    event: u32,
    since_ms: u64,
    selections: Vec<Selection>,
    /// The log has said that no car has arrived.
    warned: bool,
}

/// The opponents an event starts with.
#[derive(Clone, Debug, Default)]
pub(super) struct Chosen {
    pub selections: Vec<Selection>,
    /// Cars of racers that cannot have their own, by car key.
    pub stand_ins: BTreeMap<u64, StandIn>,
}

impl PlayerListener {
    /// The driver accepted `content`'s start.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn event_accept(
        &self,
        content: &event_logic::Content,
        players: &mut Players,
        state: &mut State,
        suspended: &mut BTreeSet<u16>,
        participant: u16,
        now_ms: u64,
        now: f64,
        out: &mut Out,
    ) -> Result<(), replication::Error> {
        // The client repeats its accept until the start area goes.
        if state.starting.contains_key(&participant) || !self.event_startable(content, participant)
        {
            return Ok(());
        }
        let selections = self.choose_opponents(content, state, out)?;
        state.starting.insert(
            participant,
            Starting {
                event: content.record_id(),
                since_ms: now_ms,
                selections,
                warned: false,
            },
        );
        self.event_begin(
            content,
            players,
            state,
            suspended,
            participant,
            now_ms,
            now,
            out,
        )
    }

    /// Start the accepted events whose opponents' cars have arrived.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn begin_accepted_events(
        &self,
        catalog: &Catalog,
        players: &mut Players,
        state: &mut State,
        suspended: &mut BTreeSet<u16>,
        now_ms: u64,
        now: f64,
        out: &mut Out,
    ) -> Result<(), replication::Error> {
        let waiting: Vec<(u16, u32)> = state
            .starting
            .iter()
            .map(|(&participant, starting)| (participant, starting.event))
            .collect();
        for (participant, event) in waiting {
            let content = catalog
                .get(event)
                .ok_or(replication::Error::UnknownObject)?;
            self.event_begin(
                content,
                players,
                state,
                suspended,
                participant,
                now_ms,
                now,
                out,
            )?;
        }
        Ok(())
    }

    fn event_startable(&self, content: &event_logic::Content, participant: u16) -> bool {
        self.event_available(content, participant)
            && self.participants.stage(participant)
                != Some(nfs_world::participants::Stage::Crashing)
    }

    #[allow(clippy::too_many_arguments)]
    fn event_begin(
        &self,
        content: &event_logic::Content,
        players: &mut Players,
        state: &mut State,
        suspended: &mut BTreeSet<u16>,
        participant: u16,
        now_ms: u64,
        now: f64,
        out: &mut Out,
    ) -> Result<(), replication::Error> {
        let Some(starting) = state.starting.get(&participant).cloned() else {
            return Ok(());
        };
        // Something else took the driver in the meantime.
        if !self.event_startable(content, participant)
            || state.restarts.contains_key(&participant)
            || state
                .entries
                .get(&participant)
                .is_none_or(|entry| entry.race.is_some())
        {
            state.starting.remove(&participant);
            tracing::info!(
                participant,
                event = content.event().game_mode_id,
                "accepted event start withdrawn while its opponents' cars loaded"
            );
            return Ok(());
        }
        let waited_ms = now_ms.saturating_sub(starting.since_ms);
        let Some(stand_ins) = self.opponent_cars(content, &starting.selections, waited_ms, out)?
        else {
            if waited_ms >= PATIENCE_MS
                && let Some(starting) = state.starting.get_mut(&participant)
                && !std::mem::replace(&mut starting.warned, true)
            {
                tracing::warn!(
                    participant,
                    event = content.event().game_mode_id,
                    waited_ms,
                    "accepted event start still waits: the client has loaded no car for its opponents"
                );
            }
            return Ok(());
        };
        state.starting.remove(&participant);
        if waited_ms > 0 || !stand_ins.is_empty() {
            tracing::info!(
                participant,
                event = content.event().game_mode_id,
                waited_ms,
                opponents = starting.selections.len(),
                stand_ins = stand_ins.len(),
                models = self
                    .population
                    .as_ref()
                    .map_or(0, |p| self.models.added(p.registrations())),
                "owned event starts with its opponents' cars loaded"
            );
        }
        self.event_start(
            content,
            players,
            state,
            suspended,
            participant,
            now_ms,
            now,
            &Chosen {
                selections: starting.selections,
                stand_ins,
            },
            out,
        )
    }

    /// Choose the opponents and ask for the models the client lacks.
    pub(super) fn choose_opponents(
        &self,
        content: &event_logic::Content,
        state: &mut State,
        out: &mut Out,
    ) -> Result<Vec<Selection>, replication::Error> {
        let Some(ai) = content.ai() else {
            return Ok(Vec::new());
        };
        if !self.models.reporting() {
            return state.ai_cursor.select(ai);
        }
        let mut registry = self.event_registry(out)?.clone();
        let mut messages = Vec::new();
        let selections = state.ai_cursor.select_where(ai, |persona, authored| {
            let claim = if authored {
                Claim::Authored
            } else {
                Claim::Opponent
            };
            Ok(
                match self
                    .models
                    .claim(&mut registry, ai.bundle(persona)?, claim)?
                {
                    Model::Ready => true,
                    Model::Loading(asked) => {
                        messages.extend(asked);
                        true
                    }
                    Model::Refused => false,
                },
            )
        })?;
        if !messages.is_empty() {
            out.messages.extend(messages);
            out.registrations = Some(registry);
        }
        Ok(selections)
    }

    /// The registrations as this pass has left them.
    fn event_registry<'a>(
        &'a self,
        out: &'a Out,
    ) -> Result<&'a crate::vehicle_content::registrations::Registry, replication::Error> {
        match &out.registrations {
            Some(registry) => Ok(registry),
            None => Ok(self
                .population
                .as_ref()
                .ok_or(replication::Error::Unsupported)?
                .registrations()),
        }
    }

    /// The stand-in cars the event can start with now, none when every
    /// opponent has its own; `None` while the start waits.
    pub(super) fn opponent_cars(
        &self,
        content: &event_logic::Content,
        selections: &[Selection],
        waited_ms: u64,
        out: &Out,
    ) -> Result<Option<BTreeMap<u64, StandIn>>, replication::Error> {
        let mut stand_ins = BTreeMap::new();
        let Some(ai) = content.ai().filter(|_| self.models.reporting()) else {
            return Ok(Some(stand_ins));
        };
        let registry = self.event_registry(out)?;
        let ready = |persona: &Persona| self.models.ready(registry, ai.bundle(persona)?);
        let personas = &ai.roster().personas;
        let (mut missing, mut driven) = (Vec::new(), BTreeSet::new());
        let mut loading = false;
        for selection in selections {
            let persona = &personas[selection.persona];
            if ready(persona)? {
                driven.insert(persona.preset.vehicle);
                continue;
            }
            // A registered model is on its way; any other was refused.
            loading |= registry
                .registered(ai.bundle(persona)?)
                .map_err(|_| replication::Error::Shape)?
                .is_some();
            missing.push(selection);
        }
        if missing.is_empty() {
            return Ok(Some(stand_ins));
        }
        if loading && waited_ms < PATIENCE_MS {
            return Ok(None);
        }
        // A car the grid already has is lent only when there is no other.
        let (shared, mut spare): (Vec<_>, Vec<_>) = self
            .loaded_cars(ai, registry)?
            .into_iter()
            .partition(|car| driven.contains(&car.provider.preset.vehicle));
        spare.extend(shared);
        if spare.is_empty() {
            return Ok(None);
        }
        for (selection, car) in missing.into_iter().zip(spare.iter().cycle()) {
            stand_ins.insert(selection.car_key, car.clone());
        }
        Ok(Some(stand_ins))
    }

    /// One racer's car of every loaded model, for another racer to drive:
    /// this event's racers first, then the roaming rivals, then the racers
    /// of all other events.
    fn loaded_cars(
        &self,
        ai: &crate::event_ai::Content,
        registry: &crate::vehicle_content::registrations::Registry,
    ) -> Result<Vec<StandIn>, replication::Error> {
        let mut seen = BTreeSet::new();
        let mut unseen = |persona: &Persona| -> Result<bool, replication::Error> {
            Ok(seen.insert(persona.preset.vehicle)
                && self.models.ready(registry, ai.bundle(persona)?)?)
        };
        let mut cars = Vec::new();
        for (index, persona) in ai.roster().personas.iter().enumerate() {
            if unseen(persona)? {
                cars.extend(ai.stand_in(index));
            }
        }
        for car in self.rival_content.iter().flat_map(|c| c.stand_ins()) {
            if unseen(&car.provider)? {
                cars.push(car);
            }
        }
        let others = self
            .events
            .iter()
            .flat_map(|catalog| catalog.iter())
            .filter_map(|content| content.ai());
        for other in others {
            for (index, persona) in other.roster().personas.iter().enumerate() {
                if unseen(persona)? {
                    cars.extend(other.stand_in(index));
                }
            }
        }
        Ok(cars)
    }
}
