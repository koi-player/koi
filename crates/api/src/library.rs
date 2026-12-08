//! A library's contents, a page at a time, with the filters of `GET /Items`
//! — what the collection pages scroll through.

use reqwest::Method;
use serde::Deserialize;

use crate::client::{filter_query, read_json};
use crate::models::QueryResult;
use crate::{BaseItemDto, Client, FilterOptions, ItemFilter, Result, Sort, SortBy};

/// One page of a library.
#[derive(Debug, Clone)]
pub struct LibraryPage {
    pub items: Vec<BaseItemDto>,
    /// How many items match the filters in all.
    pub total: u32,
}

impl Client {
    /// `GET /Items?parentId=` — `limit` items of library `parent_id` from
    /// `start`, narrowed and ordered by `filter` (by name when it has no
    /// order). Films, series, albums and books: what a poster shows. A
    /// books library holds nothing else, so without `Book` and `AudioBook`
    /// it showed empty.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors.
    pub async fn library_items(
        &self,
        user_id: &str,
        parent_id: &str,
        start: u32,
        limit: u32,
        filter: &ItemFilter,
    ) -> Result<LibraryPage> {
        let mut query: Vec<(&str, String)> = vec![
            ("userId", user_id.to_owned()),
            ("parentId", parent_id.to_owned()),
            ("startIndex", start.to_string()),
            ("limit", limit.to_string()),
            ("recursive", "true".to_owned()),
            (
                "includeItemTypes",
                "Movie,Series,MusicAlbum,BoxSet,MusicVideo,Video,Book,AudioBook".to_owned(),
            ),
            (
                "fields",
                "Overview,Genres,OfficialRating,RemoteTrailers".to_owned(),
            ),
            ("enableTotalRecordCount", "true".to_owned()),
        ];
        let mut filter = filter.clone();
        filter.sort.get_or_insert(Sort {
            by: SortBy::Name,
            descending: false,
        });
        filter_query(&filter, &mut query);
        let pairs: Vec<(&str, &str)> = query.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let response = self
            .request_with_query(Method::GET, "/Items", &pairs)
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(LibraryPage {
            items: result.items,
            total: result.total_record_count,
        })
    }

    /// `GET /Items/Filters?parentId=` — the genres and years in one
    /// library, for offering as its filters.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors.
    pub async fn library_filters(&self, user_id: &str, parent_id: &str) -> Result<FilterOptions> {
        let response = self
            .request_with_query(
                Method::GET,
                "/Items/Filters",
                &[
                    ("userId", user_id),
                    ("parentId", parent_id),
                    ("recursive", "true"),
                ],
            )
            .send()
            .await?;
        read_json(response).await
    }

    /// `GET /Items?parentId=` — the newest `limit` things in library
    /// `parent_id` that have a poster, newest added first: directly in it
    /// (`recursive` false: a collection library's collections, a
    /// playlist library's playlists) or anywhere below it. For a library
    /// whose newest, as `/Items/Latest` sees them, are none: it leaves
    /// collections and playlists out.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors.
    pub async fn newest_with_posters(
        &self,
        user_id: &str,
        parent_id: &str,
        limit: u32,
        recursive: bool,
    ) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                "/Items",
                &[
                    ("userId", user_id),
                    ("parentId", parent_id),
                    ("sortBy", "DateCreated"),
                    ("sortOrder", "Descending"),
                    ("limit", limit.as_str()),
                    ("recursive", if recursive { "true" } else { "false" }),
                    ("imageTypes", "Primary"),
                    ("enableImageTypes", "Primary"),
                    ("imageTypeLimit", "1"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Items/{id}/Images` — whether library `library_id` has a
    /// picture of its own: a `Primary` image someone set, not the collage
    /// Jellyfin draws for every library by itself.
    ///
    /// The server keeps no record of which it is. Its collage is always a
    /// PNG of exactly 960×540, so that is taken as the sign: a picture
    /// someone chose is very unlikely to be both.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors.
    pub async fn library_has_own_cover(&self, library_id: &str) -> Result<bool> {
        let path = format!("/Items/{library_id}/Images");
        let response = self
            .request_with_query(Method::GET, &path, &[])
            .send()
            .await?;
        let images: Vec<ImageInfo> = read_json(response).await?;
        Ok(images
            .iter()
            .any(|image| image.image_type.as_deref() == Some("Primary") && !image.is_collage()))
    }
}

/// One of an item's images, as `GET /Items/{id}/Images` lists them.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ImageInfo {
    image_type: Option<String>,
    path: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

impl ImageInfo {
    /// Jellyfin's own collage for a library: a PNG, 960×540.
    fn is_collage(&self) -> bool {
        let png = self
            .path
            .as_deref()
            .is_some_and(|path| path.to_ascii_lowercase().ends_with(".png"));
        png && self.width == Some(960) && self.height == Some(540)
    }
}
