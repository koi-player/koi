//! Background async work that feeds the UI (`docs/02 §2.4`).
//!
//! These run on the tokio runtime and return their result as an [`AppEvent`].
//! Async stays confined here; the egui code is synchronous (`docs/06 §6.4`).

use api::{AccessToken, AuthContext, BaseItemDto, Client, UserDto};

use crate::media::HomeData;
use crate::secrets;
use crate::session::AppEvent;

/// Connect to `server`, authenticate with username/password, and report the
/// outcome. Used by the "Connect" button.
pub(crate) async fn login(
    server: String,
    username: String,
    password: String,
    auth: AuthContext,
) -> AppEvent {
    let (client, info) = match api::connect(&server, auth).await {
        Ok(pair) => pair,
        Err(error) => return AppEvent::LoginFailed(user_message(&error)),
    };
    match client.authenticate_by_name(&username, &password).await {
        Ok(result) => match result.access_token {
            Some(token) => connected_event(
                client.base_url().to_owned(),
                info.server_name,
                result.user,
                token,
            ),
            None => AppEvent::LoginFailed("the server did not return an access token".to_owned()),
        },
        Err(error) => AppEvent::LoginFailed(user_message(&error)),
    }
}

/// Validate a saved token against `server` to restore a session without a fresh
/// login. A 401 means the token expired (so it's cleared); any other failure
/// keeps it and simply falls back to the login form.
pub(crate) async fn restore(
    server: String,
    account_id: String,
    auth_base: AuthContext,
) -> AppEvent {
    // The credential store is a blocking OS call: not for an async worker.
    let lookup_id = account_id.clone();
    let Some(token) = tokio::task::spawn_blocking(move || secrets::load_token(&lookup_id))
        .await
        .ok()
        .flatten()
    else {
        return AppEvent::RestoreFailed;
    };
    let auth = auth_base.with_token(token.clone());
    let Ok(client) = Client::new(&server, auth) else {
        return AppEvent::RestoreFailed;
    };
    match client.current_user().await {
        Ok(user) => connected_event(server, None, Some(user), token),
        Err(api::Error::Unauthorized) => {
            // Token is stale — drop it so we don't keep retrying with it.
            let _ = tokio::task::spawn_blocking(move || secrets::delete_token(&account_id)).await;
            AppEvent::RestoreFailed
        }
        Err(_) => AppEvent::RestoreFailed,
    }
}

/// Load everything the home screen shows, in one shot. The four browse calls run
/// concurrently; a failed row degrades to empty rather than failing the page, so
/// a partial outage still renders what it can.
pub(crate) async fn load_home(client: Client, user_id: String) -> AppEvent {
    let (resume, next_up, latest, libraries) = tokio::join!(
        client.resume_items(&user_id, 12),
        client.next_up(&user_id, 16),
        client.latest_items(&user_id, 18),
        client.user_views(&user_id),
    );
    let latest = row("recently added", latest);
    let data = HomeData::build(
        &row("continue watching", resume),
        &row("next up", next_up),
        &latest,
        &row("libraries", libraries),
    );
    AppEvent::HomeData(data)
}

/// Unwrap one home row, logging (but swallowing) a failure as an empty row.
fn row(label: &str, result: api::Result<Vec<BaseItemDto>>) -> Vec<BaseItemDto> {
    result.unwrap_or_else(|error| {
        tracing::warn!(row = label, %error, "home row failed to load");
        Vec::new()
    })
}

fn connected_event(
    server_url: String,
    server_name: Option<String>,
    user: Option<UserDto>,
    token: AccessToken,
) -> AppEvent {
    let mut user_id = String::new();
    let mut user_name = String::new();
    let mut avatar_tag = None;
    if let Some(user) = user {
        user_id = user.id.unwrap_or_default();
        user_name = user.name.unwrap_or_default();
        avatar_tag = user.primary_image_tag;
    }
    AppEvent::Connected {
        server_url,
        server_name,
        user_id,
        user_name,
        avatar_tag,
        token,
    }
}

/// Map an API error to a clear, specific, user-facing message. The M0 exit
/// criterion wants unreachable / not-Jellyfin / wrong-password / server-error to
/// each read distinctly.
pub(crate) fn user_message(error: &api::Error) -> String {
    match error {
        api::Error::Network(_) => {
            "Couldn't reach the server. Check the address and that it's online.".to_owned()
        }
        api::Error::NotJellyfin { .. } => {
            "That address responded, but it doesn't look like a Jellyfin server.".to_owned()
        }
        api::Error::Unauthorized => "Incorrect username or password.".to_owned(),
        api::Error::InvalidUrl(_) => "That isn't a valid server address.".to_owned(),
        api::Error::Http { status } => format!("The server returned an error (HTTP {status})."),
        api::Error::Decode(_) => "The server's response couldn't be understood.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_errors_get_distinct_messages() {
        let messages = [
            user_message(&api::Error::Unauthorized),
            user_message(&api::Error::NotJellyfin {
                url: "https://x".to_owned(),
            }),
            user_message(&api::Error::InvalidUrl("x".to_owned())),
            user_message(&api::Error::Http { status: 503 }),
        ];
        // Wrong-credentials message is specific; the HTTP one carries the code.
        assert!(messages[0].to_lowercase().contains("password"));
        assert!(messages[3].contains("503"));
        // All distinct and non-empty.
        for (i, a) in messages.iter().enumerate() {
            assert!(!a.is_empty());
            for b in &messages[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
