# Server protocol and sign-in

How a game and a server talk. It serves `specification/MULTIPLAYER.md` and `specification/SERVER.md`, and changes only as `AGENTS.md` rule 24 says. Numbers in the limits are starting values, to be measured.

"Client" is a guest's game. "Server" is a dedicated server or a host's game; they speak the same protocol.

## 1. Connection

- Transport: QUIC, always encrypted. One UDP port. Default port: not chosen yet; it is to be one that IANA lists as unassigned; a host's game uses any free port when the default is taken.
- Address: `wanderlands://host[:port]`, or `host[:port]`. IPv6 addresses go in square brackets. Any other scheme, a path, a query or user information is refused.
- Server certificate:
  - Issued for the domain by an authority the system trusts: accepted.
  - Anything else: the client remembers its fingerprint at the first connection. If it differs later, the client warns and stops unless the player agrees.
  - A server that requires sign-in must have the first kind.
- At a first connection of the second kind, someone in between could pose as the server and read a password. The game therefore tells players not to reuse a password from elsewhere.

| Channel | Delivery | Carries |
| --- | --- | --- |
| Control | reliable, in order | joining, content, inventory, actions and results, block changes, chat |
| Bulk | reliable, any order | whole chunks, pack files |
| Motion | unreliable | movement input; positions of players, creatures and moving things |

Motion messages carry a tick number; older ones are dropped. A chunk carries a revision. The client holds back a block change for a chunk it does not have yet, up to a limit, and drops changes older than the chunk's revision.

## 2. Format

- A message is a type number (`u16`), then its fields. A frame on a reliable channel starts with its length.
- Fields use the postcard 1.x wire format. Text is UTF-8.
- Type numbers are assigned by hand in this document and never reused.
- The receiver checks the length against the limit for that type **before** it reserves memory. Every list, text and index has its own limit. Numbers must be finite and in range.
- A message that does not decode, has bytes left over, has an unknown type or is not allowed in the present state ends the connection with `bad_message`.
- Kinds travel as numbers. The table that gives each number its full id comes with the content, and `KindAdded` extends it. The numbers hold for one connection only.

## 3. States

```
connected -> hello -> [sign-in] -> [packs] -> joining -> playing -> closed
```

| State | Client may send | Time limit |
| --- | --- | --- |
| connected | `Hello` | 5 s |
| hello | `SignInStart`, `Resume`, `Enter`, or close (a query only) | 5 min, as the player may be typing a password |
| sign-in | `SignInFinish`, `SignInCancel` | 5 min |
| packs | `PackRequest`, `PacksReady` | 5 min for the player to confirm; then 30 s without progress |
| joining | `Ready` | 60 s |
| playing | all of section 5 | 15 s without any message |

Connections in every state before `joining` count towards the limit for connections not yet joined.

## 4. Joining

| # | Message | From | Fields |
| --- | --- | --- | --- |
| 1 | `Hello` | client | protocol version, game version |
| 2 | `ServerInfo` | server | protocol version, game version, server id, server name, world name, players now and at most, password needed, identity (`username` or `sign_in`), sign-in methods (id, label) |
| 3 | sign-in, or `Resume` with a resume token | client | only when identity is `sign_in`; section 10 |
| 4 | `Enter` | client | username, password if needed, wished view distance |
| 5 | `Refused` | server | error code, details for that code |
| 6 | `Admitted` | server | player id, username, granted view distance, tick rate |
| 7 | `PackList` | server | packs of the world, in load order: id, version, name, author, licence, whether it has scripts, files with size and digest; empty when there are none |
| 8 | pack transfer | both | section 11; ends with `PacksReady` |
| 9 | `Content` | server | number table for the kinds, digest of the finished definitions |
| 10 | `WorldState` | server | tick, time of day, difficulty, own game mode, body, health, hunger, air, inventory, waypoints, players present |
| 11 | `Chunk` | server | see section 5 |
| 12 | `Ready` | client | sent once the chunks around the player are there |

