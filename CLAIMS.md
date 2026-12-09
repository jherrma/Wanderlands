# Claims

A claim is written here before any work on an item starts. When the work stops or is merged, the claim is set to `released` or `done`, or removed.

Until the repository is on a git forge, a claim is published by editing this file and committing the change, so other sessions see it.

## Status words

These definitions hold for this file and for `WORK.md`:

- `open`: no one holds the item (used in `WORK.md` only).
- `claimed`: a session has chosen the item and written its claim, but work has not started.
- `in-progress`: work on the item has started.
- `released`: the session stopped without merging; the item is `open` again.
- `done`: the change is merged.

An open claim is one with status `claimed` or `in-progress`.

## How to claim

1. Check `WORK.md`: the item is `open`, its dependencies are done and it has no blocker.
2. Check this table: no one holds the item, and no one (you or anyone else) holds another open claim in the same lane for the same role.
3. Add a row with status `claimed`, and set the item to `claimed` in `WORK.md`.
4. When work starts, set the row and the item to `in-progress`.
5. When the change is merged, set the row to `done` and the item to `done` in `WORK.md`.
6. When you stop without merging, set the row to `released` and the item back to `open`.

## Rules

- A claim MUST be written before any work starts.
- At most one open claim per role per lane at a time, for everyone, not only per session. The reason: two sessions must not write the same lane at once. A lane MAY have one open spec-writer claim and one open implementer claim at the same time, because the two roles write different files.
- A session that stops MUST release its claim.
- A claim older than 14 days with no change, here or in its work, MAY be released by the operator.
- "Claimed by" is a plain name for the session or person. No email addresses or other personal data (rule 34).
- Rows with status `done` or `released` MAY be removed.

## Table

Status is one of: `claimed`, `in-progress`, `released`, `done`. Dates are YYYY-MM-DD.

| Item ID | Claimed by | Date claimed | Status |
| --- | --- | --- | --- |
| EXAMPLE: ENG-01 | EXAMPLE: session-a (not a real claim) | 2026-12-09 | EXAMPLE: claimed |
