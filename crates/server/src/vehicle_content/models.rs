// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which car models the client holds, and how many a session may ask it for.
//!
//! A car's bundle is a level: the client streams it in when the host
//! registers it and reports it once loaded. Replication is one ordered
//! stream, and the frame that creates the bundle's scene waits for that
//! report (`nfs_world::session`, `ReplicationWaiting`). An AI car created
//! together with its registration therefore held the whole world for as long
//! as its model took: movement, checkpoints, race exits and garage returns
//! all queued behind it.
//!
//! OBSERVED, six owner sessions of 2026-12-15 and 2026-12-25 (server logs):
//! each of the first 19 models registered after startup was reported within
//! 0.4 s. From the 20th on the same client took 0.95, 2.0, 4.9, 24.6 and
//! 31.4 s, and in two sessions it never reported the model; the world then
//! stood still until the game was closed. The first of those two was a race
//! whose next checkpoint never came and that could not be left, the second a
//! roaming rival's car nine seconds into a race.
//!
//! The official host shows a client at most twelve participants
//! (`ParticipantCount`, `traffic_content::population`) and the client names a
//! message that releases a bundle (`SubLevelToClientUnloadRequestsMessage`).
//! Its layout is not known, so this host never releases a model and has to
//! bound how many it asks for.
//!
//! CONSTRUCTED, local policy from that record:
//! - an AI car is created only once the client has reported its model;
//! - AI cars stop asking for new models well below the count at which the
//!   client slowed down, which keeps room for the cars the driver brings;
//! - a racer whose own model is not to be had drives one the client has.
use super::registrations::Registry;
use nfs_world::{content::Message, replication::Error};
use std::{collections::BTreeSet, sync::Arc};

/// Models registered after startup that every observed client loaded without
/// delay (19), less one.
pub const SAFE_MODELS: usize = 18;
/// Of those, kept for the driver's own cars: a garage's five slots.
const DRIVER_RESERVE: usize = 5;
/// Of the rest, kept for the opponents of the next event.
const EVENT_RESERVE: usize = 5;
/// How long a racer waits for its own model before it takes another one the
/// client has. A client with room loads a model in under 0.4 s.
pub const PATIENCE_MS: u64 = 2_000;

/// Who wants a model the client does not have. Each claim may raise the
/// session's count up to its own limit, so a less important one leaves room
/// for the others.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Claim {
    /// A roaming rival; any loaded car can stand in for its own.
    Roaming,
    /// A police car. The officers share few models, and they are of no use
    /// without them.
    Police,
    /// An event opponent whose grid place other racers can take.
    Opponent,
    /// A racer the event is written for, a story rival: nobody else can
    /// take the grid place.
    Authored,
}

impl Claim {
    /// Models registered after startup once this claim got its model.
    pub const fn limit(self) -> usize {
        match self {
            Self::Roaming => SAFE_MODELS - DRIVER_RESERVE - EVENT_RESERVE,
            Self::Police => SAFE_MODELS - DRIVER_RESERVE - EVENT_RESERVE + 2,
            Self::Opponent => SAFE_MODELS - DRIVER_RESERVE,
            Self::Authored => SAFE_MODELS,
        }
    }
}

/// What a claim got.
#[derive(Clone, Debug, PartialEq)]
pub enum Model {
    /// The client has the model: a car of it can be created now.
    Ready,
    /// The client is loading it. Carries the registration to send when this
    /// call asked for the model.
    Loading(Vec<Message>),
    /// Not asked for: the claim's share of the session's models is used up.
    Refused,
}

/// The client's side of the session's car models.
#[derive(Clone, Debug, Default)]
pub struct Models {
    /// Levels the startup content registered.
    startup: usize,
    /// Levels the client has reported; only grows. `None` where no client
    /// reports (constructed worlds and tools): nothing waits or is bounded.
    reported: Option<Arc<BTreeSet<u16>>>,
}

impl Models {
    pub fn new(startup: &Registry) -> Self {
        Self {
            startup: startup.level_count(),
            reported: None,
        }
    }

    /// Take the levels the client has reported so far.
    pub fn report(&mut self, levels: &BTreeSet<u16>) {
        // The session only adds to the set, so its size tells it apart.
        if self
            .reported
            .as_ref()
            .is_none_or(|known| known.len() != levels.len())
        {
            self.reported = Some(Arc::new(levels.clone()));
        }
    }

    /// Whether a client reports its levels here.
    pub fn reporting(&self) -> bool {
        self.reported.is_some()
    }

    pub fn loaded(&self, level: u16) -> bool {
        self.reported
            .as_ref()
            .is_none_or(|reported| reported.contains(&level))
    }

    /// Models registered since startup, the driver's cars included.
    pub fn added(&self, registry: &Registry) -> usize {
        registry.level_count().saturating_sub(self.startup)
    }

    /// Whether a car of this bundle can be created without the world waiting
    /// for it.
    pub fn ready(&self, registry: &Registry, bundle: &str) -> Result<bool, Error> {
        if !self.reporting() {
            return Ok(true);
        }
        Ok(registry
            .registered(bundle)
            .map_err(|_| Error::Shape)?
            .is_some_and(|level| self.loaded(level)))
    }

    /// Ask for a bundle's model. A new registration is staged in `registry`;
    /// the caller commits it together with sending the returned messages.
    pub fn claim(
        &self,
        registry: &mut Registry,
        bundle: &str,
        claim: Claim,
    ) -> Result<Model, Error> {
        if self.ready(registry, bundle)? {
            return Ok(Model::Ready);
        }
        if registry
            .registered(bundle)
            .map_err(|_| Error::Shape)?
            .is_some()
        {
            return Ok(Model::Loading(Vec::new()));
        }
        if self.added(registry) >= claim.limit() {
            return Ok(Model::Refused);
        }
        let prepared = registry.prepare(&[bundle]).map_err(|_| Error::Shape)?;
        Ok(Model::Loading(prepared.messages))
    }
}

#[cfg(test)]
mod tests;
