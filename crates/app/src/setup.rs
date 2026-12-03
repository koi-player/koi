//! Setup: the first-launch screen — the server's address first, then signing
//! in with a password or with Quick Connect (features/0011).
//!
//! This module is the state machine and nothing else: no drawing, no I/O, no
//! clock. The view ([`view`]) changes it through its methods, and what has
//! to happen off the UI thread comes back as a [`Command`] for the app to
//! run; the answers come back as an [`Event`]. Every request carries an
//! attempt number, and an answer to a request the user has since moved on
//! from is dropped — so pressing Back while a server is being looked up, or
//! leaving Quick Connect, can never land the screen somewhere unexpected.

pub(crate) mod view;

/// Which step the setup is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Entering the server's address.
    Server,
    /// The server only answered over plain HTTP: go on anyway?
    Insecure,
    /// Username and password (or a way to Quick Connect).
    SignIn,
    /// Showing a Quick Connect code and waiting for it to be approved.
    QuickConnect,
}

/// What is being waited for, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Busy {
    FindingServer,
    SigningIn,
}

/// Where a Quick Connect request is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Quick {
    /// Asking the server for a code.
    Starting,
    /// Showing this code, waiting for a signed-in device to approve it.
    Code(String),
    /// The code was not approved in time (the server forgets it after ten
    /// minutes).
    Expired,
    /// It went wrong, for this reason.
    Failed(String),
}

/// The server the address led to.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    /// A client bound to it, not signed in yet.
    pub(crate) client: api::Client,
    /// Its name, as its owner set it.
    pub(crate) name: String,
    /// Its Jellyfin version, if it said.
    pub(crate) version: Option<String>,
    /// Whether it allows Quick Connect.
    pub(crate) quick_connect: bool,
}

/// Work the app has to start for the setup.
#[derive(Debug)]
pub(crate) enum Command {
    /// Look the server at this address up.
    FindServer { attempt: u32, address: String },
    /// Sign in with a password.
    SignIn {
        attempt: u32,
        found: Box<Found>,
        username: String,
        password: Password,
    },
    /// Start a Quick Connect request and wait for its approval.
    QuickConnect { attempt: u32, found: Box<Found> },
    /// Stop waiting for a Quick Connect approval.
    StopQuickConnect,
    /// Leave the setup for the account the user came from (adding an
    /// account, features/0021).
    Cancel,
}

/// A password on its way to a task. Its `Debug` hides it.
pub(crate) struct Password(pub(crate) String);

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<password>")
    }
}

/// An answer from a task started by a [`Command`].
#[derive(Debug)]
pub(crate) enum Event {
    ServerFound { attempt: u32, found: Box<Found> },
    ServerFailed { attempt: u32, message: String },
    SignInFailed { attempt: u32, message: String },
    QuickCode { attempt: u32, code: String },
    QuickExpired { attempt: u32 },
    QuickFailed { attempt: u32, message: String },
}

impl Event {
    fn attempt(&self) -> u32 {
        match self {
            Self::ServerFound { attempt, .. }
            | Self::ServerFailed { attempt, .. }
            | Self::SignInFailed { attempt, .. }
            | Self::QuickCode { attempt, .. }
            | Self::QuickExpired { attempt }
            | Self::QuickFailed { attempt, .. } => *attempt,
        }
    }
}

/// The setup screen's state. Deliberately not `Debug`: it holds the
/// password as it is typed.
pub(crate) struct Setup {
    step: Step,
    pub(crate) address: String,
    pub(crate) username: String,
    pub(crate) password: String,
    error: Option<String>,
    found: Option<Box<Found>>,
    busy: Option<Busy>,
    quick: Quick,
    /// Numbers each request; only an answer to the latest is acted on.
    attempt: u32,
    /// Counts the times a step was entered — what the view keys its
    /// entrance animation and first focus on.
    entered: u32,
    /// Whether this is the very first setup (no account has been signed in
    /// before), which only changes the words on the first step.
    first_launch: bool,
    /// Whether the first step has a way back: adding an account, while
    /// signed in to another (features/0021).
    cancellable: bool,
    /// The setup began by looking up an address it was given (adding an
    /// account on a known server, a session to restore): its first step is
    /// not shown while that runs, as it would flash past on the way to
    /// signing in.
    given: bool,
}

