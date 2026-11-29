# 04 — Jellyfin API

The slice of the Jellyfin API Koi actually uses, grounded in the attached **`jellyfin-openapi-stable.json` (v10.11.11)**. Endpoint paths and operation IDs below were extracted directly from that spec, so they reflect 10.11.x — which has moved several routes to token-scoped forms (noted inline).

- **Total in spec:** 315 paths, 61 tags, 357 schemas. We use ~25–30 endpoints.
- **Canonical online reference:** <https://api.jellyfin.org/>
- **Base of every call:** `{server}` = the validated base URL (see §4.2), which may include a reverse-proxy sub-path.

## 4.1 Authentication

**Koi logs in with username + password. That is the default and only v1 flow.** A normal interactive client authenticates a *user*; it does not use an admin-created API key. (Quick Connect is a *later* alternative — see below.)

> **Clarifying the "token" confusion.** Username/password login returns a **user access token**, and we send that token in the `Authorization` header on subsequent requests. That is *not* "API-consumer auth" — it's how every Jellyfin client (web, mobile, JMP) works: log in once, then carry the session token. The thing we deliberately **avoid** is the **admin-created API key** (the dashboard "API Keys" feature), which is for headless service integrations. The spec models the header as an `apiKey`-in-header scheme, but that's just the HTTP *mechanism*; semantically we hold a user-session token, not an API key.

### The Authorization header (get this exactly right)

The spec's only security scheme is `CustomAuthentication`: a credential carried in the **`Authorization`** HTTP header. Jellyfin uses a custom scheme named **`MediaBrowser`**:

```
Authorization: MediaBrowser Client="Koi", Device="Martijn's PC", DeviceId="<persisted-uuid>", Version="0.1.0", Token="<accessToken>"
```

Rules:
- Param keys are case-sensitive; values are **double-quoted and URL-encoded**; order doesn't matter.
- Send **`Client`, `Device`, `DeviceId`, `Version`** on *every* request — the server builds the session from them and the dashboard shows them.
- `Token` is present once authenticated; omit it (or send empty) on the login call itself.

> **⚠️ 10.11.x breaking change.** Older clients sent this scheme in the `X-Emby-Authorization` header. **10.11.x expects the standard `Authorization` header**; relying on `X-Emby-Authorization` (or `X-Emby-Token` / `X-MediaBrowser-Token`) fails unless a legacy flag is enabled server-side. **Always use `Authorization`.**

We centralise this in one header-builder function in the `api` crate. Every request goes through it.

### Username / password — `POST /Users/AuthenticateByName` ★ the default login

- **op:** `AuthenticateUserByName`
- **Headers:** the `MediaBrowser` header **without** `Token`; `Content-Type: application/json`.
- **Body** (`AuthenticateUserByName` schema): `{ "Username": "<user>", "Pw": "<password>" }` — the field is **`Pw`**, not `Password`. Passwordless users send `"Pw": ""`.
- **Response** (`AuthenticationResult`): `AccessToken` (→ goes in the `Token` field thereafter), `User` (`UserDto`, incl. `Id`), `ServerId`, `SessionInfo`. Bad credentials → **401**.

### Quick Connect (passwordless code approval) — LATER (M5), not v1

A convenience alternative to typing a password, deferred to M5. Documented here so the model is understood. Endpoints present in the spec (tag `QuickConnect` + the redeem on `User`):

| Step | Call | op |
| --- | --- | --- |
| 0. enabled? | `GET /QuickConnect/Enabled` → bool | `GetQuickConnectEnabled` |
| 1. initiate | `POST /QuickConnect/Initiate` → `QuickConnectResult` | `InitiateQuickConnect` |
| 2. poll | `GET /QuickConnect/Connect?secret=<Secret>` until `Authenticated == true` | `GetQuickConnectState` |
| 3. redeem | `POST /Users/AuthenticateWithQuickConnect` body `{ "Secret": "<Secret>" }` → `AuthenticationResult` | `AuthenticateWithQuickConnect` |