- A server query, as the Multiplayer screen uses, is steps 1 and 2 and then a close. It shows no player names.
- The pack list and files are sent only after `Admitted`, so a password or sign-in also protects them.
- After loading the packs, the client compares its definitions with the digest in `Content`. If they differ, it leaves with `content_differs`. This catches a script that does not give the same result everywhere.
- `Refused` is also sent in answer to `Hello` when the versions do not fit. `Hello` and `Refused` never change their format, so any two versions can tell each other why they cannot talk.
- A player is in the world from `Ready` on. Until then nothing can hurt them.
- If the same identity joins while its older connection is still open: with sign-in, the new one replaces the old one; without sign-in, the new one is refused with `name_in_use`. Otherwise anyone could throw a player out by using their name.
- Usernames: 2 to 64 characters of `A-Z a-z 0-9 _ -`, compared without upper and lower case (`game-mechanics/MULTIPLAYER.md`).
- Passwords: sent only inside the encrypted connection, compared in constant time, never logged. A dedicated server stores only a slow salted hash; a host's game keeps the password in memory for the session.

## 5. Playing

### Client to server

| Message | Fields | Checks on the server |
| --- | --- | --- |
| `Input` (motion) | tick, moves and jump, duck and run, view direction; repeats the last few ticks against loss | tick within a small window; one input per tick; the server moves the body itself |
| `BreakStart`, `BreakStop` | place, face | reach, sight, chunk loaded; the server counts the breaking time |
| `Use` | place and face, or an entity, or nothing; hotbar slot | reach, sight, item in hand |
| `Hit` | entity | reach, attack pause |
| `SelectSlot` | slot | in range |
| `ScreenOpen`, `ScreenClose` | own inventory; block screens open by `Use` | reach, for as long as it is open |
| `SlotClick` | screen id, revision, slot, kind of click | screen open, slot in range; the server works out the result |
| `Drop` | slot, one or all | item present |
| `Return` | none | the player is dead |
| `WaypointAdd`, `WaypointTrack`, `WaypointDelete` | name or id | limits of the game spec |
| `Chat` | text | length, rate, no control characters |
| `Command` | name, arguments | permission, checked on the server only |
| `ViewDistance` | chunks | limited to the server's own |
| `Leave` | none | |

- Each action carries a sequence number. The server answers with `Done` or `Denied` (sequence, error code). The client may show an expected result at once and takes it back on `Denied`.
- The client never sends an item, a count, a damage or a position as a fact. The one exception is taking an item from the item list in creative mode: it names the item, and the server checks the mode.

### Server to client

| Message | Fields |
| --- | --- |
| `Chunk`, `ChunkGone` | position, revision, compressed blocks with states and fluid levels |
| `Blocks` | chunk, revision, list of changed places |
| `BreakProgress` | entity, place, stage |
| `Appear`, `Change`, `Vanish` | entity id, kind; look and state; for players, creatures, lying items, arrows and falling blocks |
| `Positions` (motion) | tick, list of entity, position, turn |
| `OwnBody` (motion) | last input handled, exact body state; the client replays its later inputs from here |
| `Vitals` | health, hunger, saturation, air, effects |
| `Screen`, `Slots` | screen id, revision, slots, held stack, progress |
| `World` | time, difficulty, game mode |
| `Sound`, `Effect` | logical name, place |
| `Players` | joined, left, username |
| `Message` | from a player or the game, text or translation key with values |
| `KindAdded` | number, full id |
| `Closing` | error code, text |

- A client receives chunks and entities only within its granted distance. It is not told of what lies outside it.
- The seed is not sent. World generation gives the same land on both sides, so sending only changed chunks is a possible later saving, at the price of revealing the seed.
- Sounds and textures are named by logical name, so each player's asset packs apply.

## 6. Limits

