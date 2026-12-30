# Usability audit for non-developers

Date: 2026-12-30. Scope: desktop console copy and flows, the published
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
| 16 | Medium | The console copy was English only even though the README and getting-started guide are bilingual. | Added a saved language preference under Settings and an Indonesian translation for navigation, header status, Overview, Connections, Approvals, Policies, Settings and the Help guide. English remains the default when the browser language is not Indonesian. Models, Chat, Workflows, Activity, channel and tunnel panels keep English copy for the next pass. | In progress |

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

Ordered by user impact for a non-developer. None of these are claimed as done.

1. **Publish signed desktop installers.** Until a non-developer can download
   and open the desktop app without Cargo or Node.js, the primary flow still
   starts in a terminal. Gate: Windows, macOS and Linux signed artifacts plus a
   plain download page and update path.
2. **Finish the Indonesian console pass.** The language preference and main
   navigation, Overview, Connections, Approvals, Policies, Settings and Help
   guide are translated. Models, Chat, Workflows, Activity and the channel and
   tunnel panels still need Indonesian copy.
3. **Run a moderated test with five non-developers.** Give each participant a
   disposable workspace and the task "connect your AI client and approve one
   read". Measure time to first successful approval, where they look for the
   token, and whether they confuse the owner key with an agent token. Record
   observations without claiming generalization from five people.
4. **Add a job setup helper and clearer Jobs split.** A non-developer cannot add
   a new job without editing `jobs.toml`. Either provide a form for the fixed
   command fields with a preview of the exact command, or keep jobs explicitly
   documented as an advanced setup task. The current empty state now says so.
5. **Make the model guide device-aware.** Detect available RAM and whether a
   GPU is present on the host and label the matching tier in Models. Do not send
   hardware details anywhere or block manual choice.
6. **Give plain-language error messages for the most common failures.** Map
   gateway errors for wrong token, expired token, paused access, missing model
   and tunnel pairing failure to one sentence plus a next action. Keep the raw
   error available behind a details control.
7. **Add a printable one-page quick card.** A single page with the four values
   an owner needs (console address, MCP address, where the owner key lives,
   where to click) is useful for handing a machine to a less technical owner.

## Verification

The web changes were checked with:

```sh
node tests/links.mjs
npm run check --prefix web
npm run build --prefix web
```

CI runs the Playwright console test, which opens **Help & guide**, checks the
**Start here** panel, verifies the token reveal contains both the address and
the token, and clicks **Test connection** to confirm the token check reports a
valid connection. The integration suite also checks that `connection_test`
never creates an approval request and rejects revoked or invalid tokens. That
run is the source of truth for the UI assertions. The model tables,
getting-started guides and docs site are static content checked by the link
test and the offline site test.
