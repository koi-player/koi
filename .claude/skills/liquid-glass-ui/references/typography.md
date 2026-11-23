# Typography — matching Apple's type system without SF Pro

**Hard constraint, restated:** SF Pro (and SF Compact / SF Mono / New York) are licensed
by Apple for use *on Apple platforms only*. JellyRS is a Windows-native Rust/egui app
and **must not bundle SF Pro**, even though it's freely downloadable from Apple's Fonts
page. Everything below is about reproducing the *system* — scale, weight hierarchy,
tracking behavior — with a font we are legally allowed to ship in our binary/assets.

Source-quality note up front: Apple's HIG typography page
(`https://developer.apple.com/design/human-interface-guidelines/typography`) is a
JS-rendered single-page app. Automated fetches in this research session only got the
page shell back, not the literal table markup — so the numeric tables below are
reconstructed from (a) a static mirror of the HIG content (`apple-hig-mcp` package,
itself scraped from Apple's docs) and (b) cross-checked general knowledge, not a raw
scrape of apple.com. Treat the exact point values as **"very likely correct, verify
before treating as pixel-perfect"** rather than a primary-source quote. If precision
ever matters (e.g. a pixel-matching exercise), re-check against Apple's live page or
the Apple Design Resources Sketch/Figma kit.

---

## 1. Apple's type scale (named text styles)

Apple's HIG defines a fixed set of **text styles** — not raw point sizes — that each
bundle a weight + point size + leading (line height). The system computes everything
automatically from this table instead of apps hardcoding font sizes; that's the key
behavior to copy, not just the numbers.

### macOS values (what matters most for JellyRS — it's a desktop app)

| Style | Default weight | Size (pt) | Line height (pt) | "Emphasized" weight variant |
|---|---|---|---|---|
| Large Title | Regular | 26 | 32 | Bold |
| Title 1 | Regular | 22 | 26 | Bold |
| Title 2 | Regular | 17 | 22 | Bold |
| Title 3 | Regular | 15 | 20 | Semibold |
| Headline | **Bold/Semibold** | 13 | 16 | Heavy |
| Body | Regular | 13 | 16 | Semibold |
| Callout | Regular | 12 | 15 | Semibold |
| Subheadline | Regular | 11 | 14 | Semibold |
| Footnote | Regular | 10 | 13 | Semibold |
| Caption 1 | Regular | 10 | 13 | Medium |
| Caption 2 | Medium | 10 | 13 | Semibold |

### iOS/iPadOS values (for reference — useful if JellyRS ever gets a tablet-ish layout,
and because a lot of design inspiration/screenshots you'll be copying are iOS, not Mac)

At the default ("Large"/100%) Dynamic Type size:

| Style | Default weight | Size (pt) | Line height (pt) |
|---|---|---|---|
| Large Title | Regular | 34 | 41 |
| Title 1 | Regular | 28 | 34 |
| Title 2 | Regular | 22 | 28 |
| Title 3 | Regular | 20 | 25 |
| Headline | Semibold | 17 | 22 |
| Body | Regular | 17 | 22 |
| Callout | Regular | 16 | 21 |
| Subheadline | Regular | 15 | 20 |
| Footnote | Regular | 13 | 18 |
| Caption 1 | Regular | 12 | 16 |
| Caption 2 | Regular | 11 | 13 |

Note the two platforms are **not the same numbers** — macOS sizes are noticeably
smaller/denser than iOS at every step (e.g. Body is 13pt on Mac vs 17pt on iOS). Because
JellyRS is a Mac-idiom-adjacent desktop app, **use the macOS column as the base scale**,
not the iOS one, even though most "Apple design" blog posts/screenshots you'll find
online are iOS-flavored.

Also note: **macOS does not support Dynamic Type** (system-wide user text-size scaling)
the way iOS does — text renders at 100% of its configured size on the Mac. That's
actually convenient for us: we don't need to build a live rescaling system to match
Apple's Mac behavior, just a fixed scale.

### When each style is used (HIG guidance)

- **Large Title** — a screen/page's single main heading (e.g. a library's name at the
  top of its content view). Used sparingly — one per screen.
- **Title 1 / 2 / 3** — section headings, in descending emphasis. Title 1 for a primary
  section, Title 3 for a minor one (e.g. a collapsible group header).
