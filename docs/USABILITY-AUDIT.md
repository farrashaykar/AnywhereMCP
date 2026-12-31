# Usability audit for non-developers

Date: 2026-12-30; updated 2026-12-31. Scope: desktop console copy and flows, the published
`v1.0.2` browser console paths, README in English and Indonesian, docs landing
page and help docs. The question behind the audit: can someone who does not
read code install the gateway, connect an AI client, approve a request and get
unstuck without opening a shell full of jargon?

This is a source and copy review, not a moderated usability test with external
participants. No new user was observed. Findings below are labelled as done
(changed in this pass) or open (recommended next). They are not performance or
security claims. The tests and checks named at the end cover the changed
surfaces.

## What already worked

- The desktop app reads the owner key privately and opens signed in. A
  non-developer never has to find and paste `admin.key` in the primary v2 path.
- The separation between the owner key and an agent token is real and repeated
  in several places.
- Approval cards show a plain summary, a diff preview for writes and one clear
  action: **Approve once** or **Reject**. The first decision wins is stated.
- Phone channels, model setup and channel credentials can be configured in the
  console instead of the CLI.
- Dangerous actions confirm first, and the Kill switch explains its effect.
- Empty states exist for most lists and do not pretend there is data.

## Findings and status

| # | Severity | Finding | Change in this pass | Status |
| --- | --- | --- | --- | --- |
| 1 | High | Installing the v2 desktop app still needs a terminal and a source build. Signed installers are not published, so a non-developer cannot install the primary desktop experience unaided. | No product shortcut was invented. The limitation is now stated directly in the README, the docs site and both getting-started guides. | Open, release gate |
| 2 | High | A first-time owner landed on an empty Overview with no ordered next step. | Overview now shows a **Start here** panel when there are no connections and no runs. It names the three steps and offers **Add your first connection** and **Open the guide**. | Done |
| 3 | High | The one-time token reveal did not include the MCP address. A new owner copied a token but still had to find the address elsewhere. | The reveal now shows the MCP address and the connection token as two labelled values, each with a copy button, plus where to paste them. | Done |
| 4 | Medium | Jargon had no in-app explanation: owner key, agent token, lease, loopback, MCP, Bearer, handoff, embeddings. | Added **Help & guide** in the sidebar with a three-step walkthrough, the live MCP address, a glossary and common questions. Sign-in, Overview, Policies, Memory and Connections copy now explains the terms in place. | Done |
| 5 | Medium | Model advice named one small model and did not connect choices to device memory. | `docs/models.md` now has embedding and chat comparison tables, device tiers from 8 GB to 64 GB, vector storage notes and advice for the measured i3-7020U / 7.9 GB laptop. The Models page has the same tables in a collapsible **Choose a model and check device requirements** guide and a short 8 GB quick pick. | Done |
| 6 | Medium | The public docs landing page still said v1.0.0 and told people to open a browser console that v2 removed. | Updated `docs/index.html` to the live `v1.0.2` release, the v2 desktop preview and current guides. The offline demo script and its test hooks are unchanged. | Done |
| 7 | Medium | `desktop/README.md` said D2 had not landed and that the browser console was still present, which contradicted the code and README. | Corrected the status and open-items list in `desktop/README.md`. | Done |
| 8 | Medium | README quickstart assumed a shell and left the beginner to translate scopes, leases and endpoints. | Added a plain-language [Getting started](getting-started.md) guide in English and Indonesian, linked from both READMEs, the docs site and the docs index. It covers install, trial folder, sign-in, first connection, client settings, approval, cleanup, safety, add-ons and troubleshooting. | Done |
| 9 | Low | Memory search modes and handoffs were listed without explanation. | Added a one-line explanation of Keyword, Semantic and Hybrid, and renamed the entry type to **Handoff for the next assistant**. | Done |
| 10 | Low | The Policies rule screen named Allow, Ask and Deny without saying what each means. | Added the three definitions above the rule list and named the effect of changing a rule. | Done |
| 11 | Low | The Workflows page told a non-developer to edit `jobs.toml` with no context. | Copy now says jobs are fixed commands chosen by whoever set up the gateway, that existing workflows can still be run, and that new jobs stay denied until their rule changes. | Done |
| 12 | Low | Raw activity operation names are still shown to all owners. | Left as-is; they are useful for audit and export. | Open, suggestion |
| 13 | Low | The browser console at `v1.0.2` still uses a technical sign-in page, while the v2 desktop app signs in automatically. | Improved the browser sign-in explanation, but did not redesign the old 1.0.x line beyond patch scope. | Open, accepted difference |
| 14 | Medium | After copying the token there was no quick way to tell whether the token, scope and policy would work before pasting it into the AI client. | Added **Test connection** in the token reveal panel and the additive `connection_test` owner operation. It validates the token, pause state, scope and policy without echoing the token or creating an approval request. | Done |
| 15 | Medium | Approval, policy and activity rows led with raw MCP tool names such as `read_file` and `write_file`. | Rows now lead with a plain task label such as **Read a file**, **Change a file** or **Run a job**, while the technical name stays visible beside it in monospace. | Done |
| 16 | Medium | The console copy was English only even though the README and getting-started guide are bilingual. | Added a saved language preference under Settings and an Indonesian translation for navigation, header status, Overview, Connections, Approvals, Policies, Settings, Models, Chat, Memory, Workflows, Activity, approval channels, tunnel panels, connectors, virtual desktop, concurrency and the Help guide. English remains the default when the browser language is not Indonesian. | Done |
| 17 | Medium | Common gateway errors reached the console as raw backend strings. | Added `friendlyError` mappings for invalid or expired tokens, paused or locked access, scope and policy denial, missing jobs or tools, pairing and tunnel failures, and model server failures in English and Indonesian. Unknown errors keep the raw message. | Done |
| 18 | Low | An owner had no single offline page to print with the key addresses and first-run steps. | Added printable `docs/quick-card.md` and `docs/quick-card.id.md`, linked from both READMEs. | Done |
| 19 | Medium | Saving a job needed a manual edit of `jobs.toml` and a restart; the helper only copied a snippet. | **Job setup helper** now validates the ID, absolute program path outside the workspace, arguments, job type and timeout, then appends one new job to `jobs.toml` with an atomic private write and an owner audit event. It shows the restart step, including Quit from the tray and reopen on desktop, and never overwrites existing jobs. | Done |
| 20 | Medium | The model guide showed fixed device tiers without checking the host. | Models now reports local RAM, CPU threads, a GPU check and the suggested tier, highlights the matching tier, and keeps hardware details on the host. | Done |