| What | Limit |
| --- | --- |
| Control message from a client | 4 KiB |
| Motion message | one datagram, about 1.2 KB |
| Message from the server | 1 MiB |
| Chunk after unpacking | the size of a chunk in the game spec; unpacking stops there |
| Packs of one server | 256 MiB, 4096 files, 64 packs |
| One script file | 256 KiB, as for local mods today |
| Client messages | 64 a second reliable, 32 a second input; short bursts of twice that |
| Chat | 256 characters, 1 a second, bursts of 4 |
| Connections not yet joined | 4 per address, 64 in all |
| Failed passwords and joins | 8 a minute per address |
| Unsent data per client, packs not counted | 16 MiB, then the client is disconnected as too slow |

A client over a rate is first ignored, then disconnected with `too_fast`. The client applies its own limits to the server's messages: a bad server must not crash a game.

## 7. Error codes

Codes are stable text, shown through translation keys. The server's own text is shown as plain text and marked as coming from the server.

| Code | Details |
| --- | --- |
| `version` | the server's protocol and game version |
| `password` | |
| `sign_in_required`, `sign_in_failed`, `sign_in_expired` | methods |
| `name_invalid`, `name_in_use`, `name_taken` | |
| `full`, `not_allowed`, `banned`, `kicked` | reason, if given |
| `pack_declined`, `pack_damaged`, `pack_failed`, `content_differs` | the pack, if known |
| `bad_message`, `too_fast`, `too_slow`, `timeout` | |
| `stopping`, `host_left`, `closed`, `internal` | |
| For `Denied`: `reach`, `gone`, `no_item`, `no_room`, `permission`, `mode`, `not_now` | |

`internal` never carries details from inside the server.

## 8. Versions

- The protocol version is one number. Until the first release with multiplayer it is 0, and only identical builds can connect.
- After that, both sides must have the same protocol version. The game version may differ if the protocol and the digest in `Content` fit.
- A change to any format, limit or meaning raises the number. A later need for optional parts would add a list of features to `ServerInfo`.
- Each release states its protocol version. Recorded messages of every version are kept as test files.

## 9. Discovery on the local network

- DNS-SD over multicast DNS, service `_wanderlands._udp.local`.
- Properties: record version, protocol version, game version, server id, world name, host username or server name, players now and at most, sign-in needed, password needed.
- A host announces only while the world is open and withdraws the entry on closing. A dedicated server announces if its configuration says so; default: off.
- Everything in an entry is untrusted text: checked, shortened and never used for trust. The client asks the server itself (`Hello`) before it shows an entry as joinable.
- Entries are keyed by server id, since one server may appear on several network interfaces. At most 64 are shown.
- Networks that block multicast show nothing. The host's screen therefore also shows the address to type in.
- "Anyone on the local network" is meant literally: a host's game accepts connections only from private and link-local addresses, so a forwarded port does not open a home world to the internet by accident. Whether public IPv6 addresses of the same network must also be accepted is to be tried.

## 10. Sign-in

Part of the MVP, for servers whose owner requires it.

### Why the server signs in, not the game

The server is the registered client of the sign-in service and keeps the client secret. The game never sees a token of the service. This also works with services that need a secret or offer plain OAuth only.

### Flow

1. The game listens on `127.0.0.1` at a free port. It makes a random `verifier` and sends `SignInStart` with the method, the hash of the verifier and that port.
2. The server answers `SignInPage` with an `https` address and a time limit. The game checks that its host is the host it is connected to, then opens the browser.
3. The server's page names the server and asks the player to go on. It then sends the browser to the sign-in service, with state, nonce and PKCE.
4. The service returns the browser to the server's own `https` address. The server exchanges the code and finds the account:
   - OpenID Connect: checks the ID token's signature, issuer, audience, expiry and nonce. The identity is issuer and subject.
   - Plain OAuth: asks the service's user address with the token. The identity is the service and the account's fixed id, never the name or e-mail.
