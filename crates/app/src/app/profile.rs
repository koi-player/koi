//! Settings → Profile's asks, carried out (features/0036): what the server
//! says about the person, a new picture chosen in the system's Open dialog,
//! cropped to the square chosen and sent, the picture taken off, the password changed, another device
//! signed in by its Quick Connect code or signed out. All of it off the UI
//! thread; the answer comes back as [`AppEvent::Profile`].

use eframe::egui;

use super::KoiApp;
use crate::session::AppEvent;
use crate::shell::settings::profile::{Ask, Device, Facts, Known};
use crate::splash::avatar::Avatar;

/// The largest file Koi reads as a picture: one any camera makes, and
/// small enough to decode quickly.
const MAX_FILE: usize = 20 * 1024 * 1024;

/// The longest side a chosen picture is kept at while it is cropped. The
/// square sent is far smaller; this keeps the crop dialog's texture within
/// any GPU's limits.
const MAX_CROPPING: u32 = 2048;

/// The side of the square Koi sends. Jellyfin keeps what it is given and
/// scales it when asked; Koi shows a profile picture at most 96 points
/// across, so this is sharp at any scale with room to spare.
const SENT_SIDE: u32 = 512;

/// A picture chosen and read, to be cropped.
pub(crate) struct Picked(std::sync::Arc<image::RgbaImage>);

/// The square sent as the picture, kept to show at once and to cache.
pub(crate) struct Sent {
    /// The server's tag for it.
    tag: Option<String>,
    picture: egui::ColorImage,
    png: Vec<u8>,
}

// By hand: the pixels would fill a log.
impl std::fmt::Debug for Picked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picked({}×{})", self.0.width(), self.0.height())
    }
}

impl std::fmt::Debug for Sent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sent({:?}, {} bytes)", self.tag, self.png.len())
    }
}

/// How an ask of the profile ended.
#[derive(Debug)]
pub(crate) enum Done {
    /// The picture was taken off.
    Removed,
    /// The square chosen was sent and is now the picture.
    Sent(Box<Sent>),
    /// The Open dialog was closed without a picture.
    Cancelled,
    /// A file was chosen and is being read: the picture shows that it is
    /// busy from now, not while the Open dialog is still up.
    Reading,
    /// The file was read: its square is chosen next.
    Picked(Picked),
    PasswordChanged,
    /// What the server says about the person now.
    Facts(Facts),
    /// It worked: what to tell the user.
    Said(String),
    /// This many devices were signed out.
    DevicesSignedOut(usize),
    /// No device could be signed out: what to tell the user.
    SignOutFailed(String),
    /// It didn't work: what to tell the user.
    Failed(String),
}

/// What the server says about the person: who they are, whether Quick
/// Connect is on, and the devices signed in as them, all asked at once.
/// What can't be had is left out rather than failing the rest.
async fn facts(client: &api::Client, user_id: &str) -> Facts {
    // `/Devices` keeps when each device was last used, connected or not;
    // only an administrator may read it. `/Sessions` lists only the apps
    // connected now, and their times are moved on by each app's keep-alive,
    // so every one of them reads "a few minutes ago": they are shown as
    // connected instead.
    let (user, quick, sessions, known_devices) = tokio::join!(
        client.current_user(),
        client.quick_connect_enabled(),
        client.sessions(user_id),
        client.devices(user_id),
    );
    let user = match user {
        Ok(user) => Some(user),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the user for the profile");
            None
        }
    };
    let this = client.auth().device_id().to_owned();
    let connected: Vec<_> = sessions
        .unwrap_or_default()
        .into_iter()
        // Only theirs: an administrator may see everyone's.
        .filter(|s| s.user_id.as_deref() == Some(user_id))
        .collect();
    let mut devices: Vec<Device> = known_devices
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.last_user_id.as_deref().is_none_or(|u| u == user_id))
        .map(|d| Device {
            this: d.id == this,
            online: connected.iter().any(|s| s.device_id == d.id),
            last_active: d
                .date_last_activity
                .as_deref()
                .and_then(api::time::parse_utc),
            name: d.custom_name.filter(|n| !n.is_empty()).unwrap_or(d.name),
            client: d.app_name,
            id: d.id,
        })
        .collect();
    // Without `/Devices` (not an administrator), the connected ones.
    for session in connected {
        if devices.iter().all(|d| d.id != session.device_id) {
            devices.push(Device {
                this: session.device_id == this,
                online: true,
                last_active: None,
                id: session.device_id,
                name: session.device_name,
                client: session.client,
            });
        }
    }
    devices.sort_by_key(|d| (!d.this, !d.online, std::cmp::Reverse(d.last_active)));
    Facts::Known(Known {
        admin: user
            .as_ref()
            .and_then(|u| u.policy.as_ref())
            .is_some_and(|p| p.is_administrator),
        last_sign_in: user
            .and_then(|u| u.last_login_date)
            .as_deref()
            .and_then(api::time::parse_utc),
        quick_connect: quick.unwrap_or(false),
        devices,
        // The shell numbers it (`Shell::set_profile`).
        answer: 0,
        signing_out: false,
    })
}