`QuickConnectResult` gives a private **`Secret`** (we keep & poll/redeem with it) and a public **`Code`** (we display it; the user types it on an already-signed-in device). Poll ~every 5 s. (`POST /QuickConnect/Authorize` is the *server-side* approve action — that's the other device's job, not ours.)

### Session identity

- **Access token** (from either flow) → a user session; this drives "now playing"/remote control. This is what Koi uses.
- **DeviceId** → generate a UUID **once, persist it** ([doc 02 §2.6](02-ARCHITECTURE.md)). Stable id ⇒ stable session & resume continuity; a changing id orphans sessions and clutters the dashboard.
- **`GET /Users/Me`** (`GetCurrentUser`) — fetch the current user via the token (10.11 prefers this over the legacy `/Users/{userId}` form).

## 4.2 Server discovery & URL hygiene

- **Validate** a server with **`GET /System/Info/Public`** (`GetPublicSystemInfo`, unauthenticated) → `PublicSystemInfo` (ServerName, Version, Id…). Use it to confirm "this is really Jellyfin" and read the version.
- **URL handling:** accept `host`, `http://host:8096`, `https://host/jellyfin`. Default to https, fall back to http (self-hosters often run plain http on `:8096`), preserve any **base path** (reverse proxies live under e.g. `/jellyfin`), strip trailing slashes before appending endpoints. Probe candidate URLs and keep the first that returns valid `System/Info/Public`.
- Other handy system calls: `GET /System/Info` (`GetSystemInfo`, authed, fuller), `GET /System/Ping` (`GetPingSystem`, liveness).

## 4.3 Browsing

All list endpoints return `BaseItemDtoQueryResult` = `{ Items: [BaseItemDto], TotalRecordCount, StartIndex }`. Single items return `BaseItemDto`.

| What | Endpoint | op | Notes |
| --- | --- | --- | --- |
| Libraries / views | `GET /UserViews` | `GetUserViews` | Top-level libraries (token-scoped in 10.11). |
| Generic item query | `GET /Items` | `GetItems` | The workhorse — see params below. |
| Continue Watching | `GET /UserItems/Resume` | `GetResumeItems` | **10.11 path** (not `/Items/Resume`). In-progress items. |
| Next Up (TV) | `GET /Shows/NextUp` | `GetNextUp` | |
| Recently Added | `GET /Items/Latest` | `GetLatestMedia` | |
| Suggestions | `GET /Items/Suggestions` | `GetSuggestions` | |
| Single item | `GET /Items/{itemId}` | `GetItem` | |
| Seasons | `GET /Shows/{seriesId}/Seasons` | `GetSeasons` | |
| Episodes | `GET /Shows/{seriesId}/Episodes` | `GetEpisodes` | |
| Upcoming | `GET /Shows/Upcoming` | `GetUpcomingEpisodes` | |

