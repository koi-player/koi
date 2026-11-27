//! The server WebSocket (features/0010) against a small local WebSocket
//! server: the things v12 is strict about. Public API only.

#![allow(clippy::unwrap_used, clippy::expect_used)]
// The handshake callback's error type is tungstenite's, not ours.
#![allow(clippy::result_large_err)]

use std::sync::{Arc, Mutex};

use api::socket::{ClientMessage, ServerMessage};
use api::{AccessToken, AuthContext, Client};
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

#[tokio::test]
async fn the_socket_signs_in_with_the_header_and_answers_keep_alives() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(None::<(String, Option<String>)>));

    let server_seen = Arc::clone(&seen);
    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut socket =
            tokio_tungstenite::accept_hdr_async(tcp, |request: &Request, response: Response| {
                let auth = request
                    .headers()
                    .get("Authorization")
                    .and_then(|value| value.to_str().ok())
                    .map(ToOwned::to_owned);
                *server_seen.lock().unwrap() = Some((request.uri().to_string(), auth));
                Ok(response)
            })
            .await
            .unwrap();
        socket
            .send(Message::text(
                r#"{"MessageType":"ForceKeepAlive","Data":60}"#,
            ))
            .await
            .unwrap();
        // Whatever Koi sends next.
        let reply = socket.next().await.unwrap().unwrap();
        socket.close(None).await.unwrap();
        reply
    });

    let auth = AuthContext::new("Koi", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("secret-token"));
    let client = Client::new(&format!("http://{address}/"), auth).unwrap();
    let (mut sender, mut receiver) = client.open_socket().await.unwrap();

    let first = receiver.next().await.unwrap().unwrap();
    assert!(matches!(
        first,
        ServerMessage::ForceKeepAlive { timeout_secs: 60 }
    ));
    sender.send(ClientMessage::KeepAlive).await.unwrap();

    let reply = server.await.unwrap();
    assert_eq!(
        reply.into_text().unwrap().as_str(),
        r#"{"MessageType":"KeepAlive"}"#
    );
    let (path, auth) = seen.lock().unwrap().clone().unwrap();
    // v12 refuses `?api_key=`: the token goes in the header, nowhere else.
    assert_eq!(path, "/socket");
    let auth = auth.expect("no Authorization header on the socket");
    assert!(auth.starts_with("MediaBrowser "), "{auth}");
    assert!(auth.contains(r#"Token="secret-token""#), "{auth}");
    assert!(auth.contains(r#"DeviceId="device-id""#), "{auth}");
}
