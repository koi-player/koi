# Jellyfin API

Read this before calling the server. It lists the endpoints Koi uses, what it sends, and the quirks that cost time to find. All of it is in the `api` crate (`crates/api/src/`): `client.rs` (the `Client` and most calls), `auth.rs` (the `Authorization` header), `server_url.rs`, `library.rs`, `transcode.rs`, `playstate.rs`, `remote.rs`, `profile.rs`, `socket.rs`, `syncplay.rs`, `koi_enhanced.rs`, `models.rs`. `releases.rs` is not Jellyfin: it asks GitHub for Koi's own releases.

- **Server:** 12.x is in use. Koi stays compatible with **10.11** where that is cheap; differences that matter are marked inline.
- **Reference:** <https://api.jellyfin.org/>. The WebSocket and SyncPlay details were read from the v12 server source.
- **Base of every call:** `{server}`, the validated base URL, which may include a reverse-proxy sub-path.

## Authentication

**Koi signs in with username and password, or with Quick Connect.** Both give a **user access token**, which goes in the `Authorization` header on every later request. Koi never uses the admin-created API keys from the dashboard (those are for headless integrations).

### The Authorization header

Built in one place, `AuthContext::header_value` (`auth.rs`); every request goes through `Client::request`, which adds it.

```
Authorization: MediaBrowser Client="Koi", Device="<host name>", DeviceId="<persisted-uuid>", Version="<app version>", Token="<accessToken>"
```

- Values are double-quoted and percent-encoded like JavaScript's `encodeURIComponent` (the web client's behaviour), so a UUID's hyphens stay readable.
- `Client`, `Device`, `DeviceId` and `Version` go on every request; the server builds the session from them. `Device` is the computer's name (`config::device_name`). `Token` is left out until signed in.

> **Always the `Authorization` header.** `X-Emby-Authorization`, `X-Emby-Token`, `X-MediaBrowser-Token` and an `api_key` query are legacy: they work only while the server's `EnableLegacyAuthorization` is on, which it was by default in 10.11 and **is not on v12**. (Stream URLs are the exception, below.)

### Username and password: `POST /Users/AuthenticateByName` (`authenticate_by_name`)

- Body: `{ "Username": "<user>", "Pw": "<password>" }`. The field is **`Pw`**, not `Password`. A user without a password sends `"Pw": ""`.
- Response (`AuthenticationResult`): `AccessToken`, `User`, `ServerId`, `SessionInfo`. Bad credentials are a **401**.
- The setup screen warns before sending a password over plain HTTP (`Client::is_secure`).

### Quick Connect

| Step | Call | `Client` method |
| --- | --- | --- |
| 0. enabled? | `GET /QuickConnect/Enabled` → bool (no sign-in needed) | `quick_connect_enabled` |
| 1. start | `POST /QuickConnect/Initiate` → `QuickConnectResult` | `quick_connect_initiate` |
| 2. poll | `GET /QuickConnect/Connect?secret=<Secret>` until `Authenticated` | `quick_connect_state` |
| 3. redeem | `POST /Users/AuthenticateWithQuickConnect` with `{ "Secret": … }` → `AuthenticationResult` | `authenticate_with_quick_connect` |

`QuickConnectResult` has a private **`Secret`** (used to poll and redeem) and a public **`Code`** (shown; the user approves it on a device already signed in). A request expires after ten minutes (a 404 on poll); a 401 means Quick Connect is switched off.

### Session, user and profile

- **DeviceId** is a UUID made once per window and kept. A stable id keeps one session on the server; a changing one leaves orphaned sessions on the dashboard.
- **`GET /Users/Me`** (`current_user`) restores a saved session: a token that still resolves to a user is valid; 401 means sign in again.
- **`POST /Sessions/Logout`** (`logout`) ends the session on the server, so the token stops working there too.
- **`GET /Users`**, falling back to **`GET /Users/Public`** for a non-administrator (`users`): faces for the names in a watch-together group.
- **`GET /Users/{userId}/Images/Primary`** (`user_image_bytes`): the avatar.
- **`POST /UserImage?userId=`** (`set_user_picture`): the body is the picture **base64-encoded**, because Jellyfin reads it as base64 text, with the picture's own `Content-Type`. Afterwards `GET /Users/Me` gives the new `PrimaryImageTag`. **`DELETE /UserImage?userId=`** (`remove_user_picture`).
- **`POST /Users/Password?userId=`** (`change_password`) with `{CurrentPw, NewPw}`. A 403 means the current password is wrong.
- **`POST /QuickConnect/Authorize?code=&userId=`** (`authorize_quick_connect`) signs in the device showing that code; a 404 means no device is waiting with it.
- **`GET /Devices?userId=`** (`devices`): the devices signed in as the user, each with `DateLastActivity`, the server's own record of last use. Administrators only (403 otherwise). `GET /Sessions` is no substitute: it lists only connected apps, and each app's keep-alive moves its `LastActivityDate`, so every one reads "a few minutes ago".
- **`DELETE /Devices?id=`** (`remove_device`) signs a device out. Administrators only.