**Key `GET /Items` query params** (the ones we'll use constantly):
- `ParentId` — browse inside a library/folder.
- `IncludeItemTypes` — `Movie`, `Series`, `Episode`, `Season`, `BoxSet`, `MusicAlbum`, `Audio`, … (comma-separated).
- `Recursive=true` — descend the whole tree (needed when listing leaf items under a library).
- `SortBy` (`SortName`, `DateCreated`, `CommunityRating`, `Random`, …) + `SortOrder` (`Ascending`/`Descending`).
- `Fields` — request extras not returned by default: `Overview,Genres,MediaSources,MediaStreams,UserData,PrimaryImageAspectRatio,ChildCount`. Request `MediaSources`/`MediaStreams` when you intend to play.
- Paging: `StartIndex` + `Limit` (use `TotalRecordCount` for paging math).
- Filtering: `Filters` (`IsUnplayed`, `IsFavorite`, `IsResumable`…), `SearchTerm`, `Genres`, `Years`, `EnableImageTypes`, `ImageTypeLimit`.

**`BaseItemDto` fields we care about:** `Id`, `Name`, `Type`, `RunTimeTicks` (100-ns), `ProductionYear`, `Overview`, `Genres`, `ImageTags` (map e.g. `{Primary: "<tag>", Logo: "<tag>"}`), `BackdropImageTags` (array), `UserData` (`PlaybackPositionTicks`, `PlayCount`, `Played`, `IsFavorite`, `UnplayedItemCount`), `MediaSources` (`MediaSourceInfo[]`), `MediaStreams` (per-track `Index`/`Type`/`Codec`/`Language`/`IsDefault`), `IndexNumber`/`ParentIndexNumber` (episode/season), `SeriesId`/`SeasonId`. The image **tags** feed the image URLs (§4.4).

### Search

`GET /Items` with `SearchTerm=` (plus `Recursive=true`, `IncludeItemTypes=`) covers v1 search. (The dedicated `Search` tag / hints endpoint exists but the `Items` query is enough to start.)

## 4.4 Images

- **Pattern:** `GET /Items/{itemId}/Images/{imageType}` and indexed `…/Images/{imageType}/{imageIndex}` (`GetItemImage` / `GetItemImageByIndex`).
- **`imageType`:** `Primary` (poster), `Backdrop` (usually `/Backdrop/0`), `Logo`, plus `Thumb`, `Banner`, `Art`, `Disc`.
- **Params:** `tag` (from `ImageTags`/`BackdropImageTags`, for cache-busting & correct version), `maxWidth`/`maxHeight` or `fillWidth`/`fillHeight`, `quality` (1–100), `format` (`Webp`/`Jpg`/`Png`), `blur`, `backgroundColor`.
- **Examples:**
  ```
  {server}/Items/{id}/Images/Primary?fillHeight=480&fillWidth=320&quality=90&tag={primaryTag}
  {server}/Items/{id}/Images/Backdrop/0?maxWidth=1920&quality=90&tag={backdropTag}
  {server}/Items/{id}/Images/Logo?maxHeight=120&tag={logoTag}
  ```
- Prefer `fillWidth/fillHeight` + `Webp` for grid thumbnails. Image endpoints take the `tag` and generally don't require the token (you *can* append `?api_key=`). Fetch as a tokio task (bounded by a `Semaphore`), decode via `spawn_blocking`, cache (see [doc 02 §2.6](02-ARCHITECTURE.md)).

## 4.5 Playback — the critical path

### Step 1 — `POST /Items/{itemId}/PlaybackInfo` (+ DeviceProfile)

- **op:** `GetPostedPlaybackInfo` (POST form, so we can send a `DeviceProfile`). Body uses `PlaybackInfoDto`.
- Useful params/body: `UserId`, `MaxStreamingBitrate`, `StartTimeTicks`, `AudioStreamIndex`, `SubtitleStreamIndex`, `MediaSourceId`, `AutoOpenLiveStream=true`, and `DeviceProfile`.
- **Response** (`PlaybackInfoResponse`): `MediaSources` (`MediaSourceInfo[]` with `Id`, `Container`, `SupportsDirectPlay`, `SupportsDirectStream`, `SupportsTranscoding`, `TranscodingUrl`, `DirectStreamUrl`, `MediaStreams`), and a **`PlaySessionId`** we must reuse for the stream URL *and* all reporting.

The server's `StreamBuilder` matches our **DeviceProfile** against each source and ranks **DirectPlay > DirectStream (remux) > Transcode**, picking the best mode our profile allows.

### The DeviceProfile strategy — "MPV plays everything"

This is the whole reason to build an MPV client. We want the server to pick **DirectPlay** for almost everything and **never transcode** unless truly necessary.

- **`DirectPlayProfiles`** — broad catch-all entries:
  - `Type: "Video"` with a long `Container` list (`mp4,mkv,webm,avi,mov,ts,m2ts,flv,wmv,3gp,mpg,mpegts,vob,ogv,m4v,…`), a long `VideoCodec` list (`h264,hevc,h265,vp8,vp9,av1,mpeg2video,mpeg4,vc1,…`), and a long `AudioCodec` list (`aac,ac3,eac3,dts,truehd,flac,mp3,mp2,opus,vorbis,pcm,alac,…`).
  - `Type: "Audio"` with the same broad audio-codec list.
- **`CodecProfiles`** — **empty.** Each entry adds constraints (max resolution/level/ref-frames) that, if unmet, *force* transcoding. Empty = no constraints.
- **`ContainerProfiles`** — **empty**, same reasoning.
- **`SubtitleProfiles`** — declare what MPV renders so embedded subs don't force a remux: `srt, ass, ssa, subrip, pgssub, dvdsub, vtt` with `Method: "Embed"` (and `"External"` for sidecars).
- **`TranscodingProfiles`** — **empty, or a single HLS safety-net.** Empty ⇒ the server has no transcode target and won't transcode; *one* HLS/h264+aac profile lets the rare unsupported source degrade gracefully. **Whether/when to include it is an open decision — see [doc 10 §10.4](10-CONSIDERATIONS-AND-DECISIONS.md)** (don't restate a recommendation here).
- **Bitrate** — set `MaxStreamingBitrate`/`MaxStaticBitrate` very high or omit ⇒ bitrate never triggers transcoding.

