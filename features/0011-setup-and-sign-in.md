# Feature 0011 — Setup and sign-in (server first, then sign in or Quick Connect)

- **Status:** In progress — built and merged into `main`; password sign-in used live on the owner's v12 server since 2026-11-25. Quick Connect (approve, expiry) and an HTTP-only address not yet tried live. Since then: Add account and Back to the previous account ([features/0021](0021-accounts-and-windows.md)), and the coin-flip splash on switching accounts.
- **Milestone:** M0 (replaces the plain login form) — built on features/0008's components
- **Owner / last worked by:** Claude, 2026-11-25; status brought up to date 2026-11-29
- **Related docs:** [docs/04 §4.1–4.2](../docs/04-JELLYFIN-API.md) (auth, discovery), [docs/16 §16.3](../docs/16-REVIEW-2026-11-25.md) (the silent HTTP fallback), [features/0008](0008-ui-foundation-and-motion.md)

## Goal

A proper first-launch setup instead of the plain three-field form: first the server's address, then signing in — with a password, or with Jellyfin's **Quick Connect** (approve a six-digit code from a device that's already signed in). Every wait says what's happening.

## Scope

**In scope:**
- Step 1 — server address. Looks the server up, shows its name, and learns whether Quick Connect is enabled.
- **No silent downgrade to HTTP.** If the server only answers over plain HTTP and the user didn't type `http://`, a warning step asks before going on (docs/16 §16.3, the password-over-HTTP finding).
- Step 2 — username and password, with "Use Quick Connect" when the server allows it, and a way back to change server.
- Step 3 — Quick Connect: shows the code, polls until it's approved, handles expiry ("Get a new code").
- The same flow after signing out or when a saved session can't be restored, starting from the saved server.
- Built from `ui::components` over the splash's grey poster wall; steps fade and slide in; status text only after a short delay (the owner's loading-states rule).

**Out of scope:**
- Picking a user from the server's public user list (avatars) — a nice follow-up.
- Server discovery on the local network.
- Several accounts at once (built later, features/0021).

## Design / approach

- `api`: `Client::is_secure`; Quick Connect calls — `GET /QuickConnect/Enabled`, `POST /QuickConnect/Initiate`, `GET /QuickConnect/Connect?secret=`, `POST /Users/AuthenticateWithQuickConnect {Secret}`. Checked against the v12 server source (`QuickConnectController.cs`, `QuickConnectManager.cs`, `UserController.cs` at `6b786b36`): codes are six digits, a request lives 10 minutes, an unknown or expired secret is a 404, a disabled server answers 401.
- `app/setup.rs`: the setup state machine (pure, unit-tested) — steps, fields, the request in flight, and an attempt number so a late answer from an abandoned request is ignored.
- `app/setup/view.rs`: drawing.
- `app/tasks.rs`: `find_server`, `sign_in`, `quick_connect` (one task that gets a code, polls every 3 s, and finishes the sign-in; aborted when the user leaves the step).
- New dependencies: none.

### One loading page: the splash, at start and after signing in (2026-11-25)

The owner's direction, in two rounds the same day: one "loading" page, matching everywhere; then **small and subtle**, laid out like the first welcome screen, with a small reusable liquid-glass loader instead of a large drop — and the full-screen zoom kept.

- **Layout:** the poster wall, and in the middle a fixed-height column — a round glass badge (a film icon, then the user's avatar popping in), the title (the app's name, crossfading to "Welcome, {name}" / "Welcome back, {name}"), the step under way ("Loading your library…"), and under it the glass loader. The old screen's type: `text::title()` and `text::body()`.
- **The loader** is a component, `ui::components::GlassLoader` (in the dev gallery): the splash's morphing drop with droplets budding off and merging back, at any radius. It has a soft light behind it for its glass to bend (`glass_loader::backlight`) — clear glass over a dark page read as a dark blob.
- **Posters** go onto the wall one at a time (`splash::POP_EVERY`, 0.07 s) and pop in. The splash ends only once every step is done **and** the wall is full (or after `splash::FILL_MAX`).
- **The ending:** the loader's droplets go into its drop (`splash::GATHER`), the column fades, and the drop grows from where it is until it covers the window, showing the app through it; then the glass thins away.
- **At start** the wall comes from the poster cache (or the server, if the cache is empty) and the greeting arrives once the saved session is restored. **After signing in** the splash comes back over the setup's wall, drifted as far, so nothing jumps. **F4** (dev) brings it back as the signed-in user sees it.
- The splash draws on its own foreground layer, not an `egui::Area` (an Area is invisible on its first frame, which made the library flash under it).
- Removed with the large drop: the pointer droplet, the poke, and the two pace sliders on a held splash.

### Later the same day

