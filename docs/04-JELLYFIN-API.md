# 04 — Jellyfin API

The part of the Jellyfin API Koi uses, what it sends, and what is still planned. All of it lives in the `api` crate (`crates/api/src/`): `client.rs` (the `Client` and most calls), `auth.rs` (the `Authorization` header), `server_url.rs` (URL handling), `playstate.rs` (playback reports), `socket.rs` (the server WebSocket), `syncplay.rs` (watch together), `models.rs` (the DTOs). `releases.rs` is in the same crate but is not Jellyfin: it asks GitHub for Koi's own releases (features/0019).

- **Server:** the server in use is **v12** (12.x). Koi stays compatible with **10.11** where that is cheap; differences that still matter are marked inline.
- **Reference:** <https://api.jellyfin.org/>. Endpoint paths and operation ids below were first taken from the 10.11.11 OpenAPI spec; the WebSocket and SyncPlay details were read from the v12 server source.
- **Base of every call:** `{server}` = the validated base URL (§4.2), which may include a reverse-proxy sub-path.
- **Status words:** **Used** — Koi calls it now (the `Client` method is named). **Planned** — not built yet.

## 4.1 Authentication

**Koi signs in with username + password, or with Quick Connect.** Both give a **user access token**, which goes in the `Authorization` header on every later request. That is how every Jellyfin client works; it is not "API-consumer" auth. Koi never uses the admin-created API keys from the dashboard (those are for headless integrations).

### The Authorization header

Built in one place, `AuthContext::header_value` (`auth.rs`); every request goes through `Client::request`, which adds it.

```
Authorization: MediaBrowser Client="Koi", Device="<host name>", DeviceId="<persisted-uuid>", Version="<app version>", Token="<accessToken>"
```

- Values are double-quoted and percent-encoded the way JavaScript's `encodeURIComponent` does it (the web client's behaviour), so the hyphens of a UUID stay readable.
- `Client`, `Device`, `DeviceId`, `Version` go on every request; the server builds the session from them and its dashboard shows them. `Device` is the computer's name (`config::device_name`).
- `Token` is left out until signed in.

> **Always the `Authorization` header.** Older clients used `X-Emby-Authorization` (or `X-Emby-Token` / `X-MediaBrowser-Token`, or an `api_key` query). Those are legacy: they work only while the server's `EnableLegacyAuthorization` setting is on. It was on by default in 10.11 and is **off by default on v12**.

### Username / password — `POST /Users/AuthenticateByName` — Used (`authenticate_by_name`)

- Body: `{ "Username": "<user>", "Pw": "<password>" }` — the field is **`Pw`**, not `Password`. Users without a password send `"Pw": ""`.
- Response (`AuthenticationResult`): `AccessToken`, `User` (`UserDto`), `ServerId`, `SessionInfo`. Bad credentials → **401**.
- The setup screen warns before sending a password over plain HTTP (`Client::is_secure`).

### Quick Connect — Used (features/0011)

| Step | Call | `Client` method |
| --- | --- | --- |
| 0. enabled? | `GET /QuickConnect/Enabled` → bool (no sign-in needed) | `quick_connect_enabled` |
| 1. start | `POST /QuickConnect/Initiate` → `QuickConnectResult` | `quick_connect_initiate` |
| 2. poll | `GET /QuickConnect/Connect?secret=<Secret>` until `Authenticated` | `quick_connect_state` |
| 3. redeem | `POST /Users/AuthenticateWithQuickConnect` body `{ "Secret": … }` → `AuthenticationResult` | `authenticate_with_quick_connect` |

`QuickConnectResult` has a private **`Secret`** (kept, used to poll and redeem) and a public **`Code`** (shown; the user approves it on a device already signed in). The server reads this device's name and id from the header. A request expires after ten minutes (a 404 on poll); 401 means Quick Connect is switched off.

### Session identity and sign-out