> The official web client's profile is browser-constrained on purpose. Ours should be the **opposite**: maximally permissive. Schemas to model: `DeviceProfile`, `DirectPlayProfile`, `TranscodingProfile`, `SubtitleProfile` (all present in the spec).

### Step 2 — build the stream URL (hand it to MPV)

- **Direct play (raw file):**
  ```
  GET {server}/Videos/{itemId}/stream?static=true&mediaSourceId={MediaSourceId}&playSessionId={PlaySessionId}&api_key={token}
  ```
  (ops `GetVideoStream` / `GetVideoStreamByContainer` for the `…/stream.{container}` form). `static=true` forces the raw file with no codec negotiation.
- **Direct stream (remux):** same endpoint **without** `static=true` (only when `SupportsDirectStream` and not DirectPlay).
- Alternatively, use the `DirectStreamUrl` / `TranscodingUrl` the server returns in `MediaSourceInfo` (prepend `{server}` + token). Prefer our own `static=true` URL when `SupportsDirectPlay`.

### Step 3 — transcoding/HLS fallback (only if we kept a transcoding profile)

```
GET {server}/Videos/{itemId}/master.m3u8?DeviceId={deviceId}&MediaSourceId={id}&PlaySessionId={psid}&VideoCodec=h264&AudioCodec=aac&api_key={token}
```
(tag `DynamicHls`, 9 endpoints). MPV plays the HLS playlist directly. On stop, free the transcode: `DELETE /Videos/ActiveEncodings?deviceId=…&playSessionId=…` (the Stopped report usually triggers cleanup, but explicit is safer).

### Step 4 — playback reporting (keeps resume & "now playing" correct)