5. The server discards the service's tokens and sends the browser to `http://127.0.0.1:<port>/` with a one-time code and **its own host name**.
6. The game **checks that this host name is the one it is connected to**, shows a closing page, and stops listening.
7. The game sends `SignInFinish` with the code and the verifier. The server checks both, once, within 60 s, on the same connection. Then `Enter` follows.

### What the steps protect against

| Attack | Protection |
| --- | --- |
| Someone sends a player a link so that the player signs in for them | The result goes to `127.0.0.1` on the machine with the browser, not to whoever started it; the server's page asks first |
| A bad server passes on another server's sign-in page to act as the player there | The host name check in step 6. The one in step 2 is not enough, as a page can redirect |
| Another program on the machine reads the code | The code is useless without the verifier and the connection |
| Replay | State, nonce and codes are used once and expire |
| A service's answer leads the server into its own network | Service addresses come from the server's configuration only; no redirects are followed |

This flow is our own combination of known parts. It needs a security review before it ships.

### Staying signed in

- After sign-in the server gives a random resume token, valid for 32 days and replaced at each use. The server stores only its hash (rule 33). The game stores it in its data folder, per server, readable by the player's own account only.
- Signing out deletes it on both sides. A ban ends all tokens of the account.
- Without sign-in there are no resume tokens.

### Data

- Only the `openid` scope is asked for, or the smallest scope with an account id in plain OAuth. No e-mail, no real name.
- Stored: service, account id, username, first and last visit. Account ids and addresses never appear in ordinary logs (rule 34).

### Server configuration

`identity` is `username` or `sign_in`. For `sign_in`, per method: id, label, kind (`oidc` or `oauth`), client id, the name of the environment variable or secret file that holds the secret, and
- for `oidc`: the issuer;
- for `oauth`: the authorise, token and user addresses, the scope, and which field holds the account id.

Tests use a mock service, never a real one (rule 33).

## 11. Packs and scripts

1. The client compares `PackList` with the packs it fetched before, by digest. If nothing is missing it sends `PacksReady`.
2. Otherwise it shows names, versions, authors, licences, total size and whether there are scripts, and waits for the player. Declining closes the connection with `pack_declined`.
3. After the player confirms, it sends `PackRequest` with the digests of the missing files. The server sends them as `PackPart` (digest, offset, bytes). An interrupted transfer goes on from the last whole file.
4. The client checks each file's size and digest, and then checks it like any local pack. Sizes are checked during the transfer, not after it.
5. It loads the packs in the order of the list and sends `PacksReady`.

- Files are stored by digest in an area for fetched packs, apart from the player's own. File names from the server are only labels: they never form a path outside that area. Only known file types are accepted.
- The player's agreement is remembered per server for exactly this list. Any change in the list asks again.
- Scripts run in the sandbox with no files, no network and no other programs, within the script memory of the player's settings and a time limit per call and per tick. They are unloaded when the player leaves the server.
- A script's result on the client is only a forecast. The server's result replaces it.
- Asset packs of the player are the player's own business and are not mentioned in the protocol.
- Until a pack format is specified, a "pack" is one script file of the mods folder, with its name as id and its digest as version.

## 12. Later: appearance

Not part of the first version; it gets its own protocol version.

- `AppearanceSet` (client, in `joining` and `playing`): format number, chosen parts and colours.
- `Appearance` (server): player, the same fields. Sent on joining and on change, to clients that can see the player.
- Changes: at most one every 10 s.
- The server may refuse one with `appearance`; the player then has the standard look.
- A client that cannot show an appearance shows the standard look.
- Parts and colours come from a fixed list; no pictures are sent.

## Open points

- Whether bevy_quinnet 0.24.0 can enforce these size limits before reserving memory. To be proven in a trial when connecting is built.
- Measured size of a compressed chunk, which sets the limits for land.
- Whether positions need compression for many creatures.
