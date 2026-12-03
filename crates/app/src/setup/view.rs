//! Drawing the setup screen (features/0011): the splash's grey wall, a dim
//! pool behind a centred column, and in it one step at a time — a round
//! glass badge, a title, a line of explanation, the fields, the main
//! action, and a status line that only appears once a wait has lasted long
//! enough to notice.
//!
//! Everything is a shared component (`ui::components`) and every number a
//! token (`ui::tokens::setup`). The view changes the [`Setup`] through its
//! methods and hands back whatever work that asks for.

use eframe::egui::{
    self, Align, Align2, Color32, Id, Key, Layout, Mesh, Rect, RichText, UiBuilder, Vec2, pos2,
};

use super::{Busy, Command, Quick, Setup, Step};
use crate::ui::components::{Button, GlassLoader, Progress, StepDots, TextField};
use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::motion::{self, Policy, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, setup as tokens, space, text};
use crate::widgets::icon::{self, lucide};

/// The names of the setup's controls — what a screen reader says, and what
/// the tests and scenarios find them by.
pub(crate) const ADDRESS_LABEL: &str = "Server address";
pub(crate) const CONTINUE_LABEL: &str = "Continue";
pub(crate) const USERNAME_LABEL: &str = "Username";
pub(crate) const PASSWORD_LABEL: &str = "Password";
pub(crate) const SIGN_IN_LABEL: &str = "Sign in";
pub(crate) const QUICK_CONNECT_LABEL: &str = "Use Quick Connect";
pub(crate) const CHANGE_SERVER_LABEL: &str = "Change server";
pub(crate) const CONTINUE_ANYWAY_LABEL: &str = "Continue anyway";
pub(crate) const BACK_LABEL: &str = "Back";
pub(crate) const USE_PASSWORD_LABEL: &str = "Use a password instead";
pub(crate) const NEW_CODE_LABEL: &str = "Get a new code";
/// What the step dots are called.
pub(crate) const DOTS_LABEL: &str = "Getting started";

/// How many steps the dots count: the server, and signing in.
const STEPS: usize = 2;

/// Where the step dots go: centred just above the column's top — with the
/// form, in its dim pool, where they are seen (at the window's bottom they
/// were lost). The column is the same on every
/// step, so they stay put.
#[must_use]
fn dots_place(column_x: f32, top: f32) -> Rect {
    use crate::ui::tokens::dots;
    Rect::from_center_size(
        pos2(column_x, top - dots::ABOVE - dots::DOT * 0.5),
        Vec2::new(crate::ui::components::step_dots::width(STEPS), dots::DOT),
    )
}

/// Draws the setup screen over the whole of `ui`, and returns the work the
/// user's input asks for this frame.
pub(crate) fn show(ui: &mut egui::Ui, setup: &mut Setup) -> Option<Command> {
    // The wall is dark in both modes, so the glass and the fields on it are
    // drawn as dark mode: light glass would carry white words.
    color::drawn_as(color::Appearance::Dark, || draw(ui, setup))
}