> **Built (2026-11-29):** `api::playstate` + `app/src/playstate.rs` report start, progress (every 10 s, and at once on pause/unpause/a jump of 3 s or more) and stopped, as `DirectPlay` with `MediaSourceId` = the item. Not yet sent: `PlaySessionId` (we don't call PlaybackInfo), `AudioStreamIndex`/`SubtitleStreamIndex`, and the >90 % mark-played rule.

All POST with JSON. **`PositionTicks` are 100-ns units** (1 s = 10,000,000 ticks). Report **start once**, **progress every ~10 s** (and immediately on pause/seek/track change), **stopped once**.

| Event | Endpoint | op | Body schema |
| --- | --- | --- | --- |
| Start | `POST /Sessions/Playing` | `ReportPlaybackStart` | `PlaybackStartInfo` |
| Progress | `POST /Sessions/Playing/Progress` | `ReportPlaybackProgress` | `PlaybackProgressInfo` |
| Stopped | `POST /Sessions/Playing/Stopped` | `ReportPlaybackStopped` | `PlaybackStopInfo` |
| (Ping) | `POST /Sessions/Playing/Ping` | `PingPlaybackSession` | keep-alive |

Fields that matter: `ItemId`, `MediaSourceId`, `PlaySessionId`, `PlayMethod` (`DirectPlay`/`DirectStream`/`Transcode`), `PositionTicks`, `IsPaused`, `IsMuted`, `VolumeLevel`, `AudioStreamIndex`, `SubtitleStreamIndex`, and `EventName` on progress (`TimeUpdate`/`Pause`/`Unpause`). Accurate `PositionTicks` on **Stopped** is what populates Continue Watching / resume.

> This is the API view of reporting; the **MPV-signal → report mapping** (which `time-pos`/`pause`/`eof` event triggers which call, throttling, the >90% mark-played heuristic) is in [doc 05 §5.4](05-MPV-INTEGRATION.md) — two views of one mechanism, keep them in sync.

> 10.11 also exposes item-scoped equivalents `POST /PlayingItems/{itemId}`, `POST /PlayingItems/{itemId}/Progress`, `DELETE /PlayingItems/{itemId}` (ops `OnPlaybackStart`/`OnPlaybackProgress`/`OnPlaybackStopped`). The `/Sessions/Playing*` family is the well-documented one — prefer it; treat `/PlayingItems/*` as the modern alias to evaluate.

## 4.6 User-data actions

| Action | Endpoint | op | Notes |
| --- | --- | --- | --- |
| Mark played | `POST /UserPlayedItems/{itemId}` | `MarkPlayedItem` | **10.11 token-scoped** path. |
| Mark unplayed | `DELETE /UserPlayedItems/{itemId}` | `MarkUnplayedItem` | |
| Favourite | `POST /UserFavoriteItems/{itemId}` | `MarkFavoriteItem` | |
| Un-favourite | `DELETE /UserFavoriteItems/{itemId}` | `UnmarkFavoriteItem` | |
| Get/set user data | `GET`/`POST /UserItems/{itemId}/UserData` | `GetItemUserData` / `UpdateItemUserData` | played %, etc. |

## 4.7 Subtitles & tracks

- **Track selection has two layers:** (1) tell the *server* via `AudioStreamIndex`/`SubtitleStreamIndex` (in PlaybackInfo and progress reports, so the dashboard/remote reflects it); (2) tell *MPV* directly (`aid`/`sid`) when direct-playing embedded tracks. Indices come from the source's `MediaStreams[]` (`Index` + `Type`).
- **External subtitle stream:** `GET /Videos/{itemId}/{mediaSourceId}/Subtitles/{index}/Stream.{format}` (op `GetSubtitle`; `.srt`/`.vtt`/`.ass`). MPV can also be pointed straight at this URL as a sub file.

## 4.8 The server WebSocket (in use since features/0010)

Read from the server's source, v12 (2026-11-27). Code: `api::socket`, `app::server_events`.

- **Connect** `ws(s)://{host}{base}/socket` with the same `Authorization: MediaBrowser …` header as every request.
  - **Not `?api_key=`:** v12 refuses it by default (`EnableLegacyAuthorization` is off; it was on in 10.11). The `ApiKey` query still works, but we have the header.
  - The server reads no `deviceId` query parameter.
- **One session:** the socket attaches to the session of the same token, `DeviceId` and `Client`. SyncPlay and remote-control messages for this device arrive on it. SyncPlay needs no capabilities call.
- **Message format:** `{ "MessageType": "<type>", "Data": <obj> }`. The server adds `ServerId` and `MessageId`.
- **Keep-alive:**
  - On connecting, the server sends `ForceKeepAlive` with `Data = 60` (its timeout, in seconds).
  - Only a `{"MessageType":"KeepAlive"}` from us counts.
  - The server reminds a socket that has been quiet for 45 s, and drops it after 60 s. On v12 that ends the session, and any SyncPlay group membership with it.
  - We send one every 20 s, and at once when asked.
- **What Koi uses today:**
  - `UserDataChanged` (`{UserId, UserDataList: [UserItemDataDto + ItemId]}`) and `LibraryChanged` (`{ItemsAdded, ItemsUpdated, ItemsRemoved, …}`): Home reloads 2 s later, with changes folded together.
  - `ServerRestarting` / `ServerShuttingDown`: we reconnect, after 1, 2 and 5 s, then every 10 s.
  - `SyncPlayCommand` / `SyncPlayGroupUpdate`: watch together (features/0010 has the full protocol).
- **Later, for remote control** ("play on this device"):
  - `GeneralCommand` (volume, audio or subtitle index, display a message…).
  - `Playstate` (PlayPause, Seek, Stop, Next…).
  - `Play` (`ItemIds`, `StartPositionTicks`, `PlayCommand`).
  - These need capabilities advertised through `POST /Sessions/Capabilities/Full`.

Sessions endpoints also include `GET /Sessions`, `POST /Sessions/{sessionId}/Playing` (`Play`), `/Command`, `/Playing/{command}` — these are for *controlling other* sessions and are out of v1 scope.

## 4.9 Implementation notes for the `api` crate

- One `Client` struct holding a **`reqwest::Client`** (async; connection-pooling, `Arc` inside so cheap to clone) + `{server}` base `Url` + the auth context (Client/Device/DeviceId/Version/Token). Calls are **async**, run as tokio tasks ([doc 02 §2.4](02-ARCHITECTURE.md)) — results marshalled back to the UI via channel + `request_repaint()`, never blocking the UI thread.
- One header-builder; every request routes through it.
- Models are hand-written serde structs, `#[serde(rename_all = "PascalCase")]`, nullable → `Option`. Start with only what each milestone needs; grow the model set per milestone, don't transcribe all 357 schemas up front.
- The `api` crate implements `core::Server` (the port trait) and maps wire DTOs ↔ `core` domain types.
- Build URLs/queries with the `url` crate; never string-concatenate query params.
- Tick helpers (`ticks_to_duration` / `duration_to_ticks`) live in `core` and are unit-tested.
- A thin typed-error enum (`thiserror`): network, http-status (with 401 distinguished for re-auth), decode, server-says.

## 4.10 The endpoint set, at a glance (v1)

```
Auth/session : POST /Users/AuthenticateByName · POST /Users/AuthenticateWithQuickConnect
               GET /QuickConnect/Enabled · POST /QuickConnect/Initiate · GET /QuickConnect/Connect
               GET /Users/Me · GET /System/Info/Public · GET /System/Info
Browse       : GET /UserViews · GET /Items · GET /UserItems/Resume · GET /Shows/NextUp
               GET /Items/Latest · GET /Items/Suggestions · GET /Items/{id}
               GET /Shows/{id}/Seasons · GET /Shows/{id}/Episodes
Images       : GET /Items/{id}/Images/{type}[/{index}]
Playback     : POST /Items/{id}/PlaybackInfo · GET /Videos/{id}/stream · (GET /Videos/{id}/master.m3u8)
Reporting    : POST /Sessions/Playing · /Sessions/Playing/Progress · /Sessions/Playing/Stopped
User data    : POST/DELETE /UserPlayedItems/{id} · POST/DELETE /UserFavoriteItems/{id}
Subtitles    : GET /Videos/{id}/{src}/Subtitles/{idx}/Stream.{fmt}
Live         : ws /socket (Authorization header)
Later        : POST /Sessions/Capabilities/Full
```

---

*See next: [05 — MPV Integration](05-MPV-INTEGRATION.md).*
