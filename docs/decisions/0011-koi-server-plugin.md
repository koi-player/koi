# ADR-0011 — A Koi server plugin that shows each watch-together member's state

- **Status:** Proposed
- **Date:** 2026-11-28
- **Deciders:** the owner (to decide); researched by an agent session
- **Related:** [features/0010 — Watch together](../../features/0010-watch-together.md), [features/STATUS.md](../../features/STATUS.md) ("Koi server plugin", postponed), [doc 04 — Jellyfin API](../04-JELLYFIN-API.md)

> This is a research spike: it describes a plugin and does not build one. All source references are to `jellyfin/jellyfin` at commit `51a3e2d` (master, 2026-11-26; `VersionPrefix` 13.0.0). The fields and line numbers that matter here are identical on `release-12.z`, which is what the owner's server runs.

## Context

Watch together (features/0010) uses Jellyfin's built-in SyncPlay. The owner wants Koi to show each member's state (loading, ready, playing, buffering) and **who the group is waiting for**. Through the public API, a client gets only:

- the **group's** state (`Idle`/`Waiting`/`Paused`/`Playing`), through the `SyncPlayGroupUpdate` → `StateUpdate` WebSocket message;
- the members' **user names**, through `GroupInfoDto.Participants`. `Group.GetInfo()` builds this list as `_participants.Values.Select(m => m.UserName).Distinct()` (`Emby.Server.Implementations/SyncPlay/Group.cs:395-399`), so it does not even say how many sessions a user has.

The server does track each member. `GroupMember` (`MediaBrowser.Controller/SyncPlay/GroupMember.cs:11-59`) holds `SessionId`, `UserId`, `UserName`, `Ping` (ms, `:46`), `IsBuffering` (`:52`) and `IgnoreGroupWait` (`:58`). That is exactly what "who are we waiting for" needs. `IsBuffering && !IgnoreGroupWait` is the server's own test for whether the group is blocked (`Group.IsBuffering()`, `Group.cs:529-540`). The same test picks the sessions that the 30-second wait timeout gives up on (`Group.HandleGroupWaitTimeout`, `Group.cs:738-795`; `DefaultGroupWaitTimeout = 30000`, `:33`).

The question: can a server plugin read this and give it to clients, including members on jellyfin-web or Jellyfin Media Player, not just Koi?

### What a plugin can reach through public types and DI

| Need | Public route? | Where it actually lives |
|---|---|---|
| List the groups | `ISyncPlayManager.ListGroups/GetGroup` returns `GroupInfoDto` only (`MediaBrowser.Controller/SyncPlay/ISyncPlayManager.cs`) | `SyncPlayManager._groups`, a **private** `ConcurrentDictionary<Guid, Group>` (`Emby.Server.Implementations/SyncPlay/SyncPlayManager.cs:66`) |
| Map a session to its group | none | `SyncPlayManager._sessionToGroupMap`, private (`:60`) |
| Each member's buffering, ping and ignore-wait flag | none: `GroupMember` is a public type, but nothing public returns one | `Group._participants`, a **private** `Dictionary<string, GroupMember>` (`Group.cs:63`) |
| A member's `SessionInfo` | `ISessionManager.Sessions` (`MediaBrowser.Controller/Session/ISessionManager.cs:65`), matched on `GroupMember.SessionId` | also `Group._participantSessions`, private (`Group.cs:68`) |
| The group's position, last activity, highest ping, whether it is blocked | **yes, once you hold a `Group`.** `Group` is a public class implementing the public `IGroupStateContext` (`Group.cs:28`; `MediaBrowser.Controller/SyncPlay/IGroupStateContext.cs`): `GroupId`, `PositionTicks`, `LastActivity`, `PlayQueue`, `GetHighestPing()`, `IsBuffering()` | — |
| The group's state type | `GroupInfoDto.State` via `ISyncPlayManager.GetGroup` | `Group._state`, private |
| Each member's **position** | not tracked per member at all. The group has one `PositionTicks`. | Only what clients report: `PositionTicks` + `When` on `POST /SyncPlay/Buffering` and `/Ready` (`Jellyfin.Api/Controllers/SyncPlayController.cs:296-338`), and ordinary progress reports (`SessionInfo.PlayState`, `SessionInfo.cs:55`; `LastPlaybackCheckIn`, `:126`; the `ISessionManager.PlaybackProgress` event, `ISessionManager.cs:32`) |