- **Headline** — emphasized body-adjacent text: list-row primary text, dialog titles,
  button labels where Body would under-emphasize. Often **Body's point size but a
  heavier weight** — see §2.
  (In the Mac table above, Headline and Body are both 13pt/16pt leading — same size,
  different weight. Mac diverges slightly from iOS here, where Headline is 17pt
  semibold vs Body's 17pt regular — same relationship, same size, different weight.)
- **Body** — the default/workhorse style for primary readable content: paragraphs,
  list-row body text, form field text.
- **Callout** — slightly de-emphasized body text, used for secondary-but-still-prose
  content (alert messages, longer secondary descriptions).
- **Subheadline** — secondary/supporting line under a Headline or Body row (e.g. a
  list row's subtitle — in JellyRS terms, a season/episode's secondary line under its
  title).
- **Footnote** — metadata, captions-under-content, fine print, legal text.
- **Caption 1 / 2** — smallest text: timestamps, badge labels, tertiary metadata,
  overlay text on artwork/thumbnails. Caption 2 is one notch below Caption 1 in
  practice (same size on Mac, but the "emphasized" variant climbs to Semibold vs
  Medium, so it reads as a step up in weight).

Practical mapping for JellyRS: Large Title → page/library title; Title 2/3 → row/section
group headers ("Continue Watching", "Recently Added"); Headline → item titles inside a
card or list row; Subheadline → metadata line under an item title (year, runtime);
Footnote/Caption → overlays on poster art, progress/time remaining, sidebar secondary
labels.

**Source:** Apple HIG Typography page (content reconstructed via a static mirror,
see note at top — not a verified live scrape). Cross-reference before shipping exact
pixel values: `https://developer.apple.com/design/human-interface-guidelines/typography`.

---

## 2. Weight as a hierarchy tool, not just size

This is one of the most important, most-copyable things about Apple's system and is
documented, not just inferred:

- SF Pro ships a **9-step weight axis**: Ultralight, Thin, Light, Regular, Medium,
  Semibold, Bold, Heavy, Black.
- HIG explicitly advises: **avoid Ultralight, Thin, and Light for small text** — they
  lose legibility at UI sizes. **Prefer Regular, Medium, Semibold, or Bold** for actual
  interface text; the extreme weights are mostly for large display type or branding.
- **Build hierarchy by combining weight, size, *and* color** — not size alone. This is
  why Headline and Body can share a point size on macOS (13pt/13pt) and still read as
  different hierarchy levels: the weight step (Bold vs Regular) does the work that size
  would otherwise have to.
- Each text style also has a documented **"emphasized" weight variant** (see the table
  in §1) — i.e. Apple pre-defines what "this text style, but bolder" should map to,
  rather than leaving it to ad hoc bolding. E.g. Body's emphasized form is Semibold, not
  Bold — a one-step bump, not maxed out.
- Guidance also says to **minimize the number of distinct typefaces** in an interface —
  mixing many faces obscures the weight/size hierarchy rather than reinforcing it. For
  JellyRS this argues for **one family across the whole UI** (base font + its weights),
  not a second "display" face for headings.

**Implication for the egui scale:** when you define `TextStyle`-equivalents in Rust,
give each a `(size, weight)` pair, and prefer varying weight between adjacent hierarchy
steps that are visually close in size (e.g. an item title vs its metadata line) rather
than only varying size.

**Source:** Apple HIG Typography page, "weight" and hierarchy guidance (same
reconstructed-mirror caveat as §1).

---

## 3. Tracking (letter-spacing)

Documented, and genuinely specific — Apple publishes a **tracking curve keyed to point
size** for SF Pro, applied automatically by the system font renderer:

- At **very small sizes** (~6pt) tracking is **loosened**, roughly **+41/1000 em**
  (~+0.24pt) — small text needs *more* space between letters to stay legible, not less.
- Tracking **tightens as size increases** through the UI-text range, reaching its
  **tightest point around 17–20pt** (roughly **−26/1000 em at 17pt**, **−23/1000 em at
  20pt**) — this is the "tightened tracking at large sizes" behavior referenced in the
  task brief, though note it's really a *mid-size* minimum, not monotonic with size.
- Tracking **loosens again** past that point as size keeps growing, and **returns to
  0 (no adjustment)** around **80pt and above** — i.e. big display/marketing type gets
  neutral, unadjusted tracking.
- HIG's practical advice: **don't hand-tune tracking** for UI text — the system font
  does it per-size automatically. Manual tracking adjustment is only relevant when
  you're building static mockups/images that won't pass through the live text engine.

**Implication for JellyRS:** since we are *not* using SF Pro, we don't get this curve
for free from the OS. If we want the "Apple feel" at small sizes, our chosen font
should either (a) already apply sensible tracking via its own OpenType metrics/features,
or (b) we apply a small manual negative tracking (roughly −1% to −2%) in the 15–22pt
heading range and leave body/caption sizes at native tracking — egui's `RichText`
supports a `letter_spacing`-like extra-spacing knob we can drive from the same
size→tracking table rather than hardcoding Apple's exact per-point numbers (which are
tuned to SF Pro's specific glyph shapes and won't transfer 1:1 to a different typeface
anyway).