fn draw(ui: &mut egui::Ui, setup: &mut Setup) -> Option<Command> {
    let ctx = ui.ctx().clone();
    let screen = ui.max_rect();
    let id = ui.scope_id().with("setup");

    // The wall drifts on the motion clock, as the splash's does; with
    // motion switched off it stands still and asks for no frames.
    let moving = motion::policy(&ctx) != Policy::Off;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "seconds since start: small, and only a drift"
    )]
    let elapsed = if moving {
        motion::now(&ctx) as f32
    } else {
        0.0
    };
    crate::splash::plain_wall(ui, id.with("wall"), screen, elapsed);
    if moving {
        ctx.request_repaint();
    }

    // The column is centred on last frame's height of it.
    // One column for every step, the same height, its content from the
    // top: the badge, the title and the step dots are in the same place on
    // every step, so moving on changes what is in it, not where it is.
    let column = Rect::from_center_size(
        screen.center(),
        Vec2::new(tokens::COLUMN, tokens::COLUMN_HEIGHT),
    );
    dim_behind(ui.painter(), column);

    // Each step rises and fades in as it is entered.
    let entering = motion::animate_from(
        &ctx,
        id.with(("enter", setup.entered())),
        0.0,
        1.0,
        Preset::Smooth,
    )
    .clamp(0.0, 1.0);
    let top = column.top() + tokens::ENTER_RISE * (1.0 - entering);
    let area = Rect::from_min_size(
        pos2(column.left(), top),
        Vec2::new(tokens::COLUMN, screen.bottom() - top),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(area)
            .layout(Layout::top_down(Align::Center)),
    );
    child.set_opacity(entering);
    child.spacing_mut().item_spacing = Vec2::new(space::S, space::S);

    // An address it was given, still being looked up: only a loader, in
    // the middle of the column — the first step would flash past on the
    // way to signing in. Cancel stays, in case the server is slow to
    // answer.
    if setup.looking_up_given() {
        child.add_space(tokens::COLUMN_HEIGHT * 0.35);
        let _ = child.add(GlassLoader::new("Looking up the server"));
        let cancel = setup.cancellable() && child.add(Button::plain("Cancel")).clicked();
        return cancel.then_some(Command::Cancel);
    }

    let command = match setup.step() {
        Step::Server => server_step(&mut child, setup, id),
        Step::Insecure => insecure_step(&mut child, setup, id),
        Step::SignIn => sign_in_step(&mut child, setup, id),
        Step::QuickConnect => quick_connect_step(&mut child, setup, id),
    };

    // How far along the setup is: the server, then signing in.
    let step = match setup.step() {
        Step::Server | Step::Insecure => 0,
        Step::SignIn | Step::QuickConnect => 1,
    };
    // Above the column, and under an id of their own, the same on every
    // step: moving on slides the capsule along instead of drawing a new
    // row of dots that animates in again.
    ui.push_id("setup-dots", |ui| {
        let _ = ui.put(
            dots_place(column.center().x, column.top()),
            StepDots::new(step, STEPS, DOTS_LABEL),
        );
    });
    command
}

/// The first step: where the server is.
fn server_step(ui: &mut egui::Ui, setup: &mut Setup, id: Id) -> Option<Command> {
    let title = if setup.first_launch() {
        "Welcome"
    } else {
        "Connect to your server"
    };
    header(
        ui,
        id,
        lucide::SERVER,
        title,
        "Enter your Jellyfin server's address to begin.",
    );

    let busy = setup.busy().is_some();
    let wrong = setup.error().is_some();
    let mut submit = false;
    ui.add_enabled_ui(!busy, |ui| {
        let field = ui.add(
            TextField::new(&mut setup.address, ADDRESS_LABEL)
                .icon(lucide::GLOBE)
                .size(Size::Large)
                .width(tokens::COLUMN)
                .error(wrong),
        );
        focus_on_entry(ui, id, setup.entered(), &field);
        caption(ui, "For example jellyfin.example.com or 192.168.1.20:8096");
        ui.add_space(space::S);
        submit |= ui.add(primary(CONTINUE_LABEL)).clicked();
    });
    submit |= enter_pressed(ui);
    status_slot(ui, status_of(setup, id));
    if setup.cancellable() && ui.add(quiet(BACK_LABEL)).clicked() {
        return Some(Command::Cancel);
    }
    if submit { setup.submit_server() } else { None }
}

/// The server only answers over plain HTTP: say what that means, and let
/// the user decide.
fn insecure_step(ui: &mut egui::Ui, setup: &mut Setup, id: Id) -> Option<Command> {
    let name = setup
        .found()
        .map_or_else(|| "This server".to_owned(), |found| found.name.clone());
    header(
        ui,
        id,
        lucide::SHIELD_ALERT,
        "Connection not secure",
        &format!(
            "{name} only answers over plain HTTP. Your password, and what you watch, would \
             travel unencrypted, where others on the network could read them. That's common \
             on a home network, but not safe over the internet."
        ),
    );
    ui.add_space(space::S);
    if ui
        .add(
            Button::glass(CONTINUE_ANYWAY_LABEL)
                .size(Size::Large)
                .min_width(tokens::COLUMN),
        )
        .clicked()
    {
        setup.accept_insecure();
    }
    if ui.add(quiet(BACK_LABEL)).clicked() {
        return setup.back();
    }
    None
}