impl Setup {
    /// A fresh setup, on its first step.
    pub(crate) fn new() -> Self {
        Self {
            step: Step::Server,
            address: String::new(),
            username: String::new(),
            password: String::new(),
            error: None,
            found: None,
            busy: None,
            quick: Quick::Starting,
            attempt: 0,
            entered: 0,
            first_launch: true,
            cancellable: false,
            given: false,
        }
    }

    /// Adding another account: the first step has a way back to the
    /// account the user is on (features/0021).
    pub(crate) fn adding() -> Self {
        Self {
            first_launch: false,
            cancellable: true,
            ..Self::new()
        }
    }

    /// Adding another account on the server at `address` (from its page in
    /// Settings → Servers): the address is filled in and looked up at once,
    /// so the setup lands on signing in. The command starts that lookup.
    pub(crate) fn adding_to(address: String) -> (Self, Option<Command>) {
        let mut setup = Self {
            address,
            given: true,
            ..Self::adding()
        };
        let command = setup.submit_server();
        (setup, command)
    }

    /// Whether the first step can go back to a signed-in account.
    pub(crate) fn cancellable(&self) -> bool {
        self.cancellable
    }

    /// The setup after signing out: empty, server field included, but not
    /// a first launch — so it doesn't say "Welcome" again.
    pub(crate) fn signed_out() -> Self {
        Self {
            first_launch: false,
            ..Self::new()
        }
    }

    /// The setup after a session that could not be restored: the saved
    /// server is looked up again straight away, and the setup lands on
    /// signing in. The command starts that lookup.
    pub(crate) fn again(address: String, username: String) -> (Self, Option<Command>) {
        let mut setup = Self {
            address,
            username,
            first_launch: false,
            given: true,
            ..Self::new()
        };
        let command = setup.submit_server();
        (setup, command)
    }

    pub(crate) fn step(&self) -> Step {
        self.step
    }

    /// Whether the address it was given is still being looked up: the
    /// view then shows only that it is waiting.
    pub(crate) fn looking_up_given(&self) -> bool {
        self.given && self.busy == Some(Busy::FindingServer)
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) fn busy(&self) -> Option<Busy> {
        self.busy
    }

    pub(crate) fn found(&self) -> Option<&Found> {
        self.found.as_deref()
    }

    pub(crate) fn quick(&self) -> &Quick {
        &self.quick
    }

    pub(crate) fn entered(&self) -> u32 {
        self.entered
    }

    pub(crate) fn attempt(&self) -> u32 {
        self.attempt
    }

    pub(crate) fn first_launch(&self) -> bool {
        self.first_launch
    }

    fn go(&mut self, step: Step) {
        if self.step != step {
            self.step = step;
            self.entered = self.entered.wrapping_add(1);
        }
    }

    fn next_attempt(&mut self) -> u32 {
        self.attempt = self.attempt.wrapping_add(1);
        self.attempt
    }

    /// Whether the user typed `http://` themselves — then plain HTTP is
    /// what they asked for, and not worth a warning.
    fn asked_for_http(&self) -> bool {
        self.address
            .trim()
            .get(..7)
            .is_some_and(|start| start.eq_ignore_ascii_case("http://"))
    }

    /// Continue from the address step.
    pub(crate) fn submit_server(&mut self) -> Option<Command> {
        if self.busy.is_some() {
            return None;
        }
        let address = self.address.trim().to_owned();
        if address.is_empty() {
            self.error = Some("Enter your server's address.".to_owned());
            return None;
        }
        self.error = None;
        self.busy = Some(Busy::FindingServer);
        Some(Command::FindServer {
            attempt: self.next_attempt(),
            address,
        })
    }

    /// Go on to sign in over an unencrypted connection, having been warned.
    pub(crate) fn accept_insecure(&mut self) {
        if self.step == Step::Insecure {
            self.go(Step::SignIn);
        }
    }