- **DeviceId:** a UUID made once and persisted ([doc 02](02-ARCHITECTURE.md)). A stable id keeps one session on the server; a changing one leaves orphaned sessions on the dashboard.
- **`GET /Users/Me`** — Used (`current_user`). Restores a saved session: a token that still resolves to a user is valid; 401 means sign in again.
- **`POST /Sessions/Logout`** — Used (`logout`). Ends the session on the server, so the token stops working there too, not only here.
- **`GET /Users`**, falling back to **`GET /Users/Public`** for a non-administrator — Used (`users`). Puts faces to the names in a watch-together group.
- **`GET /Users/{userId}/Images/Primary`** — Used (`user_image_bytes`): the avatar.
- **`POST /UserImage?userId=`** — Used (`set_user_picture`, features/0036). Sets the user's picture. The body is the picture **base64-encoded**, because Jellyfin reads it as base64 text. The `Content-Type` is the picture's own (`image/png`, …). Afterwards `GET /Users/Me` gives the new `PrimaryImageTag`.
- **`DELETE /UserImage?userId=`** — Used (`remove_user_picture`).
- **`POST /Users/Password?userId=`** — Used (`change_password`), with `{CurrentPw, NewPw}`. A 403 means the current password is wrong.
- **`POST /QuickConnect/Authorize?code=&userId=`** — Used (`authorize_quick_connect`, features/0036). Signs in the device showing that Quick Connect code, as the user; returns `true`. A 404 means no device is waiting with that code.
- **`GET /Devices?userId=`** — Used (`devices`, features/0036). The devices signed in as the user, each with `DateLastActivity`: the server's own record of its last use, kept for devices not connected now. Administrators only (403 otherwise). `GET /Sessions` is no substitute: it lists only connected apps, and their `LastActivityDate` is moved on by each app's keep-alive, so every one reads "a few minutes ago".
- **`DELETE /Devices?id=`** — Used (`remove_device`). Signs a device out: its sessions end and its token stops working. Administrators only, so Koi offers it only to them.
- Profile also reads `UserDto.LastLoginDate` and, from `GET /Sessions`, each session's `LastActivityDate`.

## 4.2 Server discovery and URL handling

- **`GET /System/Info/Public`** — Used (`public_system_info`, unauthenticated) → `PublicSystemInfo` (`ServerName`, `Version`, `Id`). Confirms the address is really a Jellyfin server.
- **`api::connect`** turns what the user typed into candidate URLs (`server_url.rs`): accepts `host`, `http://host:8096`, `https://host/jellyfin`; tries https first, then http (self-hosters often run plain http on `:8096`); keeps any base path (reverse proxies under e.g. `/jellyfin`); strips trailing slashes. The first candidate that answers as Jellyfin wins.
- Paths are joined with `endpoint_url` and query values added through the `url` crate — never by string concatenation.
- Not used: `GET /System/Info`, `GET /System/Ping`.

## 4.3 Browsing

List endpoints return `{ Items: [BaseItemDto], TotalRecordCount, StartIndex }`; a single item returns `BaseItemDto`. Every call passes `userId` as a query parameter.