/// Username and password, or Quick Connect.
fn sign_in_step(ui: &mut egui::Ui, setup: &mut Setup, id: Id) -> Option<Command> {
    let (name, version, quick_connect) =
        setup.found().map_or((String::new(), None, false), |found| {
            (
                found.name.clone(),
                found.version.clone(),
                found.quick_connect,
            )
        });
    // Which server, and which Jellyfin: "Living Room · Jellyfin 12.4.0".
    let subtitle = match (name.is_empty(), version) {
        (true, _) => "Your Jellyfin server".to_owned(),
        (false, Some(version)) => format!("{name} · Jellyfin {version}"),
        (false, None) => name,
    };
    header(ui, id, lucide::USER, "Sign in", &subtitle);

    let busy = setup.busy().is_some();
    let wrong = setup.error().is_some();
    let mut submit = false;
    let mut command = None;
    ui.add_enabled_ui(!busy, |ui| {
        let user = ui.add(
            TextField::new(&mut setup.username, USERNAME_LABEL)
                .icon(lucide::USER)
                .size(Size::Large)
                .width(tokens::COLUMN),
        );
        let password = ui.add(
            TextField::new(&mut setup.password, PASSWORD_LABEL)
                .icon(lucide::LOCK)
                .password(true)
                .size(Size::Large)
                .width(tokens::COLUMN)
                .error(wrong),
        );
        // A remembered username: straight to the password.
        let first = if setup.username.is_empty() {
            &user
        } else {
            &password
        };
        focus_on_entry(ui, id, setup.entered(), first);
        ui.add_space(space::S);
        submit |= ui.add(primary(SIGN_IN_LABEL)).clicked();
        if quick_connect
            && ui
                .add(
                    Button::glass(QUICK_CONNECT_LABEL)
                        .icon(lucide::SMARTPHONE)
                        .size(Size::Large)
                        .min_width(tokens::COLUMN),
                )
                .clicked()
        {
            command = setup.start_quick_connect();
        }
    });
    submit |= enter_pressed(ui);
    status_slot(ui, status_of(setup, id));
    if ui.add(quiet(CHANGE_SERVER_LABEL)).clicked() {
        return setup.back();
    }
    if submit {
        return setup.submit_sign_in();
    }
    command
}

/// The Quick Connect code, and what to do with it.
fn quick_connect_step(ui: &mut egui::Ui, setup: &mut Setup, id: Id) -> Option<Command> {
    let name = setup
        .found()
        .map_or_else(|| "your server".to_owned(), |found| found.name.clone());
    header(
        ui,
        id,
        lucide::SMARTPHONE,
        "Quick Connect",
        &format!(
            "On a phone or computer that's already signed in to {name}, open Quick Connect \
             in the settings and enter this code."
        ),
    );
    ui.add_space(space::S);

    // One layout whatever state it is in — the code, the status slot and
    // a row for the button — so nothing moves when a code expires.
    let mut command = None;
    let quick = setup.quick().clone();
    let (digits, current) = match &quick {
        Quick::Code(digits) => (digits.as_str(), true),
        _ => ("······", false),
    };
    code(ui, digits, current);
    let status = match &quick {
        Quick::Starting => Status::Waiting(id.with(("quick", setup.attempt())), "Getting a code…"),
        Quick::Code(_) => {
            Status::Waiting(id.with(("quick", setup.attempt())), "Waiting for approval…")
        }
        Quick::Expired => Status::Problem("This code has expired. Codes last ten minutes."),
        Quick::Failed(message) => Status::Problem(message),
    };
    status_slot(ui, status);
    // The button's row is there whether or not the button is.
    let (row, _) = ui.allocate_exact_size(
        Vec2::new(tokens::COLUMN, Size::Large.height()),
        egui::Sense::hover(),
    );
    if matches!(quick, Quick::Expired | Quick::Failed(_))
        && ui.put(row, primary(NEW_CODE_LABEL)).clicked()
    {
        command = setup.start_quick_connect();
    }
    ui.add_space(space::S);
    if ui.add(quiet(USE_PASSWORD_LABEL)).clicked() {
        return setup.back();
    }
    command
}