impl KoiApp {
    /// Starts what Settings → Profile asked.
    pub(super) fn profile_ask(&mut self, ask: Ask) {
        let (Some(client), Some(account)) = (self.client.clone(), self.config.active_account())
        else {
            // Nothing will answer it: the shell stops waiting for it.
            if matches!(ask, Ask::SignOutDevices(_)) {
                self.shell.signed_out_devices();
            }
            return;
        };
        let user_id = account.user_id.clone();
        // The picture being cropped is let go once its square is chosen or
        // it is cancelled.
        let chosen = match ask {
            Ask::UsePicture(_) | Ask::CancelPicture | Ask::ChoosePicture => {
                self.chosen_picture.take()
            }
            _ => None,
        };
        // A square to send with no picture to cut it from: nothing to do,
        // and nothing to wait for.
        if matches!(ask, Ask::UsePicture(_)) && chosen.is_none() {
            return;
        }
        // Choosing one is busy only once a file is picked (`Reading`).
        if matches!(ask, Ask::RemovePicture | Ask::UsePicture(_)) {
            self.shell.set_picture_busy(true);
        }
        let (tx, ctx) = (self.events_tx.clone(), self.egui_ctx.clone());
        drop(self.runtime.spawn(async move {
            let done = match ask {
                Ask::Refresh => Done::Facts(facts(&client, &user_id).await),
                Ask::Authorize(code) => match client.authorize_quick_connect(&code, &user_id).await
                {
                    Ok(true) => Done::Said("Device signed in".to_owned()),
                    Ok(false) => Done::Failed("That code didn't work.".to_owned()),
                    // Jellyfin's answer to a code it isn't waiting for.
                    Err(api::Error::Http { status: 404 }) => {
                        Done::Failed("No device is waiting with that code.".to_owned())
                    }
                    Err(error) => failed(&error, "couldn't sign a device in"),
                },
                Ask::SignOutDevices(devices) => {
                    // One at a time: Jellyfin removes one device a request,
                    // and a server with many shouldn't take them all at once.
                    let mut done = 0;
                    let mut last_error = None;
                    for device in &devices {
                        match client.remove_device(device).await {
                            Ok(()) => done += 1,
                            Err(error) => last_error = Some(error),
                        }
                    }
                    match last_error {
                        Some(error) if done == 0 => {
                            tracing::warn!(%error, "couldn't sign a device out");
                            Done::SignOutFailed(crate::tasks::user_message(&error))
                        }
                        Some(error) => {
                            tracing::warn!(%error, done, "couldn't sign every device out");
                            Done::DevicesSignedOut(done)
                        }
                        None => Done::DevicesSignedOut(done),
                    }
                }
                Ask::ChoosePicture => {
                    let reading = || {
                        let _ = tx.send(AppEvent::Profile(Done::Reading));
                        ctx.request_repaint();
                    };
                    choose(reading).await
                }
                Ask::UsePicture(square) => match chosen {
                    Some(picture) => send(&client, &user_id, picture, square).await,
                    None => return,
                },
                // Nothing to ask the server: the picture was let go above.
                Ask::CancelPicture => return,
                Ask::RemovePicture => match client.remove_user_picture(&user_id).await {
                    Ok(()) => Done::Removed,
                    Err(error) => failed(&error, "couldn't remove the profile picture"),
                },
                Ask::Password { current, new } => {
                    match client.change_password(&user_id, &current, &new).await {
                        Ok(()) => Done::PasswordChanged,
                        // Jellyfin's answer to a current password that is
                        // wrong.
                        Err(api::Error::Http { status: 403 }) => {
                            Done::Failed("The current password is wrong.".to_owned())
                        }
                        Err(error) => failed(&error, "couldn't change the password"),
                    }
                }
            };
            let _ = tx.send(AppEvent::Profile(done));
            ctx.request_repaint();
        }));
    }