**Conclusion:** the per-member state lives in two private fields, and those two are the only thing that needs reflection: `SyncPlayManager._groups` and `Group._participants`. Everything else is typed. `GroupMember` is public in `MediaBrowser.Controller`, which plugins compile against. A `Group` can be used through `IGroupStateContext`. The `SyncPlayManager` instance is the `ISyncPlayManager` singleton (`Emby.Server.Implementations/ApplicationHost.cs:615`).

**How fragile is that reflection?** Both fields have kept the same name and type since the SyncPlay rewrite in 10.7.0 (checked on the `v10.7.0`, `v10.9.0`, `v10.10.7`, `v10.11.0`, `release-12.z` and `master` sources). That is five years and five major versions. When they do change, the failure is clean: `GetField` returns null at start-up, and the plugin can report "per-member state unavailable on this server version" instead of crashing. The real hazards are concurrency and coupling:

- `Group` is **not thread-safe**. The server locks every access with `lock (group)` (`SyncPlayManager.cs:190`, `:245`, `:301`, `:326`, `:355`, `:442`), and `_participants` is a plain `Dictionary`. The plugin must take the same monitor (`lock (group)` on the object it got by reflection), copy the members out and release the lock at once. It must never call into Jellyfin while holding it. `_groups` itself is a `ConcurrentDictionary` and can be enumerated without the manager's `_groupsLock`.
- The plugin depends on the meaning of `IsBuffering` as well as its name. On a seek, play or queue change the server sets **every** member buffering (`SetAllBuffering(true)`, e.g. `MediaBrowser.Controller/SyncPlay/GroupStates/WaitingGroupState.cs:166`). Each member is cleared when it reports Ready (`:106`), and all are cleared together on the wait timeout (`Group.cs:786`). That is the "waiting for X" semantics we want, but it is internal behaviour, not a contract.

### Alternatives a plugin could use instead of reflection

