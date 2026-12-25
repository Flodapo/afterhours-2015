# Windows source play helpers

Convenience scripts and a small save tool for building and running this checkout
on Windows. They do not replace the [local launcher guide](LOCAL-LAUNCHER.md);
they wrap the same `nfs-server` / `nfs-afterhours` binaries.

## Scripts in the repo root

| Script | Purpose |
| --- | --- |
| `build.bat` | Release-build `nfs-server`, `nfs-afterhours`, and `nfs-save-edit` into `target\release\` (forces `CARGO_TARGET_DIR` to this checkout) |
| `start.bat` | Saves **open events on** and 50% traffic, then runs `nfs-afterhours start` with those options |
| `save-edit.bat` | Opens `nfs-save-edit` against `%LOCALAPPDATA%\Afterhours2015` |

Edit `GAME_DIR` at the top of `start.bat` if the game is not under the default
Steam path. The script uses delayed expansion so `Program Files (x86)` paths work.

Typical loop:

1. Install the [build tools](LOCAL-LAUNCHER.md#install-the-build-tools) once.
2. Run `build.bat`.
3. Stop any running game/server, then optionally `save-edit.bat` (cash / REP).
4. Run `start.bat`. Quit the game normally to stop the server.

## Open events (unlock ordinary races)

Open events is a **local Afterhours setting**, not official game behaviour. Off
(the default) matches the original REP-level gates. On, every ordinary event's
authored REP-level range is treated as met; story / Prestige rules and
unsupported modes are unchanged. Draft behaviour: [`specs/events/open-events.feature`](../specs/events/open-events.feature).

Saved in `<data>\settings.json` and applied by the running server. Prefer
`start.bat`, or:

```bat
nfs-afterhours settings --open-events on
nfs-afterhours start --game-dir "..." --open-events on
```

## Save editor (`nfs-save-edit`)

Offline editor for the local SQLite account under the data directory. Uses the
same operator bank / REP writes the services already own. **Stop the game and
server first**; a live writer lease is refused.

| Action | Effect |
| --- | --- |
| Set cash | Absolute bank balance |
| Set REP level | Total score from installed thresholds; style scores unchanged |
| Unlock-all preset | `$9999999` cash, maximum REP, REP part/category unlocks, and every Amy/story shop offer (including suspension tuning) |

Map race markers still need **open events** (above). Story mission progress is
not rewritten by this tool; use `nfs-afterhours story` for supported checkpoints.
Buy newly offered story parts in the garage with the max cash.

```bat
save-edit.bat
save-edit.bat show
save-edit.bat set-cash 500000
save-edit.bat set-rep 40
save-edit.bat unlock-all
```

## When the world stops answering

Symptoms: checkpoints no longer count, a race can be neither finished nor left,
the garage does not open, traffic stands still. The menus still work.

Cause (found in the play logs of 2026-12-15 and 2026-12-25): every car model is
a bundle the game loads when the server names it. The server sent a computer
driver's car together with its model, and that frame held every later one until
the game had loaded it. The first 19 or so models of a session load at once.
After that the game takes seconds, half a minute, or never finishes. A second
or third race was enough to get there.

The server now asks for the model first and creates the car once the game has
it. Rivals, police and race opponents share a limited number of models and then
use cars the game already has. Draft behaviour:
[`computer-drivers-car-models.feature`](../specs/traffic/computer-drivers-car-models.feature).

The server log shows it, one line per model:

| Log line | Meaning |
| --- | --- |
| `car model loaded by the client` | The model's bundle and `waited_ms` |
| `the client has not loaded a car model yet` | A model still missing after 5 s; the game goes on without it |
| `owned event starts with its opponents' cars loaded` | A race start that waited, or that used stand-in cars |

The driver's own garage cars count towards the same limit and are never
refused. Restart the game after a long session with many different cars.

A race exit also needs room in the outgoing queue. Other producers stop four
sections short of the bound while a race runs, and open events publish their
invitations a few at a time. A queued section is never dropped.
