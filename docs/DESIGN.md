# Desktop console design

Status: the owner chose the **Daylight** direction on 2026-12-31 and it is
applied to the Svelte console in `web/`. It replaces Night Watch as the active
console theme. The Night Watch review mock, Figma pages and saved captures stay
in this document as the previous design record. This does not replace the
frozen owner API contract in `docs/OWNER-API.md`.

## Daylight update (2026-12-31)

Daylight keeps the Blue Current mark and the Geist family. The console has a
navy rail (`#0b1a2d`), a pale blue-gray canvas (`#f2f5f8`), white sheets, one
cobalt action accent (`#2f63e8`) and status colours reserved for pending,
success and danger. The dark theme switches to a matching navy palette
(`#07101d` canvas, `#0a1525` surface, `#5c8dff` action) with the same layout.
The page title is 34 px at weight 600, body copy 14.5 to 16 px, labels 12.5 to
14 px, and code, paths, endpoints and diffs use Geist Mono with tabular figures
for times and counts.

Overview places a four-part facts strip above the work area: MCP endpoint,
gateway status with owner API and version, active connections with calls in
flight, and new-token access with the approval window. The decision queue
follows as the focal point. The first pending request sits on one white sheet:
evidence and actions on the left, agent, request ID and expiry in a right column
separated by a hairline. Additional pending requests and recently resolved runs
use hairline rows instead of stacked cards. Each screen keeps one primary
action; on Overview that is Review request. Light and dark themes, English and
Indonesian copy, 320 to 1440 px layouts and keyboard focus states ship in `web/`.

