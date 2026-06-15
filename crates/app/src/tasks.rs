//! Background async work that feeds the UI (`docs/02 §2.4`).
//!
//! These run on the tokio runtime and return their result as an [`AppEvent`].
//! Async stays confined here; the egui code is synchronous (`docs/06 §6.4`).

use api::{AccessToken, AuthContext, Client, UserDto};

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
    let client = match api::connect(&server, auth).await {
        Ok((client, _info)) => client,
        Err(error) => return AppEvent::LoginFailed(user_message(&error)),
    };
    match client.authenticate_by_name(&username, &password).await {
        Ok(result) => match result.access_token {
            Some(token) => connected_event(client.base_url().to_owned(), result.user, token),
            None => AppEvent::LoginFailed("the server did not return an access token".to_owned()),
        },
        Err(error) => AppEvent::LoginFailed(user_message(&error)),
    }
}

/// Validate a saved token against `server` to restore a session without a fresh
/// login. A 401 means the token expired (so it's cleared); any other failure
/// keeps it and simply falls back to the login form.
pub(crate) async fn restore(server: String, auth_base: AuthContext) -> AppEvent {
    let Some(token) = secrets::load_token() else {
        return AppEvent::RestoreFailed;
    };
    let auth = auth_base.with_token(token.clone());
    let Ok(client) = Client::new(&server, auth) else {
        return AppEvent::RestoreFailed;
    };
    match client.current_user().await {
        Ok(user) => connected_event(server, Some(user), token),
        Err(api::Error::Unauthorized) => {
            // Token is stale — drop it so we don't keep retrying with it.
            let _ = secrets::delete_token();
            AppEvent::RestoreFailed
        }
        Err(_) => AppEvent::RestoreFailed,
    }
}

fn connected_event(server_url: String, user: Option<UserDto>, token: AccessToken) -> AppEvent {
    let (user_id, user_name) = user
        .map(|u| (u.id.unwrap_or_default(), u.name.unwrap_or_default()))
        .unwrap_or_default();
    AppEvent::Connected {
        server_url,
        user_id,
        user_name,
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