    /// What came of it: the new picture everywhere it shows, and a word.
    pub(super) fn on_profile(&mut self, done: Done) {
        use crate::widgets::icon::lucide;
        let (icon, words) = match done {
            Done::Removed => {
                self.shell.set_picture_busy(false);
                self.picture_changed(None, None);
                (lucide::CIRCLE_CHECK, "Picture removed".to_owned())
            }
            Done::Sent(sent) => {
                self.shell.set_picture_busy(false);
                let Sent { tag, picture, png } = *sent;
                self.picture_changed(tag, Some((picture, png)));
                (lucide::CIRCLE_CHECK, "Picture updated".to_owned())
            }
            Done::Reading => {
                self.shell.set_picture_busy(true);
                return;
            }
            Done::Picked(Picked(picture)) => {
                self.shell.set_picture_busy(false);
                let size = [picture.width() as usize, picture.height() as usize];
                let shown = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
                let texture =
                    self.egui_ctx
                        .load_texture("profile-crop", shown, egui::TextureOptions::LINEAR);
                self.shell.set_cropping(texture);
                self.chosen_picture = Some(picture);
                return;
            }
            Done::Cancelled => {
                self.shell.set_picture_busy(false);
                return;
            }
            Done::PasswordChanged => (lucide::CIRCLE_CHECK, "Password changed".to_owned()),
            Done::Facts(facts) => {
                self.shell.set_profile(facts);
                return;
            }
            Done::Said(words) => (lucide::CIRCLE_CHECK, words),
            Done::SignOutFailed(words) => {
                self.shell.signed_out_devices();
                // Asked again: the devices whose sign-out failed come back.
                self.profile_ask(Ask::Refresh);
                (lucide::CIRCLE_ALERT, words)
            }
            Done::DevicesSignedOut(count) => {
                self.shell.signed_out_devices();
                self.profile_ask(Ask::Refresh);
                let words = match count {
                    1 => "Signed out 1 device".to_owned(),
                    n => format!("Signed out {n} devices"),
                };
                (lucide::LOG_OUT, words)
            }
            Done::Failed(words) => {
                self.shell.set_picture_busy(false);
                // Asked again: devices whose sign-out failed come back.
                self.profile_ask(Ask::Refresh);
                (lucide::CIRCLE_ALERT, words)
            }
        };
        self.tell(icon, words, 3);
    }

    /// The active account's picture is now `tag`: kept with the account
    /// (other windows read it too), and shown in the account menu and
    /// Settings. A picture just sent (`sent`) shows at once, and is cached
    /// under its tag; there is no gap with the initial while it would be
    /// fetched back.
    fn picture_changed(&mut self, tag: Option<String>, sent: Option<(egui::ColorImage, Vec<u8>)>) {
        let Some(id) = self.config.active().map(str::to_owned) else {
            return;
        };
        let Some(account) = self.config.accounts.iter_mut().find(|a| a.id == id) else {
            return;
        };
        account.avatar_tag = tag;
        let account = account.clone();
        self.persist
            .save_config(&self.config, &self.paths.config_file);
        self.persist.account(
            &self.paths.accounts_file,
            crate::accounts::Change::Upsert(account.clone()),
        );
        // The picture sent shows whatever the server answered: without a
        // tag yet, loading by tag would show the initial instead. Cached
        // only under a tag, which is what the cache is keyed by.
        if let Some((picture, png)) = sent {
            if let Some(tag) = account.avatar_tag.as_deref() {
                crate::splash::avatar::save(
                    &self.runtime,
                    &self.paths.shared_cache_dir,
                    &account.user_id,
                    tag,
                    png,
                );
            }
            let texture =
                self.egui_ctx
                    .load_texture("splash-avatar", picture, egui::TextureOptions::LINEAR);
            self.shell.set_avatar(Avatar::from_texture(texture.clone()));
            self.account_pictures
                .replace(&account.id, Avatar::from_texture(texture));
            return;
        }
        // Each picture is cached by its tag, so a new tag is fetched anew.
        let load = || {
            Avatar::load(
                &self.runtime,
                &self.paths.shared_cache_dir,
                self.client.as_ref(),
                &account.user_id,
                account.avatar_tag.as_deref(),
                &self.egui_ctx,
            )
        };
        self.shell.set_avatar(load());
        self.account_pictures.replace(&account.id, load());
    }
}