## What the new in-app guide covers

The sidebar **Help & guide** panel is available on every console page, including
on a narrow window. It is local help only and triggers no owner operation until
the owner chooses a button. It contains:

1. **Start here**: create a connection, paste the address and token into the AI
   client, review requests under Approvals.
2. **Words you may see**: ten plain-language definitions.
3. **Common questions**: lost tokens, models and GPU, phone approval and where
   the longer docs live.

The Overview **Start here** panel only appears before the first connection or
run exists, so it does not add noise to a working gateway. A paused or locked
gateway hides or disables the action that would start a connection.

## Recommended next steps

Ordered by user impact for a non-developer. Items 1 and 2 remain open:

1. **Publish signed desktop installers.** Until a non-developer can download
   and open the desktop app without Cargo or Node.js, the primary flow still
   starts in a terminal. Gate: Windows, macOS and Linux signed artifacts plus a
   plain download page and update path.
2. **Run a moderated test with five non-developers.** The protocol, tasks,
   observation sheet and analysis notes are ready in
   [Usability test kit](usability-test-kit.md). The session itself still needs
   five real participants; record observations without claiming generalization
   from a small sample.

Landed after this audit: Workflows now saves a validated fixed-command job to
`jobs.toml` and explains the restart step, Models labels the tier that matches
the host's detected RAM and GPU, and Connections now opens with a one-click
**Connect AI web** panel that creates a persistent read-only token, starts a
temporary Cloudflare Quick Tunnel automatically, offers on/off, token rotation,
single-connection limit and revoke cleanup plus a public endpoint test, and keeps
the one-command relay installer and OAuth under Advanced options, with EN and ID
guides in `docs/connect-ai-web.md`. The remaining open items are the signed
release gate and the moderated test.

## Verification

The web changes were checked with:

```sh
node tests/links.mjs
npm run check --prefix web
npm run build --prefix web
```

CI runs the Playwright console test, which opens **Help & guide**, checks the
**Start here** panel, verifies the token reveal contains both the address and
the token, clicks **Test connection** to confirm the token check reports a
valid connection, saves a job from **Job setup helper** into `jobs.toml`, and
opens the Models guide to check the detected-device summary. The integration
suite also checks that `connection_test` never creates an approval request and
rejects revoked or invalid tokens, and that `job_save` rejects duplicates,
invalid IDs and programs inside the workspace before applying a saved job after
restart. That run is the source of truth for the UI assertions. The model tables,
getting-started guides and docs site are static content checked by the link
test and the offline site test.