/// A step's top: a round glass badge with `glyph`, the title, and a line
/// or two of explanation.
fn header(ui: &mut egui::Ui, id: Id, glyph: char, title: &str, explanation: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::BADGE), egui::Sense::hover());
    let body = Liquid::new(Glass::Regular).radius(CAPSULE).paint(
        ui,
        id.with("badge"),
        rect,
        &Interaction::rest(),
    );
    label::draw(
        ui.painter(),
        body.rect.center(),
        Align2::CENTER_CENTER,
        &glyph.to_string(),
        icon::font(tokens::BADGE_ICON),
        color::on_picture::PRIMARY,
    );
    ui.add_space(space::M);
    ui.label(
        RichText::new(title)
            .font(text::title())
            .color(color::on_picture::PRIMARY),
    );
    ui.add(
        egui::Label::new(
            RichText::new(explanation)
                .font(text::body())
                .color(color::on_picture::SECONDARY),
        )
        .wrap(),
    );
    ui.add_space(space::M);
}

/// The one main action of a step: solid, the column's width.
fn primary(label: &str) -> Button<'_> {
    Button::prominent(label).min_width(tokens::COLUMN)
}

/// A way out or back: no body until hovered.
fn quiet(label: &str) -> Button<'_> {
    Button::plain(label).size(Size::Medium)
}

fn caption(ui: &mut egui::Ui, words: &str) {
    ui.label(
        RichText::new(words)
            .font(text::caption())
            .color(color::on_picture::TERTIARY),
    );
}

/// Whether Enter was pressed this frame (and nothing else had it).
fn enter_pressed(ui: &egui::Ui) -> bool {
    ui.input(|i| i.key_pressed(Key::Enter))
}

/// Puts the keyboard in `field` the first frame a step is shown, so the
/// user can type at once.
fn focus_on_entry(ui: &egui::Ui, id: Id, entered: u32, field: &egui::Response) {
    let key = id.with("focused");
    if ui.data(|d| d.get_temp::<u32>(key)) != Some(entered) {
        field.request_focus();
        ui.data_mut(|d| d.insert_temp(key, entered));
    }
}

/// What a step's status slot shows.
#[derive(Clone, Copy)]
enum Status<'a> {
    /// Nothing: the slot is empty, its room kept.
    Empty,
    /// Something went wrong, in these words.
    Problem(&'a str),
    /// This is being waited for; `Id` names the wait, so a new one starts
    /// the delay again.
    Waiting(Id, &'a str),
}

/// What the setup is waiting for or what went wrong, for its status slot.
fn status_of(setup: &Setup, id: Id) -> Status<'_> {
    if let Some(error) = setup.error() {
        return Status::Problem(error);
    }
    match setup.busy() {
        Some(Busy::FindingServer) => {
            Status::Waiting(id.with(setup.attempt()), "Looking for your server…")
        }
        Some(Busy::SigningIn) => Status::Waiting(id.with(setup.attempt()), "Signing in…"),
        None => Status::Empty,
    }
}

/// The status slot: always the same size — two lines of text, the
/// column's width — whatever it shows, so nothing on the screen moves when
/// an error or a wait appears, changes or goes — a field or button that
/// jumped would be clicked in the wrong place. A problem longer than two lines ends in "…"; a wait shows
/// only once it has lasted [`tokens::STATUS_DELAY`].
fn status_slot(ui: &mut egui::Ui, status: Status<'_>) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(tokens::COLUMN, status_height()),
        egui::Sense::hover(),
    );
    match status {
        Status::Empty => {}
        Status::Problem(words) => {
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
            let mut job = egui::text::LayoutJob::simple(
                words.to_owned(),
                text::body(),
                color::DESTRUCTIVE,
                tokens::COLUMN,
            );
            job.wrap.max_rows = tokens::STATUS_ROWS;
            job.wrap.break_anywhere = false;
            job.halign = Align::Center;
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            ui.painter().galley(
                pos2(rect.center().x, rect.top()),
                galley,
                color::DESTRUCTIVE,
            );
        }
        Status::Waiting(id, words) => waiting(ui, rect, id, words),
    }
}