**Source:** reconstructed from the same mirrored HIG content; this is the one section
where I'd flag the **numbers specifically as lower-confidence** (the general shape of
the curve — loose at tiny sizes, tightest in the high-teens, neutral at 80pt+ — is
consistent with Apple's publicly documented SF tracking tables, but verify exact
per-point values against Apple's downloadable SF Pro tracking spec if this is ever
pixel-audited).

---

## 4. Font choice: openly-licensed SF Pro substitutes

None of these are byte-for-byte metric-compatible with SF Pro (no open font publicly
claims to be — SF Pro's exact glyph metrics are proprietary and Apple has not released
a metrics-compatible open clone). What follows is the best available openly-licensed
*system-UI-grotesque* family that reads the same way SF Pro does — rounded-ish
neutral grotesque, apple-like letterforms, tabular figures, wide weight range, built
specifically for interface use — plus how they're licensed for bundling.

### Recommended: **Inter**

- The font most commonly cited (including by Apple-watching design communities) as
  the practical substitute for SF Pro Display/Text in cross-platform UI work.
- Designed explicitly for computer screens and UI text (tall x-height, tabular/
  lining figures, wide weight range from Thin to Black, true italics).
- **License: SIL Open Font License 1.1 (OFL)** — confirmed via the project's own
  repository/license file and Font Squirrel's license page. OFL permits embedding and
  redistributing the font **inside an application** (including bundling the binary
  font file in a shipped app) royalty-free, for commercial use, with no per-seat or
  per-app fee.
  - OFL conditions that matter for us: you must keep the license/copyright notice
    bundled alongside the font file(s); you **cannot sell the font file on its own**
    (bundling it with the app itself is explicitly fine); and if you modify the font
    and redistribute that modification, the modified version must carry a different
    name and stay under the OFL.
  - "Inter" itself is a trademark of its author (Rasmus Andersson) — fine to use
    unmodified and name as "Inter" in credits; relevant mainly if we ever forked/
    renamed a modified build.
- Practical note: aggregator sites (not authoritative, but directionally useful) rate
  Inter's visual similarity to SF Pro Display in the high-80s/low-90s percent range —
  i.e. "close family resemblance," not an exact match. Expect to re-tune our own
  size/weight scale (§1/§2) against Inter's actual metrics rather than assuming Apple's
  point sizes transfer unchanged — font x-heights and cap-heights differ, so a straight
  `size` copy can look subtly off (too big/small relative to surrounding elements) even
  at Apple's exact point values.
- **This is the pick to implement first.** It's free, OFL, actively maintained, ships
  variable-font builds (useful for exposing exactly Apple's weight steps — Regular/
  Medium/Semibold/Bold — from one file), and is already a de facto "Apple substitute"
  in the broader UI design community, so any screenshots/comparisons we do against real
  macOS apps will read as intentional, not accidental.

### Alternative: **IBM Plex Sans**

- IBM's open type family, also **OFL 1.1 licensed** (confirmed via Font Squirrel,
  Debian's packaging copyright file, and IBM's own design-language page).
  - Same bundling-friendly terms as Inter: free commercial use and redistribution,
    cannot be sold standalone, must ship with the license text, "Plex" name is
    reserved for IBM's own releases (a modified fork must rename).
  - IBM explicitly says: contact them only if you need licensing terms *other than*
    OFL for an unusual embedding case — for a normal "ship the font file in our app's
    assets" use case, plain OFL already covers it.
- Visually it's more humanist/neutral-grotesque with slightly more character (ink
  traps, more distinctive numerals) than Inter — reads less "neutral-system," more
  "designed." Good fallback if Inter ever feels too close to being an obvious SF Pro
  stand-in, or if we want JellyRS to have slightly more personality than a pure Apple
  clone.

### Also surfaced in research, lower priority

