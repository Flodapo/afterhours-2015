// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prepared event opponents and transactional grid creation. The event lifecycle
//! supplies persona selection and spawn keys, then owns membership and goals.
use crate::vehicle_content::{self, registrations};
use nfs_content::events::ai::{Completion, Roster};
use nfs_world::{
    content::Message,
    items::{Collection, Guid},
    participants::HostRpc,
    replication::{
        Error, Record,
        players::{Players, ai},
        vehicle,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

mod commands;
pub use commands::Commands;
pub mod navigation;

/// Separate from ambient-traffic and roaming-racer keys, including slot keys.
pub(crate) const KEY_START: u64 = 1 << 48;

/// Portable ordering for the native provider's shared cyclic cursor. Content
/// ordinals replace native pointer order; captured selections are not replayed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cursor {
    next: u64,
    persona: usize,
}

impl Cursor {
    pub fn select(&mut self, content: &Content) -> Result<Vec<Selection>, Error> {
        self.select_where(content, |_, _| Ok(true))
    }

    /// [`Self::select`], passing over racers `available` refuses: it is asked
    /// in the native order until it accepts one, with whether the event has
    /// no racer to spare for the place (a story race that names its racers).
    /// A place where it accepts nobody takes the racer the native order gives
    /// it.
    pub fn select_where(
        &mut self,
        content: &Content,
        mut available: impl FnMut(&nfs_content::rivals::Persona, bool) -> Result<bool, Error>,
    ) -> Result<Vec<Selection>, Error> {
        let mut next = self.clone();
        let mut chosen = BTreeSet::new();
        let mut selections = Vec::new();
        for spawn in &content.roster.spawns {
            let order: Vec<usize> = (0..spawn.personas.len())
                .map(|offset| (next.persona + offset) % spawn.personas.len())
                .filter(|&index| !chosen.contains(&spawn.personas[index]))
                .collect();
            let mut selected = *order.first().ok_or(Error::Bound)?;
            for &index in &order {
                let persona = &content.roster.personas[spawn.personas[index]];
                if available(persona, spawn.personas.len() <= content.roster.spawns.len())? {
                    selected = index;
                    break;
                }
            }
            let persona = spawn.personas[selected];
            chosen.insert(persona);
            next.persona = (selected + 1) % spawn.personas.len();
            let key = KEY_START.checked_add(next.next).ok_or(Error::Bound)?;
            if key > u64::MAX / 512 - 1 {
                return Err(Error::Bound);
            }
            next.next += 1;
            selections.push(Selection {
                persona,
                slot_key: key,
                car_key: key,
            });
        }
        *self = next;
        Ok(selections)
    }
}

#[derive(Clone, Debug)]
pub struct Content {
    roster: Roster,
    vehicles: vehicle_content::Content,
    presets: Vec<Arc<Collection>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selection {
    pub persona: usize,
    pub slot_key: u64,
    pub car_key: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Member {
    pub selection: Selection,
    pub ids: ai::Ids,
    /// The car it drives: its persona's, or a stand-in's.
    pub vehicle: Guid,
}

/// The car a racer drives when the client cannot be given its own
/// (`vehicle_content::models`): that of another racer.
#[derive(Clone, Debug)]
pub struct StandIn {
    pub provider: nfs_content::rivals::Persona,
    pub preset: Arc<Collection>,
}

#[derive(Clone, Debug)]
pub struct Racers {
    pub members: Vec<Member>,
    pub authority: vehicle::authority::Registry,
}

pub struct Created {
    pub racers: Racers,
    pub messages: Vec<Message>,
    pub records: Vec<Record>,
    pub calls: Vec<HostRpc>,
}

impl Content {
    pub fn new(
        roster: Roster,
        vehicles: vehicle_content::Content,
        items: &nfs_services::item_content::ItemContent,
    ) -> Result<Self, Error> {
        Self::build(
            roster,
            vehicles,
            items,
            Completion::GiveIndividualToDirectorAtCompletion,
        )
    }

    /// Intro opponents belong to the mode until its shutdown. The story owner
    /// must retire the whole roster; normal events retain their director policy.
    pub fn for_story(
        roster: Roster,
        vehicles: vehicle_content::Content,
        items: &nfs_services::item_content::ItemContent,
    ) -> Result<Self, Error> {
        Self::build(roster, vehicles, items, Completion::UnspawnAllAtShutdown)
    }

    fn build(
        roster: Roster,
        vehicles: vehicle_content::Content,
        items: &nfs_services::item_content::ItemContent,
        completion: Completion,
    ) -> Result<Self, Error> {
        let catalog = items.inventory().ok_or(Error::Unsupported)?;
        let offers = items.purchase_offers().ok_or(Error::Unsupported)?;
        let presets = roster
            .personas
            .iter()
            .map(|p| {
                vehicles
                    .definition(&p.preset.vehicle)
                    .ok_or(Error::Unsupported)?;
                vehicles
                    .rival_preset(&p.preset, catalog, offers)
                    .map(Arc::new)
                    .map_err(|_| Error::Shape)
            })
            .collect::<Result<_, _>>()?;
        Self::prepared_with_policy(roster, vehicles, presets, completion)
    }

    #[cfg(test)]
    pub(crate) fn prepared(
        roster: Roster,
        vehicles: vehicle_content::Content,
        presets: Vec<Arc<Collection>>,
    ) -> Result<Self, Error> {
        Self::prepared_with_policy(
            roster,
            vehicles,
            presets,
            Completion::GiveIndividualToDirectorAtCompletion,
        )
    }

    fn prepared_with_policy(
        roster: Roster,
        vehicles: vehicle_content::Content,
        presets: Vec<Arc<Collection>>,
        completion: Completion,
    ) -> Result<Self, Error> {
        if roster.managers.is_none()
            || roster.completion != Some(completion)
            || roster.spawns.is_empty()
            || roster.spawns.len() > nfs_world::race_pacing::MAX_OPPONENTS
            || roster.personas.is_empty()
            || roster.personas.len() > nfs_content::events::ai::MAX_PERSONAS
            || roster.personas.len() != presets.len()
            || roster.pacing_skills.len() != presets.len()
            || roster
                .pacing_skills
                .iter()
                .any(|v| v.is_none_or(|v| !v.is_finite()))
        {
            return Err(Error::Shape);
        }
        for spawn in &roster.spawns {
            // Availability affects persona selection, not teardown ownership.
            // Event rosters already select their own slots independently of
            // roaming opponents; a fixed story persona may use either policy.
            if spawn.once
                || spawn.store_participant
                || spawn.personas.is_empty()
                || spawn.personas.iter().any(|&i| i >= presets.len())
                || spawn.personas.iter().collect::<BTreeSet<_>>().len() != spawn.personas.len()
                || spawn.position.iter().any(|v| !v.is_finite())
            {
                return Err(Error::Shape);
            }
            vehicle::orientation::quaternion_from_basis(spawn.basis)?;
        }
        Ok(Self {
            roster,
            vehicles,
            presets,
        })
    }

    pub fn roster(&self) -> &Roster {
        &self.roster
    }

    #[cfg(test)]
    pub(crate) fn vehicles(&self) -> &vehicle_content::Content {
        &self.vehicles
    }

    #[cfg(test)]
    pub(crate) fn presets(&self) -> &[Arc<Collection>] {
        &self.presets
    }

    /// Remove this story roster at mode shutdown. Validate every retained
    /// identity before deleting anything; other races and ambient cars survive.
    /// The caller releases its route/pacing commands before retiring the cars.
    pub fn shutdown(
        &self,
        racers: &mut Racers,
        players: &mut Players,
        connection: u8,
        persona: u64,
    ) -> Result<ai::Removed, Error> {
        if self.roster.completion != Some(Completion::UnspawnAllAtShutdown) {
            return Err(Error::Unsupported);
        }
        for member in &racers.members {
            if players.ai_ids(connection, persona, member.selection.car_key) != Some(member.ids)
                || !players
                    .ai_slot(connection, persona, member.selection.slot_key)
                    .is_some_and(|slot| {
                        slot.participant == member.ids.participant
                            && slot.actor == member.ids.actor
                            && slot.car == Some(member.selection.car_key)
                    })
            {
                return Err(Error::UnknownObject);
            }
        }
        let mut staged = players.clone();
        let mut out = ai::Removed::default();
        let mut authority = racers.authority.clone();
        for member in &racers.members {
            let removed = staged.remove_ai_slot(connection, persona, member.selection.slot_key)?;
            out.leave.extend(removed.leave);
            out.untracked.extend(removed.untracked);
            out.records.extend(removed.records);
            out.deleted.extend(removed.deleted);
            authority.remove_group(member.selection.car_key);
        }
        *players = staged;
        racers.members.clear();
        racers.authority = authority;
        Ok(out)
    }

    pub(crate) fn car_id(&self, member: &Member) -> Result<u32, Error> {
        let definition = self
            .vehicles
            .definition(&member.vehicle)
            .ok_or(Error::Shape)?;
        Ok(crate::event_logic::car_id(&definition.blueprint))
    }

    /// The bundle of a persona's own car.
    pub(crate) fn bundle(&self, persona: &nfs_content::rivals::Persona) -> Result<&str, Error> {
        self.vehicles
            .definition(&persona.preset.vehicle)
            .map(|definition| definition.bundle.as_str())
            .ok_or(Error::Shape)
    }

    /// A roster persona's car for another racer to drive.
    pub(crate) fn stand_in(&self, persona: usize) -> Option<StandIn> {
        Some(StandIn {
            provider: self.roster.personas.get(persona)?.clone(),
            preset: self.presets.get(persona)?.clone(),
        })
    }

    /// All-or-nothing allocation. Selection is explicit and must select one
    /// distinct eligible persona per grid slot. A failed later car leaves world
    /// IDs, manager lists, registrations and the caller's keys untouched.
    pub fn create(
        &self,
        players: &mut Players,
        registry: &mut registrations::Registry,
        connection: u8,
        persona: u64,
        selections: &[Selection],
    ) -> Result<Created, Error> {
        self.create_with(
            players,
            registry,
            connection,
            persona,
            selections,
            &BTreeMap::new(),
        )
    }

    /// [`Self::create`] with stand-in cars by car key; every other racer
    /// drives its own. A stand-in changes the car only, not the racer.
    pub fn create_with(
        &self,
        players: &mut Players,
        registry: &mut registrations::Registry,
        connection: u8,
        persona: u64,
        selections: &[Selection],
        stand_ins: &BTreeMap<u64, StandIn>,
    ) -> Result<Created, Error> {
        if selections.len() != self.roster.spawns.len()
            || selections
                .iter()
                .map(|s| s.persona)
                .collect::<BTreeSet<_>>()
                .len()
                != selections.len()
            || selections
                .iter()
                .map(|s| s.slot_key)
                .collect::<BTreeSet<_>>()
                .len()
                != selections.len()
            || selections
                .iter()
                .map(|s| s.car_key)
                .collect::<BTreeSet<_>>()
                .len()
                != selections.len()
        {
            return Err(Error::Shape);
        }
        for (selection, spawn) in selections.iter().zip(&self.roster.spawns) {
            if !spawn.personas.contains(&selection.persona)
                || selection.slot_key == 0
                || selection.car_key == 0
                || selection.car_key > u64::MAX / 512 - 1
            {
                return Err(Error::Shape);
            }
        }
        let managers = self.roster.managers.ok_or(Error::Shape)?;
        let mut world = players.clone();
        let mut registrations = registry.clone();
        let mut authority = vehicle::authority::Registry::default();
        let mut out = Created {
            racers: Racers {
                members: Vec::new(),
                authority: authority.clone(),
            },
            messages: Vec::new(),
            records: Vec::new(),
            calls: Vec::new(),
        };
        for (selection, spawn) in selections.iter().zip(&self.roster.spawns) {
            let provider = &self.roster.personas[selection.persona];
            let slot = world
                .create_ai_slot(
                    connection,
                    persona,
                    ai::Request {
                        key: selection.slot_key,
                        name: provider.name.as_bytes().to_vec(),
                        flags: [false, true],
                        words: [provider.provider_index, provider.personality_index],
                        mode: 2,
                    },
                    managers,
                )?
                .ok_or(Error::DuplicateObject)?;
            out.records.extend(slot.records);
            out.calls.extend(slot.bound.add.map(HostRpc::Participant));
            out.calls.extend(slot.bound.bind.map(HostRpc::Actor));
            out.calls.extend(slot.bound.enter.map(HostRpc::Participant));
            let (car, preset) = match stand_ins.get(&selection.car_key) {
                Some(stand_in) => (&stand_in.provider, &stand_in.preset),
                None => (provider, &self.presets[selection.persona]),
            };
            let attached = vehicle_content::ai::attach(
                &self.vehicles,
                &mut world,
                &mut registrations,
                &mut authority,
                (connection, persona),
                selection.slot_key,
                vehicle_content::ai::Spawn {
                    key: selection.car_key,
                    manager_scene: managers.scene,
                    provider: car,
                    preset,
                    locator: spawn.position,
                    basis: spawn.basis,
                    speed: 0.,
                    placement: vehicle_content::Placement::Rival,
                },
            )?;
            out.records.extend(attached.records);
            out.messages.extend(attached.messages);
            out.calls.push(HostRpc::WorldActivation(attached.tracked));
            out.racers.members.push(Member {
                selection: *selection,
                ids: attached.ids,
                vehicle: car.preset.vehicle,
            });
        }
        out.racers.authority = authority;
        *players = world;
        *registry = registrations;
        Ok(out)
    }
}

#[cfg(test)]
pub(crate) mod tests;