    /// Back one step. Leaving Quick Connect stops its request.
    pub(crate) fn back(&mut self) -> Option<Command> {
        // Whatever was in flight is no longer wanted.
        self.next_attempt();
        self.busy = None;
        self.error = None;
        match self.step {
            Step::Server => None,
            Step::Insecure | Step::SignIn => {
                self.found = None;
                self.password.clear();
                self.go(Step::Server);
                None
            }
            Step::QuickConnect => {
                self.go(Step::SignIn);
                Some(Command::StopQuickConnect)
            }
        }
    }

    /// Sign in with the username and password.
    pub(crate) fn submit_sign_in(&mut self) -> Option<Command> {
        if self.busy.is_some() || self.step != Step::SignIn {
            return None;
        }
        let found = self.found.clone()?;
        let username = self.username.trim().to_owned();
        if username.is_empty() {
            self.error = Some("Enter your username.".to_owned());
            return None;
        }
        self.error = None;
        self.busy = Some(Busy::SigningIn);
        Some(Command::SignIn {
            attempt: self.next_attempt(),
            found,
            username,
            password: Password(self.password.clone()),
        })
    }

    /// Show a Quick Connect code (a new one, if there was one before).
    pub(crate) fn start_quick_connect(&mut self) -> Option<Command> {
        let found = self.found.clone().filter(|found| found.quick_connect)?;
        if !matches!(self.step, Step::SignIn | Step::QuickConnect) {
            return None;
        }
        self.busy = None;
        self.error = None;
        self.quick = Quick::Starting;
        self.go(Step::QuickConnect);
        Some(Command::QuickConnect {
            attempt: self.next_attempt(),
            found,
        })
    }