1. **Watch the SyncPlay HTTP requests.** Every client reaches SyncPlay through `SyncPlayController`: `POST /SyncPlay/Buffering` (`:296`), `/Ready` (`:318`), `/Ping` (`:430`), `/SetIgnoreWait` (`:340`). There is no WebSocket path for these. An ASP.NET Core action filter or middleware registered by the plugin can record, per session, the last Buffering/Ready with its `PositionTicks`, `When`, `IsPlaying` and `PlaylistItemId`, and the last ping. This covers every client, because jellyfin-web, JMP (which embeds jellyfin-web) and Koi all use these endpoints. **But it sees only what clients said, not what the server decided.** The server changes member state on its own: it sets all members buffering on a seek, and clears everyone when the 30-second wait times out. A filter-only plugin would have to re-implement `WaitingGroupState` (698 lines) to stay in step, and would drift whenever that logic changes. It is good for the extra detail the server drops (each member's reported position, and whether a member is loading a new item or buffering mid-play), and poor as the source of "who are we waiting for". *Not verified in this spike:* that a plugin's `services.Configure<MvcOptions>(o => o.Filters.Add(...))` reaches Jellyfin's MVC pipeline. Plugin services are added to the same `IServiceCollection` (`ApplicationHost.cs:490-492`), so it should, and an `IStartupFilter` middleware is the fallback.
2. **Playback progress events** (`ISessionManager.PlaybackProgress/PlaybackStart/PlaybackStopped`, carrying `IsPaused` and `PositionTicks`). These are public and stable, but they say nothing about SyncPlay readiness, and clients report progress only every few seconds. Useful only to estimate a member's position (`PlayState.PositionTicks` + time since `LastPlaybackCheckIn`), and only for clients that report progress.
3. **Decorate `ISyncPlayManager`.** Plugin services are registered *after* the core (`ApplicationHost.cs:490-492`), so a plugin can replace the `ISyncPlayManager` registration with a wrapper around the real `SyncPlayManager`. It finds the concrete type through the existing `ServiceDescriptor.ImplementationType`, with no reflection on private members. The wrapper sees every `IGroupPlaybackRequest` with its session. This is strictly more invasive than option 1: it replaces a core singleton, any other plugin doing the same would conflict, and it gives no access to the private state anyway. Rejected.
4. **Change Jellyfin itself.** Add per-member state to `GroupInfoDto`, or add a `GroupUpdateType` for member changes, upstream. This is the right long-term home, would need no plugin and would work for every client. But it needs a jellyfin-web change to be useful there, review time, and it reaches the owner's server only with a release (or a self-built server). Worth proposing in parallel; not something to wait on.
5. **Push over Jellyfin's WebSocket.** Not possible cleanly. `SessionMessageType` is a closed enum (`MediaBrowser.Model/Session/SessionMessageType.cs`), so a plugin cannot add its own outbound message type. The generic routes (`GeneralCommand`, `MessageCommand`) would show up as unknown commands or toasts in other clients. A plugin endpoint that clients poll (optionally long-poll) is the practical transport.

## Decision

**Yes, it is feasible.** We propose a small Koi server plugin that exposes each SyncPlay member's state over its own authenticated REST endpoint. It reads the server's own member records through reflection on two long-stable private fields, `SyncPlayManager._groups` and `Group._participants`, and adds what clients report through an action filter on the SyncPlay endpoints. It covers members on every client, because the state is read on the server, not reported by Koi.

### The smallest workable design

**Endpoint** (Koi polls it while in a group):

```
GET /Koi/SyncPlay/Members            → the caller's own group
GET /Koi/SyncPlay/Members?since=<v>  → optional long-poll: returns when the version changes, or after ~20 s
```

```jsonc
{
  "GroupId": "…",
  "State": "Waiting",               // Idle | Waiting | Paused | Playing (the group's)
  "Version": 42,                    // bumps on any change; lets Koi skip identical responses
  "PositionTicks": 123456789,       // the group's position…
  "LastActivity": "2026-11-28T…Z",  // …as of this time (IGroupStateContext)
  "Members": [
    {
      "SessionId": "…", "UserId": "…", "UserName": "alice",
      "Client": "Jellyfin Web", "DeviceName": "Firefox",          // from SessionInfo
      "State": "Buffering",         // see below
      "Blocking": true,             // IsBuffering && !IgnoreGroupWait: the group is waiting for this member
      "IgnoreGroupWait": false,
      "PingMs": 38,                 // GroupMember.Ping (500 = the default until the client reports one)
      "PositionTicks": 123400000,   // best known: last Buffering/Ready report, else PlayState
      "PositionAt": "2026-11-28T…Z",
      "Watching": "Away"            // Watching | Away | Unknown: has a player open on the group's item (see below)
    }
  ],
  "WaitDeadlineMs": 21500           // optional: time left before the server gives up waiting (see below)
}
```

**Member `State`**, derived from the server's flags plus the filter's last report:

| Group state | `IsBuffering` | Last report (filter) | Member state |
|---|---|---|---|
| Waiting | true | Buffering for a new `PlaylistItemId`, or none yet | `Loading` |
| Waiting / Playing | true | Buffering, same item | `Buffering` |
| Waiting | false | Ready | `Ready` (waiting for the others) |
| Playing | false | — | `Playing` |
| Paused | false | — | `Paused` |
| Idle | — | — | `Idle` |

The flags alone already give `Waiting-for` vs `Ready`. The filter only splits `Loading` from `Buffering` and supplies positions, so the plugin still works, with less detail, if the filter part is dropped.

**Watching or away** (added 2026-11-29 at the watch-together session's request). Koi keeps a member in the group after they close the player: it sends `SetIgnoreWait(true)` and shows a Rejoin bar. Stock Jellyfin has no signal that a member stopped watching. `SyncPlayManager` listens only to `SessionEnded` (`SyncPlayManager.cs:102`, `:455-464`), and a member leaves a group only through `SessionLeave`. So once everyone has closed the film, the group still says `Playing` and every client shows a Rejoin bar with a live position that nobody is watching. Non-admins cannot see the other members' sessions through `GET /Sessions`.

The plugin **can** see this, with no reflection beyond the two fields above. It reads each member's `SessionInfo` (via `GroupMember.SessionId` → `ISessionManager.Sessions`) and compares `SessionInfo.NowPlayingItem?.Id` with the group's current item, `IGroupStateContext.PlayQueue.GetPlayingItemId()` (`MediaBrowser.Controller/SyncPlay/Queue/PlayQueueManager.cs:240`, public):

- `NowPlayingItem` is set by the ordinary playback reports (`POST /Sessions/Playing`, `/Progress`, `Emby.Server.Implementations/Session/SessionManager.cs:430`). `POST /Sessions/Playing/Stopped` clears it: `OnPlaybackStopped` (`:1064`) calls `RemoveNowPlayingItem` (`:466-476`), which nulls the item and resets `PlayState`. A client that closes its player without a stop report is caught by the server's idle check: no progress check-in for 5 minutes → a synthetic stop (`CheckForIdlePlayback`, `:639-675`, on a 5-minute timer, so up to ~10 minutes late).
- **Watching** = `NowPlayingItem.Id` equals the group's playing item. **Away** = no now-playing item, or a different one. The plugin does not say *what* the other item is, so this shows group members no more than the fact that the person is not on the film. **Unknown** = the member's client has never sent a playback report in this session (`LastPlaybackCheckIn` unset), so silence cannot be read as away.
- **Faster than polling:** the plugin subscribes to `ISessionManager.PlaybackStart`/`PlaybackStopped` (public events; raised at `SessionManager.cs:830` and `:1173`) and bumps `Version` immediately, so a long-poll returns within a moment of someone closing the film.
- **Koi itself reports playback** since commit `bd05ed8` on `claude/watch-together` (2026-11-29): `POST /Sessions/Playing` at start, `/Sessions/Playing/Progress` every 10 s and at once on pause, unpause or a jump of 3 s or more, and `/Sessions/Playing/Stopped` on close or at the end. So a Koi member has a now-playing item while watching, and it is cleared when they close the film. Before that commit, every Koi member would have shown as `Unknown`. jellyfin-web and JMP report playback normally. Whether they keep doing so inside a SyncPlay group, and whether closing the player there sends a stop, still has to be checked live.
- `IgnoreGroupWait` is **not** a usable "away" signal. jellyfin-web also lets a user set it as a preference while still watching.
- The plugin *could* also act: pause or stop the group when nobody is watching, through the public `ISyncPlayManager.HandleRequest` with a `PauseGroupRequest` on one member's session. The owner chose to keep the current behaviour (the film stops when the last member left in the group closes it), so this ADR proposes only the signal. Clients decide what to do with it.

**Auth and permissions.** The controller carries Jellyfin's normal `[Authorize]` (the user token Koi already sends). The endpoint takes **no group id**: it answers for the group the caller's session is in, found by scanning the members for the caller's `SessionId`, and returns 404 when the caller is in no group. A user therefore sees members only of a group they are already in, the same people `GroupInfoDto` already names to them, and no new information leaks to outsiders. Session ids are only ever shown to members of that group. (If a `{groupId}` form is wanted later, it must check membership the same way, not just `SyncPlayHasAccess`.) No admin rights are needed.

**Reading the state.** At start-up, resolve `ISyncPlayManager` and look up `_groups` on its runtime type and `_participants` on `Group`. If either is missing, log once and serve `Members: null` with a `"degraded": true` flag. Per request: for each `Group` in `_groups.Values`, `lock (group)`, copy `GroupMember`s plus `IGroupStateContext.PositionTicks`/`LastActivity`, and unlock. The group state comes from `ISyncPlayManager.GetGroup` (public), outside the lock. The optional `WaitDeadlineMs` would read the `internal` property `Group.GroupWaitDeadline` (`Group.cs:138`). That one is new (backported to 12.z in September 2026), so treat it as best-effort.

**Change detection** for `Version`/long-poll: a 250 ms timer hashes the snapshot, and the playback start/stop events bump it at once. The groups are few, so this is cheap. No hooks into Jellyfin beyond those public events.

**Koi's side** (later, in features/0010): poll every 1 s while in a group, every 250 ms (or long-poll) while the group is `Waiting`; show "waiting for alice, bob" from `Blocking`; hide Rejoin and show "nobody is watching" when every member is `Away`; fall back to today's group-only view when the plugin is absent (`404` on `/Koi/SyncPlay/Members` → no plugin). **Koi should also send `POST /SyncPlay/Ping`**, otherwise its own ping shows as the 500 ms default. Whether jellyfin-web sends it reliably should be checked when the plugin is built.

**Plugin shape.** A C# project targeting the server's framework (`net10.0`, `Directory.Build.props:36`), referencing the `Jellyfin.Controller` and `Jellyfin.Model` NuGet packages of the 12.x line, and distributed through a plugin repository manifest. It is the same plugin STATUS.md plans for ratings, Seerr and upcoming episodes. This ADR covers only its SyncPlay part and the plugin's existence. Those other features need their own decisions.

## Alternatives considered

- **Filter-only plugin** (no reflection): public APIs only, but it reports what clients said rather than what the server decided, and it drifts from the server's wait logic (a seek, the 30 s timeout). Kept as the *second* data source, not the primary.
- **Decorating `ISyncPlayManager`**: replaces a core service and still cannot see private state. Rejected.
- **Upstream change to Jellyfin**: the right long-term fix. Propose it in parallel. If it lands, the plugin's SyncPlay part can be retired for servers that have it.
- **No plugin; infer from the group state alone**: Koi can already say "the group is waiting", but not for whom. This is what Koi does today and remains the fallback.
- **Our own sync protocol** (features/0010 "layer 2"): a different, larger question about latency, not visibility. Unaffected by this ADR.

## Consequences

- **Positive:** every member's state, "who are we waiting for" and who is still watching the film, for members on any client, with a small plugin (one controller, one reader, one filter) and no change to Jellyfin. It degrades cleanly to today's behaviour when the plugin is missing or a server version breaks the reflection.
- **Negative / costs:**
  - A second codebase in another language (C#/.NET), with its own build, release and plugin-repository manifest, to keep compatible with each Jellyfin major (plugins pin a `targetAbi`, so each major needs at least a rebuild).
  - Reflection on private fields: stable for five years, but no promise. Needs a start-up check and a test against each new Jellyfin release.
  - Taking `lock (group)` from outside the server. It is safe if the lock is held only to copy, but a mistake here could stall SyncPlay for the whole server.
  - Server admins have to install it. Friends on other servers never see it. Koi must treat it as optional.
- **Risks:** (1) the filter registration route needs to be confirmed (see the Context section); (2) the semantics of `IsBuffering` could change upstream without the field changing; (3) pings and positions are only as good as what each client reports.
- **Estimate:** about **3.5–4.5 days** for a first version. Plugin skeleton, build and repository manifest: ~1 day (once, shared with the plugin's other future features). Reflection reader, endpoint, auth and tests against a real 12.x server: ~1 day. Request filter for loading/buffering and positions: ~0.5–1 day. Watching/away (session lookup, playback events): ~0.5 day. Koi client (polling, "waiting for …" UI, fallback): ~1 day, as part of features/0010. Koi's own playback reporting is already done (`bd05ed8`, `claude/watch-together`).
- **Follow-ups:** if Accepted, open `features/NNNN-koi-server-plugin.md` and update the STATUS.md entry (no longer postponed, at least for this part). Propose the upstream `GroupInfoDto` member-state change. Re-check the reflected fields on each Jellyfin major.
