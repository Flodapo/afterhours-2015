// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every car of the installation through the production purchase, garage and
//! road code: one that fails here cannot appear in the player's garage or
//! drive out of it. Gated on `AFTERHOURS_GAME_DIR` like every installed check.
use super::*;
use crate::event_logic::installed_tests::{Installed, installed};
use nfs_services::{
    bank::Balance,
    garage::{self, CommandId},
    inventory, persistent,
};
use nfs_storage::{
    AccountId, Batch, InventoryRepository, MemoryRepository, Op, Timestamp,
    tables::{Table, Value},
};
use nfs_world::items::{self, PurchaseRequest, PurchaseSelection};

/// A maximum-level account with cash that just bought `car`: its collection
/// and the new car's item id.
fn bought(installed: &Installed, car: &items::Guid) -> Result<(Arc<Collection>, u64), String> {
    let catalog = installed.items.inventory().expect("installed items");
    let offers = installed.items.car_offers().expect("installed cars");
    let repo = MemoryRepository::default();
    let account = AccountId::from_owned_config([7; 16]).expect("constructed account");
    let first = inventory::load(&repo, account, catalog, 1, Timestamp(1))
        .map_err(|e| format!("new account: {e:?}"))?;
    let level = Table {
        rows: BTreeMap::from([(
            0,
            BTreeMap::from([
                (persistent::key("RepScore"), Value::Int(i32::MAX)),
                (persistent::key("RepLevel"), Value::Int(70)),
            ]),
        )]),
    };
    repo.apply(
        account,
        &Batch {
            id: 33,
            expected_generation: first.generation,
            ops: vec![
                Balance(9_999_999).store(),
                Op::SetTable(persistent::key("RepValuesTable"), level),
            ],
        },
        Timestamp(2),
    )
    .map_err(|e| format!("cash and level: {e:?}"))?;
    let session = garage::open_session(&repo, account, Timestamp(3))
        .map_err(|e| format!("session: {e:?}"))?;
    let changed = garage::buy(
        &repo,
        account,
        catalog,
        offers,
        CommandId {
            session,
            sequence: 2,
        },
        &PurchaseRequest {
            sequence: 2,
            owner: 0,
            selection: PurchaseSelection::Definitions(vec![*car]),
        },
        Timestamp(4),
    )
    .map_err(|e| format!("purchase: {e:?}"))?;
    let id = changed
        .items
        .items
        .values()
        .find(|item| item.owner == 0 && item.definition == *car)
        .map(|item| item.id)
        .ok_or("the purchase holds no car")?;
    let all = inventory::collection(&changed.snapshot, catalog.bindings())
        .map_err(|e| format!("collection: {e:?}"))?;
    Ok((Arc::new(all), id))
}

/// The bought car in garage slot 0, then driven out of the garage. Returns
/// how many bundles the client loads for it.
fn drive_out(installed: &Installed, car: &items::Guid) -> Result<usize, String> {
    let (items, id) = bought(installed, car)?;
    let (mut population, mut players, _, layout, _) = unoccupied();
    let layout = world_layout(&layout);
    let p = join(&mut players, 3, 0x100000002);
    let before = population.registrations().level_count();
    let inventory = Inventory {
        slots: Slots::new([Some(id), None, None, None, None]).map_err(|e| format!("{e:?}"))?,
        items,
    };
    let garage = population
        .spawn(
            &mut players,
            owner(p),
            inventory.clone(),
            &installed.vehicles,
            &layout,
            [0.; 3],
        )
        .map_err(|e| format!("garage car: {e:?}"))?;
    let models = population.registrations().level_count() - before;
    let world = population
        .spawn_world(
            &mut players,
            owner(p),
            &inventory,
            &installed.vehicles,
            &layout,
        )
        .map_err(|e| format!("road car: {e:?}"))?;
    // Both frames must be ones the session can send.
    for (stage, records) in [("garage", garage.records), ("road", world.records)] {
        for section in nfs_world::replication::section::split_timed_records(
            records,
            nfs_world::application::OUTBOUND_FRAME_BITS - 104,
        )
        .map_err(|e| format!("{stage} frame: {e:?}"))?
        {
            section
                .frame()
                .map_err(|e| format!("{stage} frame: {e:?}"))?;
        }
    }
    if !world.messages.is_empty() {
        return Err("driving out registers a bundle the garage car did not have".into());
    }
    players
        .owned_vehicle(3, 0x100000002, p, id)
        .map(|_| models)
        .ok_or_else(|| "the driver has no road car".into())
}

// Spec: GAR-EXIT-001 (partly: every offered model becomes the owned world car; nothing is driven in the client)
#[test]
fn every_offered_car_opens_in_the_garage_and_drives_out() {
    let Some(installed) = installed() else {
        return;
    };
    let offers = installed.items.car_offers().expect("installed cars");
    let mut failed = Vec::new();
    let (mut cars, mut most) = (0, 0);
    for (guid, _) in offers.entries() {
        let name = installed.vehicles.definition(guid).map_or_else(
            || format!("{guid:02x?} (no vehicle profile)"),
            |d| {
                d.blueprint
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            },
        );
        cars += 1;
        match drive_out(&installed, guid) {
            Ok(models) => {
                eprintln!("{name}: {models} bundle(s)");
                most = most.max(models);
            }
            Err(error) => failed.push(format!("{name}: {error}")),
        }
    }
    eprintln!("{cars} offered cars, at most {most} bundle(s) each");
    assert!(cars > 0);
    assert!(failed.is_empty(), "{failed:#?}");
}
