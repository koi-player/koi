//! `api` — the Jellyfin HTTP client adapter for Koi.
//!
//! Owns the wire DTOs, the async [`reqwest`] client, and the
//! `Authorization: MediaBrowser …` header that every request carries
//! (see `docs/04-JELLYFIN-API.md`). Built against Jellyfin 12.x; 10.11 is kept working where it costs little.
//!
//! Async is confined to this layer (`docs/02 §2.7`); the UI crate stays
//! synchronous and only ever polls for results.

// Tests legitimately use `unwrap`/`expect`; the ban applies to non-test code
// only (docs/06 §6.3). Opt out for the unit-test cfg.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
// `must_use_candidate` (pedantic) flags virtually every `&self -> T` getter and
// builder — noise for this API surface. Opt out crate-wide (docs/06 §6.2).
#![allow(clippy::must_use_candidate)]

mod auth;
mod client;
mod error;
pub mod koi_enhanced;
mod library;
mod models;
pub mod playstate;
pub mod profile;
pub mod releases;
pub mod remote;
mod server_url;
pub mod socket;
pub mod syncplay;
pub mod time;
pub mod transcode;

pub use auth::{AccessToken, AuthContext};
pub use client::{Client, ImageFetch, Validators, connect};
pub use error::{Error, Result};
pub use library::LibraryPage;
pub use models::{
    AuthenticationResult, BaseItemDto, BaseItemPerson, ChapterInfo, FilterOptions, ImageTags,
    ImageType, ItemFeature, ItemFilter, MediaSegmentDto, MediaSourceInfo, MediaStreamDto,
    NameIdPair, PublicSystemInfo, QuickConnectResult, SegmentKind, SeriesStatus, Sort, SortBy,
    TrickplayInfo, UserDto, UserItemDataDto, UserPolicy, VideoFilter,
};
