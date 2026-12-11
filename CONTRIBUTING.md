# Contributing to Wanderlands

This file is the short path through the project's working rules, for people and AI agents alike. The rules themselves are in [`AGENTS.md`](AGENTS.md), and the numbers below point to them. Where this file and `AGENTS.md` disagree, `AGENTS.md` wins.

## Before you start

1. Read `AGENTS.md`, above all the clean-room rules (rules 5 to 22). Every task has one role, **spec writer** or **implementer**, and one person or session never takes both roles for the same feature.
2. Read [`specification/SPECIFICATION.md`](specification/SPECIFICATION.md) for what the game must be, and [`WORK.md`](WORK.md) for the ranked work and its lanes.

## Picking an issue

1. Pick an open issue whose **Depends on** issues are closed, whose **Blockers** are gone, and that matches your role (label `implementation` or `spec`).
2. Nobody else is assigned to it. Do not start an issue that someone else holds (rule 37).
3. Search open and closed issues and pull requests for the same work first (rule 36). If it is already done, say so on the issue.

## Claiming and recording the work

A claim is a GitHub issue assignment together with the issue status **in progress**. Both together are the signal that someone is working on the issue. The work is recorded on the issue itself, so anyone can see who does what and where it stands.

| When | What you do on the issue |
| --- | --- |
| You start | Assign yourself and set the status to **in progress**. Then post a comment with your clean-room role, your plan in a few lines and any open question you will not guess. |
| You are blocked | Post a comment that names the blocker and who has to decide. Open a separate issue for a question the spec does not answer (rule 11). |
| You open the pull request | Link it from the issue; the pull request says `Closes #n`. |
| You stop before finishing | Unassign yourself, set the status back to **todo**, and post a comment with what is done and what is left. |

A lane holds at most one assigned open issue per role, whoever holds it (`WORK.md`, "How to use this file").

## Writing an issue

An issue describes the state the game must reach and what the player sees, never how to build it (rule 58). It names no crate, engine part, file, function or tool beyond a required check. How to get there is the implementer's choice, within the specification.

Use this shape:

```markdown
One paragraph: the state the game must reach and what the player sees,
with the spec sections it rests on named in words (for example "creatures
spec, Neutral creatures" or "game spec, Creatures: sizes").

Acceptance:
- [ ] An outcome a player or a test can observe.
- [ ] One outcome per line.

---

**Depends on:** - #n (short reason)

**Blockers:** - none
```

- **Title:** the outcome in plain words, for example "Wolf: a neutral creature" or "Stacks of up to 64".
- **Acceptance:** observable outcomes only. Bad input is reported, never a crash (rule 28).
- **Depends on:** the issues that must be merged first, with a short reason where it helps.
- **Blockers:** `none`, or `BLOCKED: operator decision.` followed by the open question and where it is written down.
- **Labels:** `implementation` or `spec`, one lane label (`WLD`, `PLR`, `MOB`, ...) and one area label (`area: world`, `area: player`, ...).
- A spec change and the implementation that follows it are always two issues (rule 10).

## Pull requests

- One issue per pull request, and nothing the issue does not need (rule 38). Moving code and changing behaviour are separate pull requests.
- Branch from `main`; nobody pushes to `main` directly.
- The description says what changed and why, `Closes #n`, your clean-room role (rule 43), and for a spec change its sources.
- Run `scripts/check` and say which checks ran and which did not (rule 42). A check that did not run is never reported as passed.
- New tests are seen failing before they pass, and the pull request names them (rule 51).

## Unattended agent runs

An agent that works without an operator watching follows these rules on top of the ones above.

- **Pick:** take the lowest-numbered issue that is unassigned, open, an implementation item, and whose **Depends on** issues are all closed. Skip spec-decision issues: an agent may research them and comment with options, but must not decide them.
- **Open questions:** if the acceptance criteria depend on a game-design question the spec does not answer, do not guess. Comment with the question and your recommended answer, unassign, and pick the next issue. Implementation-only choices (names, file layout, test helpers) may be decided and written in the pull request description.
- **Stop:** after two failed attempts at the checks, or when the issue turns out to need a spec change, unassign, comment what is done and what blocks you, and stop. Do not widen the issue.
- **Resources:** run one cargo command at a time under the shared lock. Never run a wasm or web build on the machine that runs the agent unless it is known to have memory for it. Keep screenshots and other development output out of the repository.
- **Merging:** the agent opens a draft pull request that says `Closes #n` and runs the checks. It does not merge unless the operator asks for that merge (rule 4).
- **Report:** one comment on the issue when done or stopped, and one summary at the end of the run listing what was claimed, finished, blocked and stopped.

## Reviews and merging

- Every pull request is approved by someone other than its author before it merges, the operator's own included (rule 59).
- A new commit after an approval needs a new approval.
- A review comment is a claim to check: fix it if it is a real defect, otherwise reply with why not (rule 3).
- Once approved and green, the author merges. An AI agent merges or approves only when its operator asks it to (rule 4).