- **Slower ending, in two steps:** the drop grows over the window on the clock over `splash::OPEN` (0.75 s, was a 0.5 s spring), showing the wall in colour spreading; only then does the app come through as the glass thins away, over `splash::FADE` (0.6 s). The two used to overlap; `the_drop_grows_first_and_fades_after` guards it (owner's ask).
- **Neutral glass until posters arrive:** the wall's empty cards are grey in the glass too (the old tint palette made the loader look purple at the start).
- **Signing out** starts an empty setup — server field included (`Setup::signed_out`). A session that can't be restored still goes back to signing in on the saved server.
- **Step dots** (`ui::components::StepDots`, in the gallery): a minimal stepper — the current step a short bright capsule, done steps bright, steps to come dim. On the setup screen only (the owner's call): two dots, the server and signing in, just above the form's badge (at the window's bottom they got lost). Every step's column is the same height (`setup::COLUMN_HEIGHT`), its content from the top, so the dots, badge and title stay in the same place and moving on only slides the capsule; the dots keep one id across steps (they used to be rebuilt and animate in again). Guarded by `the_step_dots_stay_put_from_step_to_step`.

- **The avatar is cached** (`splash/avatar.rs`: one picture in the cache folder, named by user and avatar tag; cleared on signing out, like the posters). At a start with a saved session the splash greets the user straight away — "Welcome back, {name}" with the cached avatar — before the session is even restored. The splash also waits for an avatar on its way and shows it at least `AVATAR_HOLD` before it ends (it used to pop in and straight out), and a failed fetch holds nothing up. F4 no longer restarts the avatar when it sends the splash away (that flashed for a frame).
- Posters were already cached for the next start (`splash/posters.rs`); they are only fetched from the server when the cache is empty — the first start, or after signing out.

### No layout shift (owner's rule, 2026-11-25)

Nothing on the setup screen moves when an error or a wait appears, changes or goes. The status slot is always two lines tall (a longer error ends in "…"), and Quick Connect keeps one layout — the code (dimmed when there's no live one), the status slot, and a button row that is there whether or not the button is. Guarded by `errors_and_waits_move_nothing` and `an_expired_code_moves_nothing`.

## Task checklist

- [x] Quick Connect API checked against the v12 server source.
- [x] `api`: Quick Connect calls + `is_secure`, with wiremock tests (`crates/api/tests/quick_connect.rs`).
- [x] Setup state machine + unit tests (`crates/app/src/setup.rs`).
- [x] Setup view from components (`setup/view.rs`); the old `connect_view`, `ConnectForm` and `tasks::login` are gone.
- [x] Tasks: find server, sign in, Quick Connect polling (`tasks.rs`), Quick Connect aborted on leaving the step.
- [x] Headless UI test walking every step, with screenshots: `crates/app/tests/snapshots/setup_*.png`.
- [x] One loading page, small: badge/avatar, title, step, `GlassLoader`; posters pop in; grows over the window once the wall is full; F4 shows it as the user sees it; tests + `splash_after_sign_in.png`.
- [x] No layout shift for errors and waits; tests guard it.
- [x] Sign-in tried against the owner's real server (the log shows two sign-ins loading the library, 2026-11-25). Which method, and Quick Connect expiry, not confirmed.
- [ ] The merged splash seen live on the real server (sign-in and start-up).
- [ ] A scenario step that types (the scenario runner can click but not type yet), and a `data = "setup"` mode, to drive it live.

## Decision log

- 2026-11-25 — After signing out or a failed restore, the setup starts by looking the saved server up again and lands on the sign-in step, rather than showing the address step.
- 2026-11-25 — HTTP is still tried when HTTPS fails for an address typed without a scheme (home servers on `:8096` are usually plain HTTP), but never silently: the user has to accept a warning first.

## Verification

- `cargo test --workspace` green (163 app tests, incl. 7 setup state tests and the headless walk-through; 3 new API tests). `fmt` clean. Clippy `-D warnings` is clean for this code; the only errors are the two `missing_const_for_thread_local` ones that predate it (docs/16 §16.3).
- Each step seen rendered by the real GL renderer (headless): server, looking up, not-secure warning, sign-in, Quick Connect code.
- The `smoke` scenario still passes on the real app.
- **Not tried against a real server yet.** Sign out in the app to reach the setup: it looks the saved server up again and lands on sign-in.

## Resume here 👈

Built, merged, password sign-in used live. Left:
- Try live: Quick Connect approve, Quick Connect expiry ("Get a new code"), an HTTP-only address typed without `http://` (the warning step).
- A `type`/`key` scenario step and a `data = "setup"` mode, to drive it in the real app (the scenario runner can click but not type).
- Known gaps: no public-user picker; a server reached over HTTP when the user typed `http://` gets no warning (on purpose); the wall's drift doesn't continue exactly from the splash's.
