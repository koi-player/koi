//! The scenario file format — TOML, deserialized straight into these types.
//! The parent module's doc is the reference for writing one; this file is
//! the truth about what parses. Unknown keys are errors everywhere, so a
//! misspelt option fails loudly instead of being ignored.

use std::collections::BTreeMap;

use serde::Deserialize;

/// How long a step that waits for something keeps trying, unless it says.
const DEFAULT_WAIT_S: f32 = 10.0;
/// The same for a click waiting for its widget to appear and hold still.
const DEFAULT_CLICK_S: f32 = 5.0;
/// One full there-and-back of a `resize_sweep`.
const DEFAULT_SWEEP_PERIOD_S: f32 = 2.0;
/// A scenario that has not finished after this long is failed and ended.
const DEFAULT_TIMEOUT_S: f32 = 300.0;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scenario {
    /// Shown in the summary; names the default results folder. Defaults to
    /// the file's name without its extension.
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) data: Data,
    #[serde(default)]
    pub(crate) window: Window,
    /// Show the profiler readout and the glass tuning panel. Off by default
    /// so screenshots show the product.
    #[serde(default)]
    pub(crate) dev_overlays: bool,
    /// The whole run's time limit.
    #[serde(default = "default_timeout_s")]
    pub(crate) timeout_s: f32,
    #[serde(default)]
    pub(crate) expect: Expect,
    pub(crate) steps: Vec<Step>,
}

/// What the app shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Data {
    /// The saved login: restores the session against the real server.
    #[default]
    Session,
    /// Built-in placeholder items; no server, no network.
    Preview,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Window {
    /// Top-left corner in screen coordinates. Unset: wherever the OS puts it.
    #[serde(default)]
    pub(crate) position: Option<[f32; 2]>,
    /// Inner size in points.
    #[serde(default)]
    pub(crate) size: Option<[f32; 2]>,
}