- **Geist** (Vercel's UI typeface, OFL-licensed, on GitHub as `vercel/geist-font`) —
  purpose-built for developer-tool UI, rated close to SF Pro Display by the same
  aggregator sites. Good second alternative if Inter's letterforms don't sit right in
  practice; same OFL bundling terms apply (verify the repo's `LICENSE` directly before
  relying on this, since this wasn't cross-checked as thoroughly as Inter/Plex above).
- **Source Sans 3 / DM Sans / Public Sans** — other OFL grotesques sometimes listed as
  SF Pro–adjacent; not specifically evaluated here, mentioned only in case Inter/Plex
  don't pan out during implementation.
- **No true metrics-compatible open clone of SF Pro or SF Compact exists** as far as
  this research found — unlike, say, Liberation Sans for Arial/Helvetica, nobody has
  published an open font that matches SF Pro's exact advance widths/kerning table.
  Don't assume one can be found later; budget time for manually tuning our scale
  against whichever font we pick instead.

### Bottom line for implementation

Bundle **Inter** (variable font, or static Regular/Medium/Semibold/Bold weights) as the
single app-wide family, OFL license file shipped alongside it in `assets/fonts/` (or
wherever JellyRS's font loading expects it — check `crates/app` for the egui font
loading setup, likely in `widgets.rs`/`shell.rs` per the design-system doc 15), and keep
IBM Plex Sans noted as the fallback if Inter's shapes don't read well once actually
rendered on screen at JellyRS's real sizes.

**Sources:** Inter project repository/license (`github.com/rsms/inter`), Font Squirrel
license pages for Inter and IBM Plex, Debian's `fonts-ibm-plex` copyright file, IBM's
design-language typography page, `vercel/geist-font` repository. All cross-checked via
web search in this session (not a from-memory claim) — but license *files themselves*
should still be re-read directly before shipping, since license pages can lag behind a
project's actual current `LICENSE` file.

---

## 5. Pairing text with icons (SF Symbols-equivalent rule)

Apple's documented rule (HIG Typography + SF Symbols pages, via the same reconstructed
source):

- **SF Symbols are drawn in weights that correspond directly to the SF font's weight
  steps** — a Symbol rendered at "Semibold" is designed to visually balance with
  Semibold SF Pro text. The practical rule: **match the symbol's weight to the weight
  of the text it sits next to**, not just its size. A Regular-weight label next to a
  Bold-weight icon will look mismatched even if the pixel sizes line up.
- **Symbols and SF text align automatically to a shared baseline/x-height-relative
  position** across all weights and sizes when both come from the SF family — i.e.
  Apple tuned the vertical metrics of SF Symbols specifically against SF Pro's metrics
  so a label+icon pair "just works" without manual baseline nudging.
- Symbols are meant to **convey a concept or stand in for an object**, especially
  inline within or directly beside text — not purely decorative.

**Implication for JellyRS (sidebar/toolbar icon+label pairs):** we are not using SF
Symbols (different licensing situation, same Apple-platform restriction as SF Pro —
out of scope for this doc but worth flagging: SF Symbols is also Apple-platform-only).
Whatever icon set JellyRS uses instead (check `docs/15-DESIGN-SYSTEM.md` /
`design/SKILL.md` for the chosen icon approach), apply the *same rule*: pick/configure
icon weight to match the adjacent label's weight (e.g. a sidebar row at Body/Regular
weight should use a Regular-stroke icon, not a bold glyph), and manually verify
baseline alignment against Inter's actual cap-height/x-height rather than assuming
Apple's automatic alignment carries over — since that alignment was tuned specifically
for the SF Pro + SF Symbols pairing, not for an arbitrary icon-font + Inter pairing.
Budget a manual tuning pass (vertical offset per icon size) in egui rather than
expecting it to align for free.

**Source:** Apple HIG Typography/SF Symbols guidance (reconstructed-mirror content,
same caveat as above — this section especially would benefit from a direct check of
`https://developer.apple.com/design/human-interface-guidelines/sf-symbols` if accuracy
here becomes important).

---

## 6. Open questions / things to verify before relying on exact numbers

1. The macOS point-size table in §1 could not be confirmed against a live, freshly
   rendered copy of Apple's HIG page in this research session (the page is a JS SPA;
   automated fetch only returned the title). It's reconstructed from a static mirror of
   the same content plus cross-checked general knowledge, and is very likely accurate,
   but treat it as "verify before pixel-matching," not as a direct quote.
2. The tracking curve numbers in §3 are the least-confident section — the *shape* of
   the curve (loose at tiny sizes → tightest ~17–20pt → neutral by 80pt) is consistent
   with what Apple documents, but don't treat the specific −26/−23 per-mille figures as
   exact without checking Apple's downloadable SF Pro type specimen/tracking tables.
3. No font was found that's purpose-built as a drop-in metrics-compatible SF Pro
   replacement — Inter and IBM Plex are shape/spirit matches, not metric matches. Plan
   for a manual tuning pass of the type scale (§1 sizes) against whichever font is
   actually bundled, rather than copying Apple's point values verbatim.
