//! The signed-in user's own profile (features/0036): their picture, their
//! password, signing another device in with its Quick Connect code, and
//! signing a device out. Jellyfin 10.9's routes, which take the user as a
//! query parameter; a user may change their own without being an
//! administrator (signing a device out excepted).

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::client::{Client, check, read_json};
use crate::error::Result;

impl Client {
    /// `POST /UserImage?userId=` — makes `bytes` (a picture of `mime` type,
    /// the picture's own; Koi sends `image/png`) the user's picture. Jellyfin reads the body as
    /// base64, not as the raw file.
    ///
    /// # Errors
    /// [`crate::Error::Http`] if the server refuses it (400 for a picture
    /// it can't read, 403 for someone else's), [`crate::Error::Network`] if
    /// unreachable.
    pub async fn set_user_picture(&self, user_id: &str, bytes: &[u8], mime: &str) -> Result<()> {
        let response = self
            .request_with_query(Method::POST, "/UserImage", &[("userId", user_id)])
            .header(reqwest::header::CONTENT_TYPE, mime)
            .body(base64(bytes))
            .send()
            .await?;
        check(response).await.map(drop)
    }

    /// `DELETE /UserImage?userId=` — takes the user's picture away, so the
    /// first letter of their name shows instead.
    ///
    /// # Errors
    /// As for [`Client::set_user_picture`].
    pub async fn remove_user_picture(&self, user_id: &str) -> Result<()> {
        let response = self
            .request_with_query(Method::DELETE, "/UserImage", &[("userId", user_id)])
            .send()
            .await?;
        check(response).await.map(drop)
    }

    /// `POST /Users/Password?userId=` — changes the user's password from
    /// `current` to `new`.
    ///
    /// # Errors
    /// [`crate::Error::Http`] with 403 when `current` is wrong,
    /// [`crate::Error::Network`] if unreachable.
    pub async fn change_password(&self, user_id: &str, current: &str, new: &str) -> Result<()> {
        let body = PasswordChange {
            current_pw: current,
            new_pw: new,
        };
        let response = self
            .request_with_query(Method::POST, "/Users/Password", &[("userId", user_id)])
            .json(&body)
            .send()
            .await?;
        check(response).await.map(drop)
    }

    /// `POST /QuickConnect/Authorize?code=&userId=` — signs in the device
    /// showing `code` (Quick Connect, started on that device) as the user.
    /// Whether the server took it.
    ///
    /// # Errors
    /// [`crate::Error::Http`] with 404 for a code the server doesn't know
    /// (mistyped, or expired), [`crate::Error::Unauthorized`] with Quick
    /// Connect switched off, [`crate::Error::Network`] if unreachable.
    pub async fn authorize_quick_connect(&self, code: &str, user_id: &str) -> Result<bool> {
        let response = self
            .request_with_query(
                Method::POST,
                "/QuickConnect/Authorize",
                &[("code", code), ("userId", user_id)],
            )
            .send()
            .await?;
        read_json(response).await
    }

    /// `GET /Devices?userId=` — the devices signed in as `user_id`, each
    /// with when it was last used (kept by the server, unlike a session's
    /// time, which a connected app's keep-alive moves on). Administrators
    /// only.
    ///
    /// # Errors
    /// [`crate::Error::Http`] with 403 for someone not an administrator,
    /// [`crate::Error::Network`] if unreachable.
    pub async fn devices(&self, user_id: &str) -> Result<Vec<DeviceInfo>> {
        let response = self
            .request_with_query(Method::GET, "/Devices", &[("userId", user_id)])
            .send()
            .await?;
        read_json::<Devices>(response).await.map(|d| d.items)
    }

    /// `DELETE /Devices?id=` — signs the device `device_id` out: its
    /// sessions end and its sign-in stops working. Administrators only.
    ///
    /// # Errors
    /// [`crate::Error::Http`] with 403 for someone not an administrator,
    /// [`crate::Error::Network`] if unreachable.
    pub async fn remove_device(&self, device_id: &str) -> Result<()> {
        let response = self
            .request_with_query(Method::DELETE, "/Devices", &[("id", device_id)])
            .send()
            .await?;
        check(response).await.map(drop)
    }
}

/// `DeviceInfoDto` — a device signed in to the server, modelling only what
/// Koi reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct DeviceInfo {
    /// The device's id: what [`Client::remove_device`] takes.
    pub id: String,
    pub name: String,
    /// A name the administrator gave it, if any.
    pub custom_name: Option<String>,
    /// The app on it: "Jellyfin Web", "Koi", …
    pub app_name: String,
    /// Who used it last.
    pub last_user_id: Option<String>,
    /// When it was last used, in Jellyfin's UTC form.
    pub date_last_activity: Option<String>,
}

/// The `{ "Items": [...] }` around `GET /Devices`' answer.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Devices {
    #[serde(default)]
    items: Vec<DeviceInfo>,
}

/// The body of `POST /Users/Password`. Private and never logged: no
/// `Debug`.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct PasswordChange<'a> {
    current_pw: &'a str,
    new_pw: &'a str,
}

/// Standard base64, with padding: what Jellyfin decodes a picture's body
/// from. Small enough not to need a crate.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
    }
}
