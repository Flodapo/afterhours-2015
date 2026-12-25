// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The client's car models on this connection (`crate::vehicle_content::models`):
//! what the session has seen it report, and how long each model took. The
//! log names the bundle, so a session shows which car the client was slow on.
use super::*;
use nfs_world::content::{MAX_ITEMS, Message};

/// A model still missing after this long is logged. A client with room for
/// it takes under 0.4 s.
const SLOW_MODEL_MS: u64 = 5_000;

#[derive(Clone, Debug)]
struct Asked {
    bundle: String,
    at_ms: u64,
    slow: bool,
}

/// Bundles registered after startup that the client has not reported yet.
#[derive(Clone, Debug, Default)]
pub(super) struct Requests {
    names: BTreeMap<u16, String>,
    levels: BTreeMap<u16, Asked>,
}

impl PlayerListener {
    /// Take the levels the client has reported, once per world tick.
    pub(in crate::net) fn take_levels(&mut self, levels: &BTreeSet<u16>, now_ms: u64) {
        self.models.report(levels);
        let models = &self.models;
        let connection = self.unsupported.connection();
        self.model_requests.levels.retain(|&level, asked| {
            let waited_ms = now_ms.saturating_sub(asked.at_ms);
            if models.loaded(level) {
                tracing::info!(
                    connection,
                    level,
                    bundle = asked.bundle,
                    waited_ms,
                    "car model loaded by the client"
                );
                return false;
            }
            if waited_ms >= SLOW_MODEL_MS && !std::mem::replace(&mut asked.slow, true) {
                tracing::warn!(
                    connection,
                    level,
                    bundle = asked.bundle,
                    waited_ms,
                    "the client has not loaded a car model yet"
                );
            }
            true
        });
    }

    /// Note a registration the session just took.
    pub(in crate::net) fn content_queued(&mut self, message: &Message) {
        let requests = &mut self.model_requests;
        match message {
            Message::Names(batch) => {
                for (handle, name) in &batch.entries {
                    if requests.names.len() < MAX_ITEMS {
                        requests
                            .names
                            .insert(*handle, String::from_utf8_lossy(name).into_owned());
                    }
                }
            }
            Message::Registrations(batch) => {
                for entry in &batch.entries {
                    if requests.levels.len() < MAX_ITEMS {
                        requests.levels.insert(
                            entry.next,
                            Asked {
                                bundle: requests
                                    .names
                                    .get(&entry.handle)
                                    .cloned()
                                    .unwrap_or_else(|| format!("name {}", entry.handle)),
                                at_ms: self.world_ms,
                                slow: false,
                            },
                        );
                    }
                }
            }
            Message::LoadLevel(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle_content::registrations::Registry;

    #[test]
    fn a_registered_model_is_followed_by_name_until_the_client_reports_it() {
        let mut listener = PlayerListener::new(100);
        listener.world_ms = 1_000;
        let mut registry = Registry::default();
        let prepared = registry.prepare(&["Cars/Coupe"]).unwrap();
        for message in &prepared.messages {
            listener.content_queued(message);
        }
        let level = prepared.bindings[0].level;
        assert_eq!(
            listener.model_requests.levels[&level].bundle, "Cars/Coupe",
            "the log names the bundle"
        );
        listener.take_levels(&BTreeSet::new(), 1_000 + SLOW_MODEL_MS - 1);
        assert!(!listener.model_requests.levels[&level].slow);
        listener.take_levels(&BTreeSet::new(), 1_000 + SLOW_MODEL_MS);
        assert!(listener.model_requests.levels[&level].slow);
        assert!(!listener.models.loaded(level));
        listener.take_levels(&BTreeSet::from([level]), 1_000 + 2 * SLOW_MODEL_MS);
        assert!(listener.model_requests.levels.is_empty());
        assert!(listener.models.loaded(level));
    }
}