/// What must hold at the end for the run to pass.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expect {
    /// Most times blocking work may have run on the UI thread (ADR-0006).
    #[serde(default)]
    pub(crate) ui_thread_violations: u32,
    /// Most error-level log lines.
    #[serde(default)]
    pub(crate) errors: u32,
    /// An error line containing one of these does not count.
    #[serde(default)]
    pub(crate) allow_errors: Vec<String>,
    /// Most late frames of the app's own doing in any one named segment;
    /// unset means "not checked".
    #[serde(default)]
    pub(crate) late_frames: Option<u32>,
    /// The same, for the named segments only (overrides `late_frames`).
    #[serde(default)]
    pub(crate) late_frames_in: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Step {
    /// Wait until `condition` holds; fail after `timeout_s`.
    WaitFor {
        condition: Condition,
        /// The widget's name, for `condition = "widget"`.
        #[serde(default)]
        label: Option<String>,
        #[serde(default = "default_wait_s")]
        timeout_s: f32,
    },
    /// Let the app run for this long — a measurement window, not a way of
    /// waiting for something (that is `wait_for`).
    Wait { seconds: f32 },
    /// Start a named profiler segment; it runs to the next one.
    Segment { label: String },
    /// Click the widget with this name (see the module doc on names).
    Click {
        label: String,
        #[serde(default = "default_click_s")]
        timeout_s: f32,
    },
    /// Click the card with this title.
    OpenCard {
        title: String,
        #[serde(default = "default_click_s")]
        timeout_s: f32,
    },
    /// Click the open card's Play button.
    PressPlay {
        #[serde(default = "default_click_s")]
        timeout_s: f32,
    },
    /// Click the open card's close button.
    CloseCard {
        #[serde(default = "default_click_s")]
        timeout_s: f32,
    },
    /// Click the fullscreen player's close button.
    ClosePlayer {
        #[serde(default = "default_click_s")]
        timeout_s: f32,
    },
    /// Click the video (play/pause).
    TogglePause {
        #[serde(default = "default_click_s")]
        timeout_s: f32,
    },
    /// Turn the mouse wheel over the middle of the window (or over `at`). A positive `y`
    /// moves the content down (scrolls towards the top).
    Scroll {
        delta: [f32; 2],
        /// Where the pointer is, in points; the middle of the window if left out.
        #[serde(default)]
        at: Option<[f32; 2]>,
    },
    /// Resize the window (inner size, points) and wait for it to happen.
    Resize { size: [f32; 2] },
    /// Resize continuously between two sizes for `seconds`.
    ResizeSweep {
        seconds: f32,
        from: [f32; 2],
        to: [f32; 2],
        #[serde(default = "default_sweep_period_s")]
        period_s: f32,
    },
    /// Save the window's rendered frame as `<name>.png`.
    Screenshot { name: String },
    /// Lift or restore the standing mute (dev builds start muted).
    Mute { mute: bool },
    /// Seek the video playing to `before_end` seconds before its end, as a
    /// drag on the bar does (to keyframes) unless `exact`.
    Seek {
        before_end: f64,
        #[serde(default)]
        exact: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Condition {
    /// The home screen's items have arrived.
    HomeLoaded,
    /// A card's detail view is fully open.
    CardOpen,
    /// No card is open or closing.
    CardClosed,
    /// The fullscreen player is showing.
    PlayerOpen,
    PlayerClosed,
    /// The loaded video has a picture (its first frame has been drawn).
    PictureOnScreen,
    /// No image is still being fetched or decoded.
    ImagesLoaded,
    /// A widget called `label` is on screen.
    Widget,
}

fn default_wait_s() -> f32 {
    DEFAULT_WAIT_S
}
fn default_click_s() -> f32 {
    DEFAULT_CLICK_S
}
fn default_sweep_period_s() -> f32 {
    DEFAULT_SWEEP_PERIOD_S
}
fn default_timeout_s() -> f32 {
    DEFAULT_TIMEOUT_S
}

impl Scenario {
    /// Parses `text`, then checks what the type system cannot: that every
    /// reference resolves and every number makes sense. `file_stem` names a
    /// scenario that does not name itself.
    pub(crate) fn parse(text: &str, file_stem: &str) -> Result<Self, String> {
        let mut scenario: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if scenario.name.is_empty() {
            file_stem.clone_into(&mut scenario.name);
        }
        scenario.validate()?;
        Ok(scenario)
    }

    fn validate(&self) -> Result<(), String> {
        if !is_file_name(&self.name) {
            return Err(format!(
                "name {:?} must be usable as a folder name (letters, digits, '-', '_')",
                self.name
            ));
        }
        if self.steps.is_empty() {
            return Err("a scenario needs at least one step".to_owned());
        }
        let mut segments: Vec<&str> = Vec::new();
        let mut screenshots: Vec<&str> = Vec::new();
        for (index, step) in self.steps.iter().enumerate() {
            let number = index + 1;
            let fail = |problem: String| Err(format!("step {number} ({}): {problem}", step.name()));
            match step {
                Step::WaitFor {
                    condition, label, ..
                } => {
                    if (*condition == Condition::Widget) != label.is_some() {
                        return fail(
                            "`label` goes with `condition = \"widget\"`, and only with it"
                                .to_owned(),
                        );
                    }
                }
                Step::Wait { seconds } | Step::ResizeSweep { seconds, .. }
                    if seconds.is_nan() || *seconds <= 0.0 =>
                {
                    return fail("`seconds` must be more than zero".to_owned());
                }
                Step::Segment { label } => {
                    if segments.contains(&label.as_str()) {
                        return fail(format!("there is already a segment called {label:?}"));
                    }
                    segments.push(label);
                }
                Step::Screenshot { name } => {
                    if !is_file_name(name) || name == "failure" {
                        return fail(format!(
                            "{name:?} must be usable as a file name (letters, digits, '-', '_') \
                             and not \"failure\", which the runner uses itself"
                        ));
                    }
                    if screenshots.contains(&name.as_str()) {
                        return fail(format!("there is already a screenshot called {name:?}"));
                    }
                    screenshots.push(name);
                }
                _ => {}
            }
        }
        for segment in self.expect.late_frames_in.keys() {
            if !segments.contains(&segment.as_str()) {
                return Err(format!(
                    "expect.late_frames_in names {segment:?}, which no `segment` step starts"
                ));
            }
        }
        Ok(())
    }
}

impl Step {
    /// The step as it is written in the file — its `do` value.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::WaitFor { .. } => "wait_for",
            Self::Wait { .. } => "wait",
            Self::Segment { .. } => "segment",
            Self::Click { .. } => "click",
            Self::OpenCard { .. } => "open_card",
            Self::PressPlay { .. } => "press_play",
            Self::CloseCard { .. } => "close_card",
            Self::ClosePlayer { .. } => "close_player",
            Self::TogglePause { .. } => "toggle_pause",
            Self::Scroll { .. } => "scroll",
            Self::Resize { .. } => "resize",
            Self::ResizeSweep { .. } => "resize_sweep",
            Self::Screenshot { .. } => "screenshot",
            Self::Mute { .. } => "mute",
            Self::Seek { .. } => "seek",
        }
    }

    /// The step with its arguments, for the summary: `open_card "Drift"`.
    pub(crate) fn describe(&self) -> String {
        let name = self.name();
        match self {
            Self::WaitFor {
                condition, label, ..
            } => match label {
                Some(label) => format!("{name} widget {label:?}"),
                None => format!("{name} {}", condition.name()),
            },
            Self::Wait { seconds } => format!("{name} {seconds}s"),
            Self::Segment { label } | Self::Click { label, .. } => format!("{name} {label:?}"),
            Self::OpenCard { title, .. } => format!("{name} {title:?}"),
            Self::Scroll { delta, at: None } => format!("{name} {delta:?}"),
            Self::Scroll {
                delta,
                at: Some(at),
            } => format!("{name} {delta:?} at {at:?}"),
            Self::Resize { size } => format!("{name} {}x{}", size[0], size[1]),
            Self::ResizeSweep {
                seconds, from, to, ..
            } => format!(
                "{name} {seconds}s {}x{} <-> {}x{}",
                from[0], from[1], to[0], to[1]
            ),
            Self::Screenshot { name: file } => format!("{name} {file}.png"),
            Self::Mute { mute } => format!("{name} {mute}"),
            Self::Seek { before_end, exact } => {
                format!("{name} {before_end}s before the end, exact {exact}")
            }
            Self::PressPlay { .. }
            | Self::CloseCard { .. }
            | Self::ClosePlayer { .. }
            | Self::TogglePause { .. } => name.to_owned(),
        }
    }
}