/// Asks for a picture in the system's Open dialog and reads it, for its
/// square to be chosen.
async fn choose(reading: impl FnOnce()) -> Done {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Choose a profile picture")
        .add_filter("Pictures", &["jpg", "jpeg", "png", "webp"])
        .pick_file()
        .await
    else {
        return Done::Cancelled;
    };
    reading();
    let bytes = file.read().await;
    if bytes.len() > MAX_FILE {
        return Done::Failed("That picture is larger than 20 MB.".to_owned());
    }
    let picture = tokio::task::spawn_blocking(move || read(&bytes))
        .await
        .ok()
        .flatten();
    match picture {
        Some(picture) => Done::Picked(Picked(std::sync::Arc::new(picture))),
        None => {
            Done::Failed("That picture couldn't be read. Choose a JPEG, PNG or WebP.".to_owned())
        }
    }
}

/// The picture in `bytes`, no longer than [`MAX_CROPPING`] on either side.
fn read(bytes: &[u8]) -> Option<image::RgbaImage> {
    crate::ui_thread::must_not_block("reading a chosen picture");
    let picture = image::load_from_memory(bytes).ok()?;
    let picture = if picture.width().max(picture.height()) > MAX_CROPPING {
        picture.resize(
            MAX_CROPPING,
            MAX_CROPPING,
            image::imageops::FilterType::Triangle,
        )
    } else {
        picture
    };
    Some(picture.to_rgba8())
}

/// Cuts `square` (`[left, top, side]`) out of `picture`, at most
/// [`SENT_SIDE`] across, as a PNG (which keeps transparency); then sends
/// it as the user's picture.
async fn send(
    client: &api::Client,
    user_id: &str,
    picture: std::sync::Arc<image::RgbaImage>,
    square: [u32; 3],
) -> Done {
    let cut = tokio::task::spawn_blocking(move || cut(&picture, square))
        .await
        .ok()
        .flatten();
    let Some((picture, png)) = cut else {
        return Done::Failed("That picture couldn't be prepared.".to_owned());
    };
    if let Err(error) = client.set_user_picture(user_id, &png, "image/png").await {
        return failed(&error, "couldn't send the profile picture");
    }
    // The server names the new picture by a tag of its own.
    match client.current_user().await {
        Ok(user) => Done::Sent(Box::new(Sent {
            tag: user.primary_image_tag,
            picture,
            png,
        })),
        Err(error) => failed(&error, "couldn't read the new profile picture's tag"),
    }
}

/// The square, scaled down to [`SENT_SIDE`] if larger: for the screen,
/// and as a PNG.
fn cut(
    picture: &image::RgbaImage,
    [left, top, side]: [u32; 3],
) -> Option<(egui::ColorImage, Vec<u8>)> {
    crate::ui_thread::must_not_block("cropping the chosen picture");
    let square = image::imageops::crop_imm(picture, left, top, side, side).to_image();
    let square = if side > SENT_SIDE {
        image::imageops::resize(
            &square,
            SENT_SIDE,
            SENT_SIDE,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        square
    };
    let mut png = Vec::new();
    square
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    let pixels = [
        usize::try_from(square.width()).ok()?,
        usize::try_from(square.height()).ok()?,
    ];
    let shown = egui::ColorImage::from_rgba_unmultiplied(pixels, square.as_raw());
    Some((shown, png))
}

/// Logs `error` and says it in the user's words.
fn failed(error: &api::Error, what: &'static str) -> Done {
    tracing::warn!(%error, "{what}");
    Done::Failed(crate::tasks::user_message(error))
}