## Server discovery and URLs

- **`GET /System/Info/Public`** (`public_system_info`, no sign-in) → `ServerName`, `Version`, `Id`. Confirms an address is really Jellyfin.
- **`api::connect`** turns what the user typed into candidate URLs (`server_url.rs`): accepts `host`, `http://host:8096` or `https://host/jellyfin`; tries https first, then http (self-hosters often run plain http on `:8096`); keeps a base path; strips trailing slashes. The first candidate that answers as Jellyfin wins.
- Paths are joined with `endpoint_url`, and query values added through the `url` crate, never by string concatenation.
- **A failed response becomes an error only through `client::check`** (or `read_json`, which uses it), so the log carries the server's reason, not just "HTTP 400".

## Browsing

List endpoints return `{ Items: [BaseItemDto], TotalRecordCount, StartIndex }`. Every call passes `userId` as a query parameter.

| What | Endpoint | `Client` method | Notes |
| --- | --- | --- | --- |
| Libraries | `GET /UserViews` | `user_views` | The tabs and sidebar; each has a `CollectionType`. |
| A library's page | `GET /Items?parentId=` | `library_items` | Paged, with `api::ItemFilter`'s filters and sort (`library.rs`); its filter choices from `GET /Items/Filters` (`library_filters`). |
| Continue watching | `GET /UserItems/Resume` | `resume_items` | `mediaTypes=Video`. The 10.11+ path, not `/Items/Resume`. |
| Next up | `GET /Shows/NextUp` | `next_up` | Home. |
| Next episode of one series | `GET /Shows/NextUp?seriesId=` | `next_up_in` | `limit=1`, `enableResumable=true`, and `nextUpDateCutoff=1900-01-01` so a series not watched for over a year still counts. |
| Newest films (Home's hero) | `GET /Items` | `newest_films` | `includeItemTypes=Movie`, `imageTypes=Backdrop`, `sortBy=PremiereDate,SortName` descending, `maxPremiereDate=<today>`. |
| Recently added films | `GET /Items` | `latest_items` | `recursive=true`, `includeItemTypes=Movie`, `sortBy=DateCreated` descending. Not `/Items/Latest`, which ignored `IncludeItemTypes` on a real server. |
| Recently added in one library | `GET /Items/Latest?parentId=` | `latest_in` | Home's shelves; episodes come grouped into their series. |
| Similar | `GET /Items/{itemId}/Similar` | `similar` | What's next over a film's credits. |
| One item | `GET /Items/{itemId}` | `item` | Comes with all its fields: `MediaSources`, `MediaStreams`, `Chapters`, `Trickplay`, `People`, user data. |
| Seasons | `GET /Shows/{seriesId}/Seasons` | `seasons` | |
| Episodes | `GET /Shows/{seriesId}/Episodes` | `episodes` | `fields=Overview`, `enableImageTypes=Primary,Thumb`. With `isMissing=true`: episodes the server knows of but has no file for, shown as upcoming when not aired yet. |
| Media segments | `GET /MediaSegments/{itemId}` | `media_segments` | Intro, credits, recap, preview, for skip. A server before 10.10 answers 404, read as none. |
| Filter choices | `GET /Items/Filters` | `filter_options` | The genres and years on offer. |

The list calls ask for `fields=Overview,Genres,OfficialRating,RemoteTrailers`; `RemoteTrailers` feeds the Trailer button, which opens the browser (`external.rs`).

**Search:** `GET /Items` with `searchTerm`, `recursive=true` and `includeItemTypes` (`search`). Filters add `years`, `genres` (`|`-separated), `isPlayed`, `filters=IsResumable`, `isFavorite`, `sortBy`/`sortOrder` (`api::ItemFilter`). An empty term matches everything, so the filters alone decide.

**`BaseItemDto` fields Koi reads** (`models.rs`): `Id`, `Name`, `Type`, `CollectionType`, `RunTimeTicks`, `ProductionYear`, `PremiereDate`, `Overview`, `Genres`, `OfficialRating`, `CommunityRating`, `ImageTags`, `BackdropImageTags`, `ImageBlurHashes` (placeholders while a picture loads), `UserData` (`PlaybackPositionTicks`, `Played`, `IsFavorite`, `UnplayedItemCount`), `MediaSources` with `MediaStreams`, `Chapters`, `Trickplay`, `People`, `IndexNumber`/`ParentIndexNumber`, `SeriesId`/`SeasonId`. Models are hand-written with only the fields used, checked against real JSON in `crates/api/tests/fixtures/`.

## Images

- **Item pictures:** `GET /Items/{itemId}/Images/{type}` (`image_bytes`). Types `Primary`, `Backdrop`, `Thumb`, `Logo`, and `Chapter/{n}`. Query: `maxWidth` and the image's `tag` (for cache-busting).
- **Trickplay tile sheets:** `GET /Videos/{itemId}/Trickplay/{width}/{sheet}.jpg`, fetched at the size they were made (scaling would move the tiles); the layout comes from the item's `Trickplay` field.
- **A picture URL for someone else to fetch** (`public_image_url`), without a token: Jellyfin serves item pictures without authentication. Discord uses it for the poster of what's playing.
- Fetching and decoding are in the app (`images.rs`): a task per picture, a few at once (a `Semaphore`), decoded on `spawn_blocking`, cached.

## Playback

1. The item (`GET /Items/{id}`) has `MediaSources[0].MediaStreams`; `tracks.rs` turns them into the audio and subtitle choices.
2. **Original quality is direct play:** `direct_stream_url` builds `{server}/Videos/{itemId}/stream?static=true&api_key={token}`. `static=true` asks for the original file.
3. **Any other quality is a transcode** (`transcode.rs`): `POST /Items/{id}/PlaybackInfo` with direct play and direct stream switched off, the chosen bit rate as `MaxStreamingBitrate`, the audio index, a device profile asking for HLS, and `SubtitleStreamIndex: -1`. With no subtitle named, the server burns the user's default into the picture, while Koi draws its own over the video. The answer's `TranscodingUrl` is made absolute, given the token, and has `MaxHeight`, `MaxWidth` and `VideoBitrate` set, because the server picks the resolution itself unless told. The answer's `PlaySessionId` goes in every report. **`DELETE /Videos/ActiveEncodings?deviceId=&playSessionId=`** (`stop_encoding`) frees a transcode on stop.
4. **Auto quality** goes by a speed test: `GET /Playback/BitrateTest?size=` (`bitrate_test`), timed on our side. Its result is kept.
5. An external subtitle gets its own URL: `subtitle_url`, `GET /Videos/{itemId}/{mediaSourceId}/Subtitles/{index}/0/Stream.{srt|ass|vtt}`.

> **Stream URLs carry the token as `api_key`.** mpv fetches them itself and can't easily add a header. Films, transcodes and subtitles play this way from a v12 server with default settings. v12's refusal of `api_key` applies to the WebSocket, not to these URLs. `ApiKey` is the current query name if a later server stops accepting `api_key` here too.

### Reports

`api::playstate` sends them; `crates/app/src/playstate.rs` decides when ([mpv](mpv.md#reporting-to-jellyfin)). They keep resume points and Continue watching right and show the film on the server's dashboard.

| Event | Endpoint | `Client` method | Body |
| --- | --- | --- | --- |
| Start | `POST /Sessions/Playing` | `report_playing` | `ItemId`, `MediaSourceId`, `PlaySessionId`, `PositionTicks`, `IsPaused`, `IsMuted`, `VolumeLevel`, `PlayMethod` (`DirectPlay` or `Transcode`), `AudioStreamIndex`, `SubtitleStreamIndex` (`-1` for none), `CanSeek` |
| Progress | `POST /Sessions/Playing/Progress` | `report_progress` | the same, plus `EventName`: `TimeUpdate`, `Pause` or `Unpause` |
| Stopped | `POST /Sessions/Playing/Stopped` | `report_stopped` | `ItemId`, `MediaSourceId`, `PlaySessionId`, `PositionTicks` |

- **`PositionTicks` are 100-ns units** (1 ms = 10,000 ticks; `api::time`).
- Sent in order from one task; a failed report is logged and dropped. `POST /Sessions/Playing/Ping` isn't used.

## User data

| Action | Endpoint | `Client` method |
| --- | --- | --- |
| Mark played or unplayed | `POST`/`DELETE /UserPlayedItems/{itemId}?userId=` (on a series it marks every episode) | `set_played` |
| Favourite or not | `POST`/`DELETE /UserFavoriteItems/{itemId}?userId=` | `set_favorite` |

These are the routes since 10.9; the older `/Users/{userId}/PlayedItems/…` form isn't used.

## The server WebSocket

Code: `api::socket` (`Client::open_socket`, `parse`), `crates/app/src/server_events.rs` (the connection loop).

- **Connect** `ws(s)://{host}{base}/socket` with the same `Authorization` header as every request. **Not `?api_key=`**: v12 refuses it by default. A 401 or 403 on connecting means the token's session was ended (signed out elsewhere), and Koi stops retrying.
- **One session:** the socket attaches to the session of the same token, `DeviceId` and `Client`. SyncPlay and remote-control messages for this device arrive on it.
- **Capabilities:** on every connection (a restarted server forgets) Koi sends `POST /Sessions/Capabilities/Full` (`report_capabilities`): `PlayableMediaTypes`, `SupportedCommands`, `SupportsMediaControl: true` (without it the dashboard shows no controls and other apps can't cast to Koi), `SupportsPersistentIdentifier: true`, `IconUrl` and the device profile. **Each `SupportedCommands` name must be one of Jellyfin's `GeneralCommandType`s**, or the server refuses the whole report with a 400 (it's `Back`, not `GoBack`). The list is `COMMANDS` in `server_events.rs`.
- **Format:** `{ "MessageType": "<type>", "Data": <obj> }`; the server adds `ServerId` and `MessageId`.
- **Keep-alive:** on connecting the server sends `ForceKeepAlive` with its timeout (60 s). Only a `{"MessageType":"KeepAlive"}` from us counts; a socket quiet for 60 s is dropped, and on v12 that ends the session and any SyncPlay membership. We send one every 20 s, and at once when asked.
- **Messages handled:**
  - `UserDataChanged` and `LibraryChanged`: Home reloads 2 s later, changes folded together; watched marks update.
  - `ServerRestarting`/`ServerShuttingDown`: reconnect after 1, 2 and 5 s, then every 10 s.
  - `UserUpdated`/`UserDeleted`: the signed-in user changed or was removed.
  - `GeneralCommand`: `DisplayMessage` (a notice) and the remote-control commands in `COMMANDS`.
  - `Play` and `Playstate`: Koi as a cast target (below).
  - `SyncPlayCommand`/`SyncPlayGroupUpdate`: watch together.
  - Anything else is logged by its type name and ignored.

### Remote control

`remote.rs`, both ways.

- **Koi being controlled:** `Play` (`ItemIds`, `StartPositionTicks`, `PlayCommand`), `Playstate` (play/pause, seek, stop, next…) and `GeneralCommand` arrive over the socket and are parsed into `RemoteCommand`.
- **Koi controlling another session:** `GET /Sessions` (`sessions`) lists who can be driven; `POST /Sessions/{id}/Playing` (`session_play`), `POST /Sessions/{id}/Playing/{command}` (`session_playstate`) and `POST /Sessions/{id}/Command` (`session_command`) drive it. The Cast button uses these.

### SyncPlay (watch together)

`api::syncplay`; the group logic is in `crates/app/src/together/`.

- **Requests:** `POST /SyncPlay/New`, `GET /SyncPlay/List`, and `POST /SyncPlay/{Join, Leave, SetNewQueue, Pause, Unpause, Stop, Seek, Buffering, Ready, SetIgnoreWait, Ping}`, one `syncplay_*` method each.
- **Clock:** `GET /GetUtcTime` (`server_time`), a few samples a second apart at first, then one every 30 s; the measured ping goes to the group with `Ping`.
- **Messages in:** `SyncPlayCommand` (pause, unpause, seek, stop at a server time) and `SyncPlayGroupUpdate` (joined, left, members, state, play queue), parsed into `syncplay::Command` and `GroupUpdate`.
- Positions are converted at the boundary (`syncplay::ticks_to_ms`/`ms_to_ticks`); the app works in milliseconds.

## Koi Enhanced

`GET /KoiEnhanced/Info` (`koi_enhanced`), once per server after signing in. A 404 means the plugin isn't installed; otherwise the answer says which features are on. Unknown fields, feature ids and states are ignored. Its `Koi` field is the range of Koi versions the plugin works with (`>=0.0.3`); `compatibility.json` at this repository's root, served at koi-player.app, can narrow it per plugin version after a release, and wins. When this Koi is outside the range (official builds only) or the plugin is older than `MIN_PLUGIN`, every feature is off and Settings says which side to update. The plugin's own repository (`../koi-enhanced-plugin`, `docs/SPEC.md`) is the one description of it.

## How the `api` crate is built

- One `Client`: a `reqwest::Client` (pooled, cheap to clone), the base `Url`, and the `AuthContext`. Calls are `async` tasks; the app sends results to the UI thread over a channel.
- Models are hand-written serde structs, `#[serde(rename_all = "PascalCase")]`, nullable fields as `Option`, grown as features need them. The Jellyfin OpenAPI spec is large and breaks full code generators.
- Errors (`error.rs`): `Network`, `Unauthorized` (kept apart, for signing in again), `Http { status }`, `Decode`, `InvalidUrl`, `NotJellyfin`, `Socket`, `Protocol`.
- The access token's `Debug` is redacted; it is read only to build a header or a stream URL, or to store it in the keychain.
