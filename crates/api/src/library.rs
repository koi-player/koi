//! A library's contents, a page at a time, with the filters of `GET /Items`
//! (features/0026): what the collection pages scroll through.

use reqwest::Method;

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
    /// order). Films, series and albums: what a poster shows.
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
                "Movie,Series,MusicAlbum,BoxSet,MusicVideo,Video".to_owned(),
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
}
