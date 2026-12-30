# Usability test kit for non-developers

This kit helps run the moderated test recommended in
[Usability audit](USABILITY-AUDIT.md). Five participants is a small qualitative
sample, not a statistical claim. The goal is to find where a first-time owner
gets stuck, not to prove the product works.

## Before the session

- Use a disposable workspace with one harmless file, for example `hello.txt`.
- Install the build you want to test. Do not debug the install during the
  session; stop and reschedule if the setup is broken.
- Prepare a Telegram bot or test webhook only if you are testing phone
  approvals. Otherwise skip that task.
- Ask permission to record screen and audio. Offer a no-recording option.
- Tell the participant there are no wrong answers and you are testing the
  interface, not them. Ask them to think aloud.
- Keep the facilitator quiet during a task. Note where they look, what they
  click and what they say. Only help after two minutes or if they ask directly;
  record every help as a failure point.

## Participant profile

Recruit people who use AI chat or coding assistants but do not write code or
run terminals regularly. Mix Windows, macOS and Linux if possible. Do not
recruit the maintainer or anyone who has used AnywhereMCP before.

## Session outline (30 minutes)

| Time | Activity |
| --- | --- |
| 0 to 3 min | Welcome, consent, explain think-aloud |
| 3 to 8 min | Open the console, find the owner key if needed, locate Connections |
| 8 to 15 min | Create a read-only connection and connect an AI client |
| 15 to 21 min | Trigger one read request, approve it, check Activity |
| 21 to 26 min | Find the model guide and say which model fits their laptop |
| 26 to 30 min | Ask the closing questions and thank them |

## Tasks

1. **Find the owner key and open the console.** Do not type it in chat.
2. **Create a connection** named `Trial assistant` with read-only access and a
   timed lease.
3. **Find where the token is shown again.** Expected observation: does the
   participant notice it is shown once? Do they ask for it back?
4. **Copy the MCP address and token into the AI client settings.** Observe
   whether the participant confuses the owner key with the connection token.
5. **Ask the AI client to list the workspace files and approve the request.**
   Expected observation: can they find Overview or Approvals and tell whether
   the decision is final?
6. **Open Activity and check what happened.** Can they find the run outcome?
7. **Open Models and decide what to install on an 8 GB laptop without a GPU.**
   Observe whether the quick pick and tables are found.
8. **Optional: turn on a phone channel and send a test notification.**

## Observation sheet

Copy one sheet per participant. Use `Y` for independent, `H` for help needed,
`F` for failed or gave up.

| Item | Y / H / F | Time | Notes and exact quotes |
| --- | --- | ---: | --- |
| Opened console | | | |
| Found Connections | | | |
| Created read-only connection | | | |
| Understood token is shown once | | | |
| Found MCP address | | | |
| Kept owner key out of client | | | |
| Found pending request | | | |
| Approved once successfully | | | |
| Found run in Activity | | | |
| Found model guide and chose a model | | | |
| Optional phone channel test | | | |

## Closing questions

- What did you expect to happen when you clicked that button?
- Which word or label was confusing?
- Where did you look for the token after the panel closed?
- Did you know the difference between the owner key and connection token?
- What would you change on the first screen?

## Analysis

Group findings by task, not by participant. For each problem record:

- task and step;
- frequency (how many of the five hit it);
- severity: blocker (cannot finish), major (finished only with help),
  minor (slow or unsure but finished);
- a proposed copy or flow fix;
- whether it needs a code change, documentation change or design decision.

Publish raw notes only with participant consent and with names removed. Keep
the report honest: do not generalize from five people to all non-developers.
Add an entry to [Usability audit](USABILITY-AUDIT.md) with the date, build
commit, participant count and the top three issues.