/// How tall the status slot is: its rows of body text, and never shorter
/// than a spinner.
fn status_height() -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a couple of rows")]
    let rows = tokens::STATUS_ROWS as f32;
    (text::line_height(text::body().size) * rows).max(crate::ui::tokens::progress::SPINNER)
}

/// A spinner and `words`, centred on the first line of `rect` — shown only
/// after [`tokens::STATUS_DELAY`]; until then, nothing. `id` names the
/// wait: a new id starts the delay again.
fn waiting(ui: &mut egui::Ui, rect: Rect, id: Id, words: &str) {
    let now = ui.input(|i| i.time);
    let since_id = id.with("since");
    let since = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(since_id, || now));
    if now - since < tokens::STATUS_DELAY {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(tokens::STATUS_DELAY));
        return;
    }
    let shown = motion::animate_from(ui.ctx(), id.with("shown"), 0.0, 1.0, Preset::FadeQuick);
    let font = text::body();
    let width = label::measure(ui, words, font.clone()).x;
    let spinner = crate::ui::tokens::progress::SPINNER;
    let line = text::line_height(font.size).max(spinner);
    let total = spinner + space::S + width;
    let left = rect.center().x - total * 0.5;
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                pos2(left, rect.top()),
                Vec2::new(total, line),
            ))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.set_opacity(shown);
    row.spacing_mut().item_spacing.x = space::S;
    row.add(Progress::spinner(words));
    label::draw(
        row.painter(),
        pos2(left + spinner + space::S, rect.top() + line * 0.5),
        Align2::LEFT_CENTER,
        words,
        font,
        color::on_picture::SECONDARY.gamma_multiply(shown),
    );
}

/// The Quick Connect code, large, as two halves of three — dimmed when
/// it is a stand-in, not a code to type.
fn code(ui: &mut egui::Ui, digits: &str, current: bool) {
    let ink = if current {
        color::on_picture::PRIMARY
    } else {
        color::on_picture::TERTIARY
    };
    let font = text::display();
    let split = digits
        .char_indices()
        .nth(3)
        .map_or(digits.len(), |(at, _)| at);
    let (first, second) = digits.split_at(split);
    let height = text::line_height(font.size);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(tokens::COLUMN, height), egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Code {digits}"))
    });
    let centre = rect.center();
    let half = tokens::CODE_GAP * 0.5;
    label::draw(
        ui.painter(),
        pos2(centre.x - half, centre.y),
        Align2::RIGHT_CENTER,
        first,
        font.clone(),
        ink,
    );
    label::draw(
        ui.painter(),
        pos2(centre.x + half, centre.y),
        Align2::LEFT_CENTER,
        second,
        font,
        ink,
    );
}

/// A soft dark pool behind the column, so its words and fields read over
/// the wall, fading out round it.
pub(crate) fn dim_behind(painter: &egui::Painter, column: Rect) {
    const SPOKES: u32 = 48;
    let centre = column.center();
    let radii = column.size() * 0.5 + Vec2::splat(tokens::DIM_REACH);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, Color32::BLACK.gamma_multiply(tokens::DIM));
    for spoke in 0..SPOKES {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen spokes")]
        let angle = std::f32::consts::TAU * spoke as f32 / SPOKES as f32;
        let at = centre + Vec2::new(angle.cos() * radii.x, angle.sin() * radii.y);
        mesh.colored_vertex(at, Color32::TRANSPARENT);
    }
    for spoke in 0..SPOKES {
        mesh.add_triangle(0, 1 + spoke, 1 + (spoke + 1) % SPOKES);
    }
    painter.add(mesh);
}