impl Condition {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::HomeLoaded => "home_loaded",
            Self::CardOpen => "card_open",
            Self::CardClosed => "card_closed",
            Self::PlayerOpen => "player_open",
            Self::PlayerClosed => "player_closed",
            Self::PictureOnScreen => "picture_on_screen",
            Self::ImagesLoaded => "images_loaded",
            Self::Widget => "widget",
        }
    }
}

fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scenario_reads_as_written() {
        let scenario = Scenario::parse(
            r#"
            description = "open one card"
            data = "preview"
            window.position = [-2400, 100]
            window.size = [1280, 800]
            expect.late_frames = 2
            expect.late_frames_in.opening = 5
            steps = [
              { do = "wait_for", condition = "home_loaded", timeout_s = 30 },
              { do = "segment", label = "opening" },
              { do = "open_card", title = "Drift" },
              { do = "wait_for", condition = "widget", label = "Play" },
              { do = "press_play" },
              { do = "resize_sweep", seconds = 2, from = [900, 600], to = [1900, 1100] },
              { do = "screenshot", name = "after" },
            ]
            "#,
            "my-scenario",
        )
        .unwrap();

        assert_eq!(scenario.name, "my-scenario");
        assert_eq!(scenario.data, Data::Preview);
        assert_eq!(scenario.window.position, Some([-2400.0, 100.0]));
        assert_eq!(scenario.expect.late_frames_in["opening"], 5);
        assert_eq!(
            scenario.steps[2],
            Step::OpenCard {
                title: "Drift".to_owned(),
                timeout_s: DEFAULT_CLICK_S
            }
        );
        assert_eq!(scenario.steps[4].describe(), "press_play");
        assert!(
            !scenario.dev_overlays,
            "dev extras are hidden unless asked for"
        );
    }

    #[test]
    fn mistakes_are_named_instead_of_ignored() {
        let error = |steps: &str, rest: &str| {
            Scenario::parse(&format!("{rest}\nsteps = [{steps}]"), "s").unwrap_err()
        };

        // A misspelt option, an unknown step, and a reference to nothing.
        assert!(error(r#"{ do = "wait", secs = 1 }"#, "").contains("secs"));
        assert!(error(r#"{ do = "open_crad", title = "x" }"#, "").contains("open_crad"));
        assert!(
            error(
                r#"{ do = "segment", label = "a" }"#,
                "expect.late_frames_in.b = 1"
            )
            .contains("\"b\"")
        );
        // Things that parse but cannot be meant.
        assert!(error(r#"{ do = "wait", seconds = 0 }"#, "").contains("step 1 (wait)"));
        assert!(error(r#"{ do = "wait_for", condition = "widget" }"#, "").contains("label"));
        assert!(error(r#"{ do = "screenshot", name = "../x" }"#, "").contains("file name"));
        assert!(error("", "").contains("at least one step"));
    }
}