The editable Figma file is [AnywhereMCP Desktop Console](https://www.figma.com/design/uOsgTxoDulRnYte71utC2k), created 2026-12-28. The Direction v2 page holds the approved Overview card in dark and light. The Foundations page holds `00 Foundations · Night Watch`: the dark and light tokens, typography, controls, ledger states and screen index. The Screens page holds 14 frames laid out in a two-column review grid: Overview dark and light, Connections, Approvals dark and light, Approvals channels, Add connection drawer, Policies, Settings, Memory, Chat, Workflows, Models and Activity. Frames are 1440 px wide; long pages extend past 900 px so the full content can be edited, while the desktop viewport stays 1440 x 900 with native window chrome.

The HTML review artifact is [`docs/design/console.html`](design/console.html). Open
it in a browser to switch pages, toggle the theme, and open the Add connection
sheet. It opens in Night Watch dark and includes the light theme. Static
captures for GitHub review live in `docs/design/shots/`. The HTML is a design
file, not production code. The Svelte console in `web/` carries the Daylight
tokens, Geist Mono, brand mark and System-first theme with a saved
Light/Dark/System choice in Settings. The Night Watch layouts were the first
port and remain below as the previous design record; Overview, shell, buttons,
forms and status colours now follow Daylight. The earlier port covered
Overview (decision queue, recently resolved runs, endpoint, gateway and access
posture), Connections (endpoint panel, tunnel rows, active token ledger and
right-hand Add connection sheet with the one-time token reveal), Approvals
(Queue/Channels tabs, pending ledger with evidence and channel switches),
Policies (Rules/Concurrency tabs, connection defaults and three-way tool rules),
Settings (desktop truth, appearance, connectors and virtual desktop) and
Workflows (workflow and registered job ledgers). Memory and Activity use the
same ledger rows for notes, runs, checkpoints and events; Models and Chat keep
their data-driven structure on the same tokens until their final layout polish.
D2 has removed the browser console, PWA and Python tray; the desktop app loads
`web/dist` and the gateway serves only its APIs.

Note: the sections below this point record the earlier Night Watch design pass
and are kept as the previous design record. Where they differ from the Daylight
update above, the Daylight summary and `web/src/style.css` are current.

## What came from where

- The private `konten` notes were read as a preference check only. No private
  file, image, Figma frame or copy was copied into this repository.
- Geist was copied from the existing `web/` npm dependency with its license.
  Geist Mono was added from Fontsource with its OFL license in
  `docs/design/fonts/`. Icons are the Lucide paths already used by `web/`.
- Workspace name, tokens, requests, jobs and notes in the wireframes are
  invented sample data. They do not describe a real machine or account.
- The HTML uses the same feature set and field names as the owner API snapshot.
  Where a page shows something the API does not have today, it is marked in the
  page notes below and must not be built until it exists.

## Dials

VARIANCE 5, MOTION 2, DENSITY 8.

The console is a working desk, not a landing page. It stays left aligned, uses
asymmetric splits when one side carries more weight, and spends density on
ledger rows, hairline rules and monospace metadata. Motion is limited to press
feedback and short state changes. There are no entrance animations.

## Atmosphere

Night Watch. Deep pine-black surfaces and warm ivory text replace the earlier
cream and forest-green wash. The owner sees the decision queue first; the
endpoint, gateway facts and access posture sit beside it. Orange marks the one
primary action on a screen. Mint means allowed, approved or live. Amber means
waiting. Brick red stays for rejection, destructive actions and locked states.

The dark rail uses the Blue Current Portal Depth mark once at the top: a deep
navy tile, cobalt outer arch, ice inner arch and neon lime token. The mark is a
logo accent only; orange stays the interactive accent for primary actions and
focus, and mint carries success and live status. The light theme keeps the same
roles with deeper ink, burnt orange and deep green so contrast holds.

## Signature element: the decision ledger

Every approval, recorded run, connection row, workflow run and suggested chat
tool uses one ledger entry: a state label and tint, a metadata line for actor
and time, the plain-language action, inline evidence such as a diff or
arguments, and the decision controls at the end of the entry. Pending rows use
the amber surface tint; resolved rows stay on the normal surface with a mint
check or muted completion label. No one-sided colour stripe is used. The same
shape carries through Overview, Approvals, Connections, Policies, Workflows,
Activity and Chat.

This is the object the product is about: an agent asks, the owner decides, and
the outcome stays on record. On Overview the decision queue is the focal stage,
above recent decisions, with the endpoint and posture facts in the side column.

## Palette and roles

| Token | Dark (default) | Light | Role |
| --- | --- | --- | --- |
| `--paper` | `#0b1310` | `#f3f0e8` | app background |
| `--surface` | `#111b17` | `#fbfaf6` | ledgers and panels |
| `--surface-2` | `#16231e` | `#ffffff` | raised controls and diff body |
| `--ink` | `#f2f0e8` | `#141c18` | primary text |
| `--muted` | `#a6b6ac` | `#56635b` | supporting text and metadata |
| `--line` | `#24362e` | `#dad9cf` | hairlines and borders |
| `--accent` | `#ff7a45` | `#cd4d1b` | primary action and focus |
| `--mint` | `#78e0b3` | `#17684b` | allowed, approved and live status |
| `--attention` | `#f2b45e` | `#8b5609` | pending approvals and leases |
| `--danger` | `#ff7f70` | `#b23628` | reject, destructive, locked |
| `--rail` | `#080f0c` | `#101b16` | navigation rail |
| `--brand` | `#4f8cff` | `#4f8cff` | logo mark only |

Rules: no pure `#000000`, no purple or neon gradients, no glow shadows, no
third decorative accent. Status always has a label, not colour alone. On light
surfaces use the deeper orange, green, amber and red values; do not place dark
theme accent values on paper. Contrast is checked when the tokens move into
`web/src/style.css` during D1.

## Typography

- Interface and headings: Geist variable, already a `web/` dependency.
- Data, IDs, paths, tool names, timestamps, diff lines: Geist Mono. Both font
  files and their OFL licenses live in `docs/design/fonts/`.
- Scale: page title 30/1.12 at 660; section title 14/1.35 at 640; body 12.5 to
  13.5; supporting copy 12; metadata 11.5 in mono. Body copy stays at 12 px or
  larger. No oversized H1 and no tracked uppercase eyebrow labels.
- Numbers in metric and token metadata use tabular monospace so counts do not
  jump when the snapshot refreshes.

## Layout and window

- Native Tauri window chrome. The app does not draw its own traffic lights or
  window buttons. The in-app top bar is 58 px: workspace crumb on the left,
  sync state, refresh, theme and Kill switch on the right.
- Left rail is 240 px and stays fixed on desktop. It holds the workspace name
  and state, three nav groups (Gateway, Workspace, Automate), Settings, and the
  version and loopback endpoints at the bottom.
- Content is capped at 1168 px inside the remaining area. Overview uses an
  asymmetric two-column split: decision queue and recent decisions on the left,
  endpoint, gateway facts and access posture on the right. Panels appear only
  where a form, endpoint or evidence block needs grouping.
- The mock targets 1440 x 900 and a practical minimum window of 1024 x 700.
  Below 980 px paired columns collapse; below 760 px the rail becomes a top
  navigation band. No horizontal scrolling at the tested widths.

## Desktop behaviour (proposal for D1)

- The app opens already signed in by reading `admin.key` from the user-only
  state directory. It never asks for the key again unless the file is missing
  or rejected. In that case the empty screen shows the state path and the
  command `anywheremcp admin-key`, matching the current sign-in help.
- If no gateway is running, the app offers to start one for the remembered
  workspace or attach to the configured loopback port. The owner API stays on
  loopback.
- Tray menu: Open console, Pause access (or Resume access), Kill switch,
  Quit. Tooltip: `AnywhereMCP · Gateway running · 2 pending` (state changes to
  paused or locked). Closing the window keeps the tray process alive when the
  setting in Settings is on.
- The Kill switch keeps its confirmation dialog and states what will be
  revoked. The locked state shows an unlock control and explains that access
  stays paused until resumed.

## Components and states

- Buttons: orange primary solid, secondary outline, ghost for low-risk
  actions, danger tint for reject, revoke and rollback. Press moves the control
  down 1 px. Minimum height 34 px on desktop, 44 px for primary mobile tap
  targets after collapse. One primary action per screen: Overview highlights
  Review request; Connections highlights Add connection.
- Inputs: label above, helper below, error below in danger colour. Focus ring
  uses the orange accent border plus tint. No floating labels.
- Ledger entry: state label and optional surface tint (neutral surface, amber
  pending surface, muted denied surface), tool or item name, state tag, mono
  timestamp or countdown, evidence block, then decision controls right aligned.
  No one-sided colour stripe.
- Diff block: monospace, mint additions, brick deletions with light pink text
  on dark and dark red ink on light, context muted. Large diffs collapse to a
  summary line with the full arguments behind a disclosure.
- Notices: mint for state/success, amber for attention, brick for danger.
  Errors are inline and name the failed operation and next step.
- Save bars stick above the content while a form is dirty and say what saving
  affects. Models and Policies show Discard and Save together.
- Loading: skeleton rows keep the height and rhythm of ledger entries. No
  spinner in the page body. Offline state shows a top banner with Retry and
  the last successful sync time.
- Empty states name the next action: no connections, no pending approvals, no
  memory entries, no chat model, no jobs registered, no runs matching a filter.
- Paused and locked: a slim amber banner while paused; a full banner above the
  page while locked, with Unlock gateway and a note that tokens and schedules
  stay disabled.
- Token creation: the Add connection sheet closes into a one-time reveal block
  with Copy and a warning that the token cannot be retrieved again.

## Pages

### Overview (kept as the landing page)

The owner kept Overview as home. The top of the page states the live facts in
one line: two requests need a decision and three connections are active. The
main column starts with the decision queue, where the first pending request is
expanded with its path, agent lease, plain summary, inline diff and the primary
Review request action, with Reject beside it. A second compact pending row
sits below. Recently resolved entries follow on the normal surface with mint
checks or muted completion labels.

The side column holds three compact panels: MCP endpoint with copy control,
Gateway facts (status, workspace, owner API, MCP listener, version) and Access
posture (connections, calls in flight, new-token access and approval window).
The earlier three-number stat strip is removed; counts live in the header line
and posture rows where they carry context.

### Connections

Endpoint block, allowed tunnel hostnames with limit awareness, and active
tokens as ledger rows. Each row shows name and id, access mode, lease or "no
lease until revoked", scope, and Revoke. Add connection opens a right sheet
with name, access, lifetime, lease minutes and an optional tool/job scope.
That sheet and token reveal are the only creation path.

### Approvals

Tabs for the queue and channels. Pending entries show tool, agent, request id,
countdown, a plain summary, diff or arguments, channel delivery status and
Reject / Approve once. Resolved entries stay in a quieter recently-decided
list. The Channels tab lists Telegram, WhatsApp Business, signed webhook and
ntfy with configured and enabled states, setup environment variable snippets
and the privacy note about paths. The current console mixes both on one page;
the tab split keeps review focused.

### Policies

Connection defaults, tool permissions, and concurrent access. Tool rules are
rows with a three-way Allow / Ask / Deny control and a short description. The
concurrency block includes active slots with Release slot. A sticky save bar
states that saving expires open approvals and does not change existing token
lifetimes. Saving a local draft never overwrites a newer policy without a
reload prompt.

### Memory

Search with Keyword / Hybrid / Semantic mode, New entry composer for a note or
handoff, export, and a ledger of shared entries. Each entry shows kind, author,
time, text and delete. The wireframe shows similarity only when a search has
run. The empty and no-results states offer clearing the search or creating the
first note.

### Chat

Model header with endpoint and local badge, transcript, shared-context
disclosure, and suggested tool calls in a ledger proposal block. A tool
proposal needs an agent token before Submit request or Resume request, so tool
access still uses a scoped token and policy. The composer holds the message,
"Use shared memory", "Suggest tools" and Send. If chat is off, the page shows a
single setup panel linking to Models.

### Workflows

Workflow rows show name, schedule, state, step count and the ordered step list,
with Run, Duplicate, Edit and Delete. New workflow opens the editor with a
name, repeat minutes (0 for manual), up to 12 ordered job steps with reorder
and remove, and a warning when a schedule runs without further approval.
Registered jobs from `jobs.toml` are listed read-only with command, timeout and
current rule. A failed step stops the workflow and its schedule.

### Models

Paired Chat and Embeddings panels: provider, endpoint, model name, Find models,
Test model, remote-endpoint consent when applicable, and inline test outcome.
The Memory index block holds default search mode, minimum similarity, retention
in days, indexed count with progress, Clear index and Rebuild. Changing the
embedding model clears vectors and keeps notes; the copy says so before save.

### Activity

Tool runs with filter by connection and Export activity, then File recovery
with checkpoints and Roll back, then the event log. Multi-column numbers stay
monospace. Outcome tags reuse approved, pending and denied colours. Export
wording states that arguments and results are excluded.

### Settings

Desktop app truth block (key loaded from `admin.key`, workspace and endpoints,
version), tray behaviour, appearance theme, connectors from the vault, and the
Virtual desktop controls. Approval channel setup stays under Approvals because
it is part of the decision flow. Desktop-only capabilities that do not exist
in the API yet, such as "close window keeps tray alive", are proposals for D1
and need backend support before they appear in the shipped app.

## Motion and accessibility

- Only state changes use motion: 120 to 160 ms on opacity and transform for
  notices, sheet slide-in and pressed buttons. All motion sits inside
  `prefers-reduced-motion: no-preference`.
- Focus rings are always visible. Ledger actions are real buttons, not row
  clicks. The drawer traps focus and Escape closes it. The current console
  reuses native selects and checkboxes; keep them reachable by keyboard.
- Status is never colour alone: tags carry words, counts have labels, icons
  have accessible names.

## Decisions and remaining review

Approved on 2026-12-28:

1. Direction: Night Watch, dark pine and ivory with orange primary actions,
   mint approved/live, amber pending and brick danger, chosen from the
   Direction v2 card in Figma. Dark is the review mock default; the product
   keeps System theme as the saved default so light follows the OS.
2. Overview stays as the home screen.
3. Settings grouping: connectors and virtual desktop stay there, approval
   channels stay under Approvals.
4. Tray setting starts on. Overview dark and light frames are included.
5. Geist Mono is included with its OFL license in `docs/design/fonts/`.
6. Minimum window 1024 x 700 and native window chrome are accepted.
7. Figma holds the editable file: Direction v2 (approved card), Foundations
   (`00 Foundations · Night Watch`) and Screens (14 frames).

Status update (2026-12-31): the owner selected Daylight and the Svelte console
in `web/` implements it using `docs/OWNER-API.md`; `desktop/src-tauri` already
exists. Remaining before D8 closes: the owner walkthrough of the final 14-frame
Screens page (refreshed for Daylight where needed) and any wording or layout
fixes in Figma. D10 security sign-off remains open.