| What | Endpoint | Status | Details |
| --- | --- | --- | --- |
| Libraries | `GET /UserViews` | Used (`user_views`) | The shell's tabs and sidebar; each has a `CollectionType`. |
| Continue watching | `GET /UserItems/Resume` | Used (`resume_items`) | `mediaTypes=Video`. The 10.11+ path (not `/Items/Resume`). |
| Next up | `GET /Shows/NextUp` | Used (`next_up`) | Home. |
| Next episode of one series | `GET /Shows/NextUp?seriesId=` | Used (`next_up_in`) | `limit=1`, `enableResumable=true`, and `nextUpDateCutoff=1900-01-01` so a series not watched for over a year still counts. |
| Newest films (Home's hero) | `GET /Items` | Used (`newest_films`) | `includeItemTypes=Movie`, `imageTypes=Backdrop`, `sortBy=PremiereDate,SortName` descending, `maxPremiereDate=<today>`. |
| Recently added films | `GET /Items` | Used (`latest_items`) | `recursive=true`, `includeItemTypes=Movie`, `sortBy=DateCreated` descending. Not `/Items/Latest`: that one did not honour `IncludeItemTypes` against a real server. |
| Recently added in one library | `GET /Items/Latest?parentId=` | Used (`latest_in`) | Home's shelves; episodes come grouped into their series. |
| One item | `GET /Items/{itemId}` | Used (`item`) | The detail card and page. A single item comes with all its fields: `MediaSources` and `MediaStreams`, `Chapters`, `Trickplay`, `People`, and the user's data. |
| Seasons | `GET /Shows/{seriesId}/Seasons` | Used (`seasons`) | |
| Episodes | `GET /Shows/{seriesId}/Episodes` | Used (`episodes`) | `fields=Overview`, `enableImageTypes=Primary,Thumb`. With `isMissing=true`: the episodes the server knows of but has no file for — the detail card shows those not aired yet as upcoming. |
| Media segments | `GET /MediaSegments/{itemId}` | Used (`media_segments`) | Intro, credits, recap, preview — for skip (features/0017). Any signed-in user may ask. A server before 10.10 answers 404, read as none. |
| Filter choices | `GET /Items/Filters` | Used (`filter_options`) | The genres and years on offer to the search page's filters. |
| Suggestions, upcoming | `GET /Items/Suggestions`, `GET /Shows/Upcoming` | Not used | |

The list calls ask for `fields=Overview,Genres,OfficialRating,RemoteTrailers`; `RemoteTrailers` feeds the Trailer button, which opens the link in the browser (`external.rs`).

**`BaseItemDto` fields Koi reads** (`models.rs`): `Id`, `Name`, `Type`, `CollectionType`, `RunTimeTicks` (100 ns), `ProductionYear`, `PremiereDate`, `Overview`, `Genres`, `OfficialRating`, `CommunityRating`, `ImageTags`, `BackdropImageTags`, `ImageBlurHashes` (blurred placeholders while a picture loads, `blurhash.rs`), `UserData` (`PlaybackPositionTicks`, `Played`, `IsFavorite`, `UnplayedItemCount`), `MediaSources` (with `MediaStreams`), `Chapters`, `Trickplay`, `People`, `IndexNumber` / `ParentIndexNumber`, `SeriesId` / `SeasonId`.

### Search

`GET /Items` with `searchTerm`, `recursive=true` and `includeItemTypes` — Used (`search`). The search page's filters add `years`, `genres` (`|`-separated), `isPlayed`, `filters=IsResumable`, `isFavorite`, `sortBy` / `sortOrder` (`api::ItemFilter`). An empty term matches everything, so the filters alone decide. The dedicated search-hints endpoint is not used.

## 4.4 Images

- **Item pictures:** `GET /Items/{itemId}/Images/{type}` — Used (`image_bytes`). Types: `Primary`, `Backdrop`, `Thumb`, `Logo`, and `Chapter/{n}` for chapter pictures. Query: `maxWidth` and the image's `tag` (from `ImageTags` / `BackdropImageTags`, for cache-busting). The request carries the `Authorization` header like any other.
- **Trickplay tile sheets:** `GET /Videos/{itemId}/Trickplay/{width}/{sheet}.jpg` — Used (`image_bytes` with `ImageType::Trickplay`). Fetched at the size they were made (scaling would move the tiles); the layout comes from the item's `Trickplay` field.
- **A picture URL for someone else to fetch:** `public_image_url` builds `/Items/{id}/Images/{type}?maxWidth=…&tag=…` without a token. Jellyfin serves item pictures without authentication; Discord uses it to show the poster of what is playing (features/0020).
- Fetching and decoding are in the app (`images.rs`): a tokio task per picture, at most a few at once (a `Semaphore`), decoded with `spawn_blocking`, cached.

## 4.5 Playback

### What Koi does now

1. The detail page has the item (`GET /Items/{id}`), with its `MediaSources[0].MediaStreams`. `tracks.rs` turns those into the audio and subtitle choices and maps the chosen ones to mpv's track numbers.
2. The stream URL is built by hand — `direct_stream_url`:
   ```
   {server}/Videos/{itemId}/stream?static=true&api_key={token}
   ```
   `static=true` asks for the original file, with no negotiation. The token goes in the query because mpv fetches the URL itself and cannot easily add a header.
3. An external subtitle file the user chose gets its own URL — `subtitle_url`, `GET /Videos/{itemId}/{mediaSourceId}/Subtitles/{index}/0/Stream.{format}` (`srt`, `ass` or `vtt`), with the token in the query too — and is handed to mpv beside the video.
4. mpv plays the file directly ([doc 05](05-MPV-INTEGRATION.md)). The reports use `PlayMethod: DirectPlay`.

> **Checked live (2026-11-29):** both URLs send the token as `api_key`, and films and subtitles play from the test server (v12) with its default settings. The v12 refusal of `api_key` applies to the WebSocket (§4.8), not to these stream URLs. `ApiKey` is the current query name if a later server stops accepting `api_key` here too.

### Planned: `POST /Items/{itemId}/PlaybackInfo` with a DeviceProfile

Not built. What it would add: the server's choice of source and method, a **`PlaySessionId`** for the stream URL and every report, and a way to play what mpv cannot.

- **op** `GetPostedPlaybackInfo`, body `PlaybackInfoDto`: `UserId`, `MaxStreamingBitrate`, `StartTimeTicks`, `AudioStreamIndex`, `SubtitleStreamIndex`, `MediaSourceId`, `AutoOpenLiveStream=true`, `DeviceProfile`.
- **Response** (`PlaybackInfoResponse`): `MediaSources` (each with `Id`, `Container`, `SupportsDirectPlay`, `SupportsDirectStream`, `SupportsTranscoding`, `TranscodingUrl`, `DirectStreamUrl`, `MediaStreams`) and `PlaySessionId`.
- The server matches the DeviceProfile against each source and prefers **DirectPlay > DirectStream (remux) > Transcode**.

**The DeviceProfile — "mpv plays everything."** The server should choose DirectPlay for almost everything:

- **`DirectPlayProfiles`** — broad catch-alls: `Type: "Video"` with a long `Container` list (`mp4,mkv,webm,avi,mov,ts,m2ts,flv,wmv,3gp,mpg,mpegts,vob,ogv,m4v,…`), `VideoCodec` list (`h264,hevc,h265,vp8,vp9,av1,mpeg2video,mpeg4,vc1,…`) and `AudioCodec` list (`aac,ac3,eac3,dts,truehd,flac,mp3,mp2,opus,vorbis,pcm,alac,…`); `Type: "Audio"` with the same audio codecs.
- **`CodecProfiles`**, **`ContainerProfiles`** — empty. Each entry is a constraint that, unmet, forces a transcode.
- **`SubtitleProfiles`** — what mpv renders, so embedded subtitles never force a remux: `srt, ass, ssa, subrip, pgssub, dvdsub, vtt` with `Method: "Embed"` (and `"External"` for sidecar files).
- **`TranscodingProfiles`** — empty, or one HLS h264+aac safety net. Whether to include it is open — see [doc 10 §10.1](10-CONSIDERATIONS-AND-DECISIONS.md).
- **Bitrate** — `MaxStreamingBitrate` / `MaxStaticBitrate` very high or left out, so bitrate never triggers a transcode.

The web client's profile is limited by the browser on purpose; Koi's should be the opposite. Schemas to model: `DeviceProfile`, `DirectPlayProfile`, `TranscodingProfile`, `SubtitleProfile`.

With PlaybackInfo, the direct-play URL gains `mediaSourceId` and `playSessionId`; without `static=true` the same endpoint remuxes (DirectStream). The server's own `DirectStreamUrl` / `TranscodingUrl` can be used instead (prefix `{server}` and the token).

### Planned: transcoding / HLS fallback (step 3)

Only if a transcoding profile is kept. The player's Quality menu already lists transcodes, greyed out (`player_screen/parts.rs`).

```
GET {server}/Videos/{itemId}/master.m3u8?DeviceId={deviceId}&MediaSourceId={id}&PlaySessionId={psid}&VideoCodec=h264&AudioCodec=aac&ApiKey={token}
```

mpv plays the HLS playlist directly. On stop, free the transcode: `DELETE /Videos/ActiveEncodings?deviceId=…&playSessionId=…` (the Stopped report usually does it; explicit is safer).

### Step 4 — playback reporting — Used

`api::playstate` sends the reports; `crates/app/src/playstate.rs` decides when (the mapping from the player's state is in [doc 05 §5.4](05-MPV-INTEGRATION.md)). They keep resume points and Continue watching right, show the film on the server's dashboard, and let the Koi server plugin tell who in a watch-together group is still watching (ADR-0011).

| Event | Endpoint | `Client` method | Body |
| --- | --- | --- | --- |
| Start | `POST /Sessions/Playing` | `report_playing` | `ItemId`, `MediaSourceId`, `PositionTicks`, `IsPaused`, `IsMuted`, `VolumeLevel`, `PlayMethod: "DirectPlay"`, `CanSeek: true` |
| Progress | `POST /Sessions/Playing/Progress` | `report_progress` | the same, plus `EventName`: `TimeUpdate`, `Pause` or `Unpause` |
| Stopped | `POST /Sessions/Playing/Stopped` | `report_stopped` | `ItemId`, `MediaSourceId`, `PositionTicks` |

- **`PositionTicks` are 100-ns units** (1 ms = 10,000 ticks).
- **When:** start once the first picture is on screen; progress every 10 s while playing, and at once on pause, unpause or a jump of more than 3 s; stopped when the player closes, the film ends, or another item replaces it. The stopped position is the resume point.
- `MediaSourceId` is the item's own id (an item's only file), since Koi does not call PlaybackInfo.
- Sent in order from one task on the runtime; a failed report is logged and dropped.
- **Not sent yet:** `PlaySessionId` (needs PlaybackInfo), `AudioStreamIndex` / `SubtitleStreamIndex`, and marking the item played past ~90 % (the server's own rule decides that from the stopped position for now). `POST /Sessions/Playing/Ping` is not used.
- The item-scoped `POST /PlayingItems/{itemId}`, `…/Progress`, `DELETE /PlayingItems/{itemId}` exist too; Koi uses the `/Sessions/Playing*` family.

## 4.6 User-data actions

| Action | Endpoint | Status |
| --- | --- | --- |
| Mark played / unplayed | `POST` / `DELETE /UserPlayedItems/{itemId}?userId=` | Used (`set_played`); on a series it marks every episode |
| Favourite / un-favourite | `POST` / `DELETE /UserFavoriteItems/{itemId}?userId=` | Used (`set_favorite`) |
| Get / set user data | `GET` / `POST /UserItems/{itemId}/UserData` | Not used |

These are the routes since 10.9; the older `/Users/{userId}/PlayedItems/…` form is not used.

## 4.7 Subtitles and tracks

- **Now:** track choice is mpv's only. The detail card or the player's menus choose from the item's `MediaStreams` (`tracks.rs`, features/0014); embedded tracks become mpv's `aid`/`sid` numbers, an external subtitle becomes a URL (§4.5) loaded beside the video. The choice is remembered per item, and per series for its episodes. The server's own default pick (the user's language preferences) is the starting point.
- **Planned:** tell the server the choice as well — `AudioStreamIndex` / `SubtitleStreamIndex` in PlaybackInfo and in the progress reports — so its dashboard shows it.
- Indices come from `MediaStreams[]` (`Index` + `Type`, `IsExternal`).

## 4.8 The server WebSocket — Used (features/0010)

Read from the server's source, v12 (2026-11-27). Code: `api::socket` (`Client::open_socket`, `parse`), `crates/app/src/server_events.rs` (the connection loop).

- **Connect** `ws(s)://{host}{base}/socket` with the same `Authorization: MediaBrowser …` header as every request.
  - **Not `?api_key=`:** v12 refuses it by default (`EnableLegacyAuthorization` is off; it was on in 10.11). The `ApiKey` query still works, but we have the header.
  - The server reads no `deviceId` query parameter.
  - A 401 or 403 on connecting means the token's session was ended (signed out elsewhere, features/0021); Koi stops retrying.
- **One session:** the socket attaches to the session of the same token, `DeviceId` and `Client`. SyncPlay and remote-control messages for this device arrive on it. SyncPlay needs no capabilities call.
- **Capabilities:** on every connection (a restarted server forgets) Koi sends `POST /Sessions/Capabilities/Full` (`report_capabilities`): `PlayableMediaTypes: [Video, Audio]`, `SupportedCommands: ["DisplayMessage"]`, `SupportsMediaControl: true` (without it the dashboard shows no controls, "Send message" among them), `SupportsPersistentIdentifier: true`, and `IconUrl` (the Koi logo) for the device list.
- **Message format:** `{ "MessageType": "<type>", "Data": <obj> }`. The server adds `ServerId` and `MessageId`.
- **Keep-alive:**
  - On connecting, the server sends `ForceKeepAlive` with `Data = 60` (its timeout, in seconds).
  - Only a `{"MessageType":"KeepAlive"}` from us counts.
  - The server reminds a socket that has been quiet for 45 s, and drops it after 60 s. On v12 that ends the session, and any SyncPlay group membership with it.
  - We send one every 20 s, and at once when asked.
- **What Koi uses today:**
  - `UserDataChanged` (`{UserId, UserDataList: [UserItemDataDto + ItemId]}`) and `LibraryChanged` (`{ItemsAdded, ItemsUpdated, ItemsRemoved, …}`): Home reloads 2 s later, with changes folded together.
  - `ServerRestarting` / `ServerShuttingDown`: we reconnect, after 1, 2 and 5 s, then every 10 s.
  - `UserUpdated` / `UserDeleted`: the signed-in user changed or was removed on the server.
  - `GeneralCommand` with `Name: "DisplayMessage"` (`Arguments`: `Header`, `Text`, `TimeoutMs`): the dashboard's "Send message", shown as a notice (`notice.rs`).
  - `SyncPlayCommand` / `SyncPlayGroupUpdate`: watch together (§4.8.1).
  - Anything else is logged by its type name and ignored.
- **Planned, for remote control** ("play on this device"):
  - `GeneralCommand` (volume, audio or subtitle index…), beyond `DisplayMessage`.
  - `Playstate` (PlayPause, Seek, Stop, Next…).
  - `Play` (`ItemIds`, `StartPositionTicks`, `PlayCommand`).
  - Each needs its command names added to `SupportedCommands`. Because `SupportsMediaControl` is already `true`, other apps can send `Play` / `Playstate` to Koi now; they are ignored until handled.

### 4.8.1 SyncPlay (watch together) — Used

`api::syncplay`; the group logic is in `crates/app/src/together/` (features/0010 has the full protocol).

- **Requests:** `POST /SyncPlay/New` (`syncplay_new`), `GET /SyncPlay/List` (`syncplay_list`), and `POST /SyncPlay/{Join, Leave, SetNewQueue, Pause, Unpause, Stop, Seek, Buffering, Ready, SetIgnoreWait, Ping}` (one `syncplay_*` method each).
- **Clock:** `GET /GetUtcTime` (`server_time`) — a few samples a second apart at first, then one every 30 s; the measured ping goes to the group with `Ping`.
- **Messages in:** `SyncPlayCommand` (pause, unpause, seek, stop at a server time) and `SyncPlayGroupUpdate` (joined, left, members, state, play queue), parsed into `syncplay::Command` / `GroupUpdate`.
- Positions are converted at the boundary (`syncplay::ticks_to_ms` / `ms_to_ticks`); the app works in milliseconds.

Endpoints for controlling *other* sessions — `GET /Sessions`, `POST /Sessions/{sessionId}/Playing`, `/Command`, `/Playing/{command}` — are not used.

## 4.9 How the `api` crate is built

- One `Client`: a `reqwest::Client` (connection pooling; cheap to clone), the base `Url`, and the `AuthContext` (Client, Device, DeviceId, Version, Token). Calls are `async` and run as tokio tasks; the app sends results to the UI thread over a channel and calls `request_repaint()` ([doc 02](02-ARCHITECTURE.md)). The UI thread never waits on one (ADR-0006).
- One header builder (`AuthContext::header_value`); every request routes through `Client::request` / `request_with_query`.
- Models are hand-written serde structs, `#[serde(rename_all = "PascalCase")]`, nullable fields as `Option`, grown as features need them — not all of the spec's schemas.
- The app uses these DTOs directly. There is no `core` crate or port trait in between (ADR-0012).
- URLs and queries are built with the `url` crate.
- Errors (`error.rs`, `thiserror`): `Network`, `Unauthorized` (401 kept apart for re-sign-in), `Http { status }`, `Decode`, `InvalidUrl`, `NotJellyfin`, `Socket`.
- The access token's `Debug` is redacted; it is read only to build a header or a stream URL, or to store it in the OS keychain.
- **Ticks:** Jellyfin positions are 100-ns ticks. The conversion constant is currently written out in a few places (`api::playstate`, `api::syncplay`, and `about.rs`, `segments.rs`, `series.rs` in the app) rather than one shared helper.

## 4.10 The endpoint set, at a glance

```
Auth/session : POST /Users/AuthenticateByName · POST /Users/AuthenticateWithQuickConnect
               GET /QuickConnect/Enabled · POST /QuickConnect/Initiate · GET /QuickConnect/Connect
               GET /Users/Me · GET /Users · GET /Users/Public · POST /Sessions/Logout
Profile      : POST/DELETE /UserImage · POST /Users/Password · POST /QuickConnect/Authorize
               GET/DELETE /Devices
               GET /System/Info/Public · POST /Sessions/Capabilities/Full
Browse       : GET /UserViews · GET /Items · GET /Items/Latest · GET /Items/{id} · GET /Items/Filters
               GET /UserItems/Resume · GET /Shows/NextUp
               GET /Shows/{id}/Seasons · GET /Shows/{id}/Episodes · GET /MediaSegments/{id}
Images       : GET /Items/{id}/Images/{type} · GET /Videos/{id}/Trickplay/{width}/{sheet}.jpg
               GET /Users/{id}/Images/Primary
Playback     : GET /Videos/{id}/stream?static=true · GET /Videos/{id}/{src}/Subtitles/{idx}/0/Stream.{fmt}
Reporting    : POST /Sessions/Playing · /Sessions/Playing/Progress · /Sessions/Playing/Stopped
User data    : POST/DELETE /UserPlayedItems/{id} · POST/DELETE /UserFavoriteItems/{id}
Live         : ws /socket (Authorization header)
SyncPlay     : POST /SyncPlay/{New,Join,Leave,SetNewQueue,Pause,Unpause,Stop,Seek,Buffering,Ready,SetIgnoreWait,Ping}
               GET /SyncPlay/List · GET /GetUtcTime
Planned      : POST /Items/{id}/PlaybackInfo · GET /Videos/{id}/master.m3u8 · DELETE /Videos/ActiveEncodings
               remote-control messages (GeneralCommand beyond DisplayMessage, Playstate, Play)
```

Not Jellyfin, same crate: `GET https://api.github.com/repos/{repo}/releases/latest` and the installer download (`api::releases`, features/0019).

---

*See next: [05 — MPV Integration](05-MPV-INTEGRATION.md).*