    /// Take in an answer. Answers to anything but the latest request are
    /// dropped.
    pub(crate) fn on_event(&mut self, event: Event) {
        if event.attempt() != self.attempt {
            tracing::debug!(?event, "dropped an answer to an abandoned setup request");
            return;
        }
        // Answered: from here on it is an ordinary setup.
        if matches!(
            event,
            Event::ServerFound { .. } | Event::ServerFailed { .. }
        ) {
            self.given = false;
        }
        match event {
            Event::ServerFound { found, .. } => {
                self.busy = None;
                let warn = !found.client.is_secure() && !self.asked_for_http();
                self.found = Some(found);
                self.go(if warn { Step::Insecure } else { Step::SignIn });
            }
            Event::ServerFailed { message, .. } => {
                self.busy = None;
                self.error = Some(message);
                self.go(Step::Server);
            }
            Event::SignInFailed { message, .. } => {
                self.busy = None;
                self.error = Some(message);
                self.password.clear();
            }
            Event::QuickCode { code, .. } => self.quick = Quick::Code(code),
            Event::QuickExpired { .. } => self.quick = Quick::Expired,
            Event::QuickFailed { message, .. } => self.quick = Quick::Failed(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(address: &str, quick_connect: bool) -> Box<Found> {
        let auth = api::AuthContext::new("Koi", "test", "device".to_owned(), "0");
        Box::new(Found {
            client: api::Client::new(address, auth).unwrap(),
            name: "Home".to_owned(),
            version: Some("12.4".to_owned()),
            quick_connect,
        })
    }

    fn lookup(setup: &mut Setup, address: &str) -> u32 {
        setup.address = address.to_owned();
        match setup.submit_server() {
            Some(Command::FindServer { attempt, .. }) => attempt,
            other => panic!("expected a lookup, got {other:?}"),
        }
    }

    /// Adding an account on a known server showed the address step for a
    /// moment before signing in: while the given address is looked up,
    /// there is no step to show.
    #[test]
    fn a_given_address_shows_no_first_step_while_it_is_looked_up() {
        let (mut setup, command) = Setup::adding_to("https://media.example.org".to_owned());
        let Some(Command::FindServer { attempt, .. }) = command else {
            panic!("expected a lookup, got {command:?}");
        };
        assert!(setup.looking_up_given());
        setup.on_event(Event::ServerFound {
            attempt,
            found: found("https://media.example.org", false),
        });
        assert!(!setup.looking_up_given());
        assert_eq!(setup.step(), Step::SignIn);
        // Typed by hand, the address step stays while it is looked up.
        let mut setup = Setup::adding();
        let _ = lookup(&mut setup, "https://media.example.org");
        assert!(!setup.looking_up_given());
    }

    #[test]
    fn plain_http_is_never_silent_unless_asked_for() {
        // Typed without a scheme, answered only over HTTP: warn first.
        let mut setup = Setup::new();
        let attempt = lookup(&mut setup, "192.168.1.20:8096");
        setup.on_event(Event::ServerFound {
            attempt,
            found: found("http://192.168.1.20:8096", false),
        });
        assert_eq!(setup.step(), Step::Insecure);
        assert!(
            setup.submit_sign_in().is_none(),
            "no signing in past the warning"
        );
        setup.accept_insecure();
        assert_eq!(setup.step(), Step::SignIn);

        // Typed `http://` on purpose: no warning.
        let mut setup = Setup::new();
        let attempt = lookup(&mut setup, "HTTP://192.168.1.20:8096");
        setup.on_event(Event::ServerFound {
            attempt,
            found: found("http://192.168.1.20:8096", false),
        });
        assert_eq!(setup.step(), Step::SignIn);
    }

    #[test]
    fn an_answer_to_an_abandoned_request_is_dropped() {
        let mut setup = Setup::new();
        let stale = lookup(&mut setup, "old.example.com");
        setup.back();
        let fresh = lookup(&mut setup, "new.example.com");
        setup.on_event(Event::ServerFailed {
            attempt: stale,
            message: "old".to_owned(),
        });
        assert_eq!(setup.error(), None, "the old lookup's failure is ignored");
        assert_eq!(setup.busy(), Some(Busy::FindingServer));
        setup.on_event(Event::ServerFound {
            attempt: fresh,
            found: found("https://new.example.com", false),
        });
        assert_eq!(setup.step(), Step::SignIn);
    }

    #[test]
    fn a_failed_sign_in_keeps_the_user_and_clears_the_password() {
        let mut setup = Setup::new();
        let attempt = lookup(&mut setup, "jellyfin.example.com");
        setup.on_event(Event::ServerFound {
            attempt,
            found: found("https://jellyfin.example.com", false),
        });
        setup.username = "alice".to_owned();
        setup.password = "wrong".to_owned();
        let Some(Command::SignIn {
            attempt, username, ..
        }) = setup.submit_sign_in()
        else {
            panic!("expected a sign-in");
        };
        assert_eq!(username, "alice");
        assert!(setup.submit_sign_in().is_none(), "one at a time");
        setup.on_event(Event::SignInFailed {
            attempt,
            message: "Incorrect username or password.".to_owned(),
        });
        assert_eq!(setup.username, "alice");
        assert_eq!(setup.password, "");
        assert!(setup.error().is_some());
        assert_eq!(setup.busy(), None);
    }

    #[test]
    fn quick_connect_only_when_the_server_allows_it_and_leaving_stops_it() {
        let mut setup = Setup::new();
        let attempt = lookup(&mut setup, "a.example.com");
        setup.on_event(Event::ServerFound {
            attempt,
            found: found("https://a.example.com", false),
        });
        assert!(setup.start_quick_connect().is_none());

        let mut setup = Setup::new();
        let attempt = lookup(&mut setup, "b.example.com");
        setup.on_event(Event::ServerFound {
            attempt,
            found: found("https://b.example.com", true),
        });
        let Some(Command::QuickConnect { attempt, .. }) = setup.start_quick_connect() else {
            panic!("expected Quick Connect to start");
        };
        assert_eq!(setup.step(), Step::QuickConnect);
        setup.on_event(Event::QuickCode {
            attempt,
            code: "123456".to_owned(),
        });
        assert_eq!(setup.quick(), &Quick::Code("123456".to_owned()));
        setup.on_event(Event::QuickExpired { attempt });
        assert_eq!(setup.quick(), &Quick::Expired);
        assert!(matches!(setup.back(), Some(Command::StopQuickConnect)));
        assert_eq!(setup.step(), Step::SignIn);
        // A late code from the stopped request changes nothing.
        setup.on_event(Event::QuickCode {
            attempt,
            code: "999999".to_owned(),
        });
        assert_eq!(setup.quick(), &Quick::Expired);
    }
}
