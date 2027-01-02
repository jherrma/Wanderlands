# Server protocol and sign-in

How a game and a server talk. It serves `specification/MULTIPLAYER.md` and `specification/SERVER.md`, and changes only as `AGENTS.md` rule 24 says. Numbers in the limits are starting values, to be measured.

"Client" is a guest's game. "Server" is a dedicated server or a host's game; they speak the same protocol.

## 1. Connection

- Transport: QUIC, always encrypted. One UDP port. Default port: 28473, which IANA lists as unassigned; a host's game uses any free port when the default is taken.
- Address: `wanderlands://host[:port]`, or `host[:port]`, in upper or lower case. Without a port it is the default port. IPv6 addresses go in square brackets. Any other scheme, a path, a query or user information is refused.
- Server certificate:
  - Issued for the domain by an authority the system trusts: accepted.
  - Anything else: the client remembers its fingerprint at the first connection. If it differs later, the client warns and stops unless the player agrees.
- At a first connection of the second kind, someone in between could pose as the server and read a password. The game therefore tells players not to reuse a password from elsewhere.

| Channel | Delivery | Carries |
| --- | --- | --- |
| Control | reliable, in order | joining, content, inventory, actions and results, block changes, chat |
| Bulk | reliable, any order | whole chunks |
| Motion | unreliable | movement input; positions of players, creatures and moving things |

The control channel is one stream in both directions, which the client opens with its first message. The bulk channel is one stream from the server, which it opens with its first chunk; so chunks arrive in the order they were sent, but not in order with the control channel, which goes first. A motion message is one QUIC datagram. Either side closes the connection once its last messages have arrived, or after 5 s.

Motion messages carry a tick number; older ones are dropped. A chunk carries a revision. The client holds back a block change for a chunk it does not have yet, up to a limit, and drops changes older than the chunk's revision.

## 2. Format

- A message is a type number (`u16`, two bytes, the low byte first), then its fields in the order of section 13. A frame on a reliable channel starts with its length: four bytes, the low byte first, that count the type number and the fields. A datagram of the motion channel is one message without a length.
- Fields use the postcard 1.x wire format. Text is UTF-8.
- Type numbers are assigned by hand in this document (section 13) and never reused.
- The receiver checks the length against the limit for that type **before** it reserves memory. Every list, text and index has its own limit. Numbers must be finite and in range.
- A message that does not decode, has bytes left over, has an unknown type or is not allowed in the present state ends the connection with `bad_message`. One exception: a motion message that comes before its state is dropped, because a datagram can overtake the reliable message that starts the state.
- Kinds travel as numbers. The table that gives each number its full id comes with the content, and `KindAdded` extends it. The numbers hold for one connection only.

## 3. States

```
connected -> hello -> [sign-in] -> [packs] -> joining -> playing -> closed
```

| State | Client may send | Time limit |
| --- | --- | --- |
| connected | `Hello` | 5 s |
| hello | `SignInStart`, `Resume`, `Enter`, or close (a query only) | 5 min, as the player may be typing a password |
| sign-in | `SignInFinish` | 5 min |
| packs | `PacksReady`, or `Leave` | 30 s |
| joining | `Ready`, or `Leave` | 60 s |
| playing | all of section 5 | 15 s without any message |

What the server may send in each state is in section 13.

A connection from which nothing at all has come for 15 s is broken, in every state. The client shows every 5 s that it is still there, also when it has no message to send. It gives up when it is not in `playing` after 60 s.

The state is `sign-in` from `SignInPage` on, and after `SignedIn` or `Refused` it is `hello` again. A player who cancels closes the connection. The 60 s of the client do not run during the sign-in.

Connections in every state before `joining` count towards the limit for connections not yet joined, and so do those that have not brought a message yet, each until it has joined or closed. An address counts only once it has proven to be the sender's (QUIC's `Retry`); one over the limit is refused without a message.

## 4. Joining

| # | Message | From | Fields |
| --- | --- | --- | --- |
| 1 | `Hello` | client | protocol version, game version |
| 2 | `ServerInfo` | server | protocol version, game version, server id, server name, world name, players now and at most, password needed, identity (`username` or `sign_in`), sign-in methods (id, label) |
| 3 | sign-in, or `Resume` with a resume token | client | only when identity is `sign_in`, up to the `SignedIn` of the server; section 10 |
| 4 | `Enter` | client | username, password if needed, wished view distance |
| 5 | `Refused` | server | error code, details for that code |
| 6 | `Admitted` | server | player id, username, granted view distance, tick rate |
| 7 | `PackList` | server | feature packs of the world, in load order: id, version, name, author, licence, whether it has scripts, digest; empty when there are none |
| 8 | `PacksReady` | client | it has every pack of the list and has loaded them; section 11 |
| 9 | `Content` | server | number table for the kinds, digest of the finished definitions |
| 10 | `WorldState` | server | tick, time of day, difficulty, own game mode, body, health, hunger, air, inventory, waypoints, players present |
| 11 | `Chunk` | server | see section 5 |
| 12 | `Ready` | client | sent once the chunks around the player are there |

- `ViewDistance` changes the wish of `Enter`. What the client gets is always the smaller of its wish and the server's own distance, whichever changes.
- A server query, as the Multiplayer screen uses, is steps 1 and 2 and then a close. It shows no player names.
- The pack list is sent only after `Admitted`, so a password or sign-in also protects them.
- After loading the packs, the client compares its definitions with the digest in `Content`. If they differ, it sends `Leave` with `content_differs`, or with `pack_failed` and the pack if one failed in this game. This catches a script that does not give the same result everywhere.
- `Refused` is also sent in answer to `Hello` when the versions do not fit. `Hello` and `Refused` never change their format, so any two versions can tell each other why they cannot talk.
- A player is in the world from `Ready` on. Until then nothing can hurt them.
- If the same identity joins while its older connection is still open: with sign-in, the new one replaces the old one; without sign-in, the new one is refused with `name_in_use`. Otherwise anyone could throw a player out by using their name.
- Usernames: 2 to 64 characters of `A-Z a-z 0-9 _ -`, compared without upper and lower case (`game-mechanics/MULTIPLAYER.md`).
- Passwords: sent only inside the encrypted connection, compared in constant time, never logged. A dedicated server stores only a slow salted hash; a host's game keeps the password in memory for as long as the world is open.

## 5. Playing

### Client to server

| Message | Fields | Checks on the server |
| --- | --- | --- |
| `Input` (motion) | tick, moves and jump, duck and run, view direction; repeats the last few ticks against loss | newer than the last one handled; one input per tick; the server moves the body itself |
| `BreakStart` | place, face | reach, sight, chunk loaded; the server counts the breaking time |
| `BreakStop` | none | |
| `Use` | place and face, or an entity, or nothing; hotbar slot | reach, sight, item in hand |
| `UseStop` | none; the player let go of the use button, which ends eating | a use is going on |
| `Hit` | entity | a creature or another player, to whom it does nothing unless both are in survival mode; reach, sight; the server counts the recovery (`specification/TOOLS-AND-WEAPONS.md`, Fighting) |
| `SelectSlot` | slot | in range |
| `ScreenOpen`, `ScreenClose` | own inventory; block screens open by `Use` | no other screen is open; of a block, reach for as long as it is open |
| `SlotClick` | screen id, revision, slot, kind of click | that screen is open and has the slot, and nobody else has changed the slot or the stack on the pointer since that revision; the server works out the result |
| `Drop` | a hotbar slot, one or all, or the stack on the pointer | item present |
| `Return` | where: the spawn point or the world's start | the player is dead |
| `WaypointAdd`, `WaypointTrack`, `WaypointDelete` | name or id | limits of the game spec |
| `Chat` | text | length, rate, no control characters |
| `Command` | name, arguments | permission, checked on the server only |
| `ViewDistance` | chunks | limited to the server's own |
| `Leave` | reason: none, or an error code and the pack, if known | |
| `SignOut` | none; the server discards the resume token of this connection | identity is `sign_in` |

- What a player writes comes back to everybody who plays as a `Message` from them, also to themselves, so all read it in the same order.
- Each action carries a sequence number. The server answers with `Done` or `Denied` (sequence, error code). The client may show an expected result at once and takes it back on `Denied`.
- Neither side waits for its next tick with an action, its answer, or the changed blocks and slots: they go out in the frame they come about in. The client keeps its actions to 60 a second by itself, at most 8 at once.
- The server keeps at most 8 inputs that wait for their tick, the newest. When none is there, the body waits for up to 8 ticks, as the next may only be late; for each tick it has waited it must have moved on time for 20 before it can wait so long again. A body that may not wait any more moves on without a wish of the player, so it falls.
- A player breaks the block of the last `BreakStart` while they can reach and see it, until `BreakStop`, but for a tick at least. A `BreakStart` that is denied ends the break before it like a `BreakStop`; the client asks again for as long as the player goes on, as the server may have them a little behind.
- A `Use` with no `UseStop` since the last one is the button held on, not pressed again: a door turns only at a press.
- With a face, the player looks at it. Input travels apart from actions, so where the last input looks elsewhere, the middle of the face counts, if it is within reach and in sight.
- The client shows the slots of its player as the server tells them and never changes them itself. A click may follow another before the answer to that has come: what only the client's own clicks have changed since the revision does not count as changed.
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
| `Vitals` | health, hunger, saturation, air, whether a bed holds the spawn point, effects; sent when any changes |
| `Screen` | what the player has open now, also nothing: screen id, revision, kind, place of its block, slots, held stack, progress; sent when that turns, whoever opened or closed it |
| `Slots` | the same without kind and place: the slots that changed |
| `World` | time of day, difficulty, own game mode; sent when one of them changes other than by the passing of time, and every 5 s, as a game may lose ticks |
| `Sound` | logical name, place; without a place it is the player's own |
| `Effect` | logical name, place |
| `Players` | joined, left, username |
| `Waypoints` | the player's whole list; sent after every change to it (`WorldState` has it at joining) |
| `ResumeToken` | a new resume token; section 10 |
| `Message` | from a player or the game, text or translation key with values |
| `KindAdded` | number, full id |
| `Closing` | error code, text |

- A client receives chunks and entities only within its granted distance, and the ring of chunks around it, without which it cannot draw the outermost ones. It is not told of what lies outside.
- The revisions of the land a client is sent grow with each `Chunk`, `Blocks` and `ChunkGone`, whichever chunk it is about. So the client can tell what belongs together when the bulk channel is behind the control channel.
- A client is told of at most 1,024 lying items, the newest, and of at most 1,024 of all others together, the nearest; a server that lets more appear ends the connection with `bad_message`. It is told of them once it plays, as `Positions` say nothing to it before. They are in `Positions` only while they move and for 20 ticks after, and once every 100 ticks, against loss. `ChunkGone` does not end them: `Vanish` does.
- A game that has no rules running shows by itself how a creature falls over, fades, strikes or draws its bow, from when it is told that this began. `attacking` is false for a tick between two attacks.
- A client may hold twice as many chunks as the widest distance it wished for needs, as the server may raise its own. The different blocks of one chunk have at most 16,384 states together. It holds back up to 65,536 changed places. A server that sends more ends the connection with `bad_message`.
- The seed is not sent. World generation gives the same land on both sides, so sending only changed chunks is a possible later saving, at the price of revealing the seed.
- Sounds and textures are named by logical name, so each player's asset packs apply. A `Sound` names all variants of one, without `_` and the number of the variant, and the client picks. One the client does not have is silent.
- A client is told of the sounds within their reach but those its own game makes: all steps and landings, and what the player digs and opens, or hears as their eyes pass the surface of water. It listens to at most 16 in a frame.

## 6. Limits

| What | Limit |
| --- | --- |
| Control message from a client | 4 KiB |
| Motion message | one datagram, at most 1,100 bytes; the smallest packet of QUIC, 1,200 bytes, has room for 1,162 |
| Message from the server | 1 MiB |
| Chunk after unpacking | the size of a chunk in the game spec; unpacking stops there |
| Packs of one server | 64 |
| One script file | 256 KiB, as for local mods today |
| Client messages | 64 a second reliable, 32 a second input; short bursts of twice that |
| Chat | 256 characters, 1 a second, bursts of 4 |
| Connections not yet joined | 4 per address, 64 in all |
| Failed passwords and joins, which is every end before `joining` but that of a query | 8 a minute per address |
| Unsent data per client | 16 MiB, then the client is disconnected as too slow |

A client over a rate is first ignored, then, after as many again as a burst may have, disconnected with `too_fast`. The client applies its own limits to the server's messages: a bad server must not crash a game.

## 7. Error codes

Codes are stable text, shown through translation keys. The server's own text is shown as plain text and marked as coming from the server.

| Code | Details |
| --- | --- |
| `version` | the server's protocol and game version |
| `password` | |
| `sign_in_required`, `sign_in_failed`, `sign_in_expired` | methods |
| `name_invalid`, `name_in_use`, `name_taken` | |
| `full`, `not_allowed`, `banned`, `kicked` | reason, if given |
| `pack_missing`, `pack_failed`, `content_differs` | the pack, if known |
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
- Properties: `record` (the version of these properties, 1), `protocol`, `game` (versions), `id` (server id in hexadecimal digits), `world` and `host` (names, each cut after 48 characters), `players` and `most` (players now and at most), `sign_in` and `password` (whether each is needed, `true` or `false`).
- The name of the entry is the server id, and that of its computer `wanderlands-` and the server id, as the real name of a computer may be personal.
- A host announces only while the world is open and withdraws the entry on closing. A dedicated server announces if its configuration says so; default: off.
- Everything in an entry is untrusted text: checked, shortened and never used for trust. The client asks the server itself (`Hello`) before it shows an entry as joinable.
- Entries are keyed by server id, since one server may appear on several network interfaces. At most 64 are shown.
- Networks that block multicast show nothing. The host's screen therefore also shows the address to type in.
- "Anyone on the local network" is meant literally: a host's game accepts connections only from private and link-local addresses, so a forwarded port does not open a home world to the internet by accident. Whether public IPv6 addresses of the same network must also be accepted is to be tried.

## 10. Sign-in

Part of the MVP, for servers whose owner requires it. It works with any service that speaks OpenID Connect; the owner registers the server there and enters it in the settings. The project itself is registered nowhere.

### Why the server signs in, not the game

The server is the registered client of the sign-in service and keeps the client secret. It asks the service itself who the player is, so it never has to believe the game. The game never sees a token of the service.

### Flow

The authorization code flow with PKCE, with the way back that RFC 8252 gives programs on a player's own computer. So a server needs no domain and no web page of its own.

1. The game listens on `127.0.0.1`, at port 28473 if that is free, otherwise at any free one, and sends `SignInStart` with the method and that port.
2. The server answers `SignInPage` with the address of the service's page and a time limit. In the address are a fresh state, nonce and PKCE challenge, and the way back: `http://127.0.0.1:<port>/<server id>`, the id in hexadecimal digits. Only the scope `openid` is asked for.
3. The game checks the address: `https`, or `http` within this computer when the server is on it too. Then it opens the browser.
4. The service sends the browser back with a code. The game takes it only if the path has the id of **the server it is connected to**, which it works out from that server's certificate, and if the state is that of step 2. It shows a closing page and stops listening.
5. The game sends `SignInFinish` with the code. The server exchanges it at the service, with its secret, the PKCE verifier and the way back of step 2, and checks the ID token: signature, issuer, audience, expiry and nonce. The identity is issuer and subject, never the name or e-mail. It discards the tokens.
6. The server answers `SignedIn`, or `Refused`. Then `Enter` follows.

### What the steps protect against

| Attack | Protection |
| --- | --- |
| A bad server passes on another server's sign-in page to act as the player there | Each server has its own way back. If the page has that of the other server, the game does not take the code; if it has that of the bad one, the service refuses the code to the other server, as the way back must be the same in both steps (RFC 6749, section 4.1.3) |
| Someone in between at the first connection | They have another certificate, so the same holds |
| Someone sends a player a link so that the player signs in for them | The code goes to the computer with the browser, not to whoever began |
| A web page sends the game a code of somebody else | The state |
| Another program on the computer reads the code | The code counts only with the PKCE verifier and the nonce, which the server keeps with the connection |
| Replay | A code counts once, and a sign-in is over with its connection |
| A token that was made for another server | The audience, as each server is a client of its own |
| A service's answer leads the server into its own network | Only the address of the service from the settings and those it names itself are used, encrypted; no redirect is followed |

If the owners of two servers use one registration, the audience is the same for both; the other protections stay.

It needs a security review before it ships.

### Staying signed in

- Once the player is in the world, the server gives a random resume token in `ResumeToken`, valid for 32 days. It replaces the one they came with, which counts until then, so a player whose joining fails can try again with it. The server stores only its hash (rule 33). The game stores it in its data folder by the fingerprint of the server's certificate, readable by the player's own account only, and sends it to no other server.
- `Resume` is answered by `SignedIn`, or by `Refused` with `sign_in_expired`. Then the player can sign in on the same connection.
- Signing out sends `SignOut` and deletes it on both sides. A ban ends all tokens of the account.
- Without sign-in there are no resume tokens.

### Data

- Only the `openid` scope is asked for. No e-mail, no real name.
- Stored for each account: a hash of issuer and subject, the usernames it has used, and the hashes of its tokens with the time they end. Account ids and addresses never appear in logs (rule 34).

### Server configuration

A list of services, each with its name, issuer and client id, and the name of the environment variable or the file that holds the secret, if it has one. With an empty list, `identity` is `username`. `id` and `label` of a method are both the name.

Tests use a mock service, never a real one (rule 33).

## 11. Packs and scripts

No pack files travel over the connection.

1. The client compares `PackList` with the packs it has installed, by id, version and digest. A list that names an id twice is a `bad_message`.
2. If one is missing or differs, it sends `Leave` with `pack_missing` and the pack, closes the connection and shows the list, marking those.
3. Otherwise it loads the packs in the order of the list, without the player's other feature packs, and sends `PacksReady`.

- Scripts run in the sandbox with no files, no network and no other programs, within the script memory of the player's settings and a time limit per call and per tick. They are unloaded when the player leaves the server.
- A script's result on the client is only a forecast. The server's result replaces it.
- Asset packs of the player are the player's own business and are not mentioned in the protocol.
- Until a pack format is specified, a "pack" is one script file of the mods folder, with its name as id and its digest as version and digest. The server names every such file its world uses, also one that failed there: it fails in the guest's game in the same way, and then both have the same content.

## 12. Later: appearance

Not part of the first version; it gets its own protocol version.

- `AppearanceSet` (client, in `joining` and `playing`): format number, chosen parts and colours.
- `Appearance` (server): player, the same fields. Sent on joining and on change, to clients that can see the player.
- Changes: at most one every 10 s.
- The server may refuse one with `appearance`; the player then has the standard look.
- A client that cannot show an appearance shows the standard look.
- Parts and colours come from a fixed list; no pictures are sent.

## 13. Wire format

### Every message

The state is the one the connection is in when the message arrives. "Text 64" is a text of at most 64 characters, "list 64" a list of at most 64 entries. Optional means one byte, 0 for absent or 1 and then the value. A choice is the number given here. The numbers 16, 18 to 31, 52 to 63 and from 86 on are free.

| Type | Message | From | Channel | States | Fields, in this order |
| --- | --- | --- | --- | --- | --- |
| 1 | `Hello` | client | control | connected | protocol version `u32`, game version text 64 |
| 2 | `ServerInfo` | server | control | hello | protocol version `u32`, game version text 64, server id 16 bytes, server name text 64, world name text 64, players now `u16`, at most `u16`, password needed `bool`, identity (0 `username`, 1 `sign_in`), methods |
| 3 | `Resume` | client | control | hello | token 32 bytes |
| 4 | `Enter` | client | control | hello | username text 64, optional password text 128, wished view distance `u16` |
| 5 | `Refused` | server | control | hello, sign-in | error code, details |
| 6 | `Admitted` | server | control | hello | player entity, username text 64, view distance `u16`, ticks a second 1 to 1000 |
| 7 | `PackList` | server | control | packs | list 64 of: id text 256, version text 64, name text 256, author text 256, licence text 256, has scripts `bool`, digest 32 bytes |
| 8 | `PacksReady` | client | control | packs | none |
| 9 | `Content` | server | control | joining | list 65,536 of full ids, digest 32 bytes; the place of an id in the list, from 0, is the number of its kind |
| 10 | `WorldState` | server | control | joining | tick `u64`, time of day `u32`, difficulty, game mode, body, health, hunger `u32`, air `u32`, slots, hotbar slot in hand, waypoints, list 256 of players present |
| 11 | `Chunk` | server | bulk | joining, playing | chunk, revision `u32`, land |
| 12 | `Ready` | client | control | joining | none |
| 13 | `SignInStart` | client | control | hello | method text 64, port 1 to 65,535 |
| 14 | `SignInPage` | server | control | hello | address text 2,048, time limit in seconds `u32` |
| 15 | `SignInFinish` | client | control | sign-in | code text 3,072 |
| 17 | `SignedIn` | server | control | hello, sign-in | none |
| 32 | `Input` | client | motion | playing | tick `u64`, moves of that tick, list 7 of the moves of the ticks before it, the latest first |
| 33 | `BreakStart` | client | control | playing | sequence, block, face |
| 34 | `BreakStop` | client | control | playing | sequence |
| 35 | `Use` | client | control | playing | sequence, target (0 nothing; 1 block, face; 2 entity), hotbar slot |
| 36 | `Hit` | client | control | playing | sequence, entity |
| 37 | `SelectSlot` | client | control | playing | sequence, hotbar slot |
| 38 | `ScreenOpen` | client | control | playing | sequence |
| 39 | `ScreenClose` | client | control | playing | sequence |
| 40 | `SlotClick` | client | control | playing | sequence, screen `u32`, revision `u32`, slot, click (0 left, 1 right, 2 as many as possible, 3 between backpack and hotbar) |
| 41 | `Drop` | client | control | playing | sequence, slot, all `bool` |
| 42 | `Return` | client | control | playing | sequence, where (0 spawn point, 1 world's start) |
| 43 | `WaypointAdd` | client | control | playing | sequence, name text 32 |
| 44 | `WaypointTrack` | client | control | playing | sequence, optional id `u32`; without one, none is tracked |
| 45 | `WaypointDelete` | client | control | playing | sequence, id `u32` |
| 46 | `Chat` | client | control | playing | sequence, text 256 without control characters |
| 47 | `Command` | client | control | playing | sequence, name text 64, list 16 of text 256 |
| 48 | `ViewDistance` | client | control | playing | sequence, chunks `u16` |
| 49 | `Leave` | client | control | packs, joining, playing | optional reason: error code, optional pack id text 256 |
| 50 | `UseStop` | client | control | playing | sequence |
| 51 | `SignOut` | client | control | playing | sequence |
| 64 | `ChunkGone` | server | control | joining, playing | chunk, revision `u32` |
| 65 | `Blocks` | server | control | joining, playing | chunk, revision `u32`, list 4,096 of: place in the chunk `u16`, look, optional fluid level 0 to 8 |
| 66 | `BreakProgress` | server | control | joining, playing | entity, block, stage 0 to 15; 0 when it stopped |
| 67 | `Appear` | server | control | joining, playing | entity, entity look, bearing, position, turn |
| 68 | `Change` | server | control | joining, playing | entity, entity look, bearing |
| 69 | `Vanish` | server | control | joining, playing | entity |
| 70 | `Positions` | server | motion | playing | tick `u64`, list 36 of: entity, position, turn |
| 71 | `OwnBody` | server | motion | playing | tick of the last input handled `u64`, body |
| 72 | `Vitals` | server | control | joining, playing | health, hunger `u32`, saturation `u32`, air `u32`, has a bed `bool`, list 16 of: effect (0 poisoned, 1 burning, 2 eating what is in hand, 3 sleeping), ticks left `u32` |
| 73 | `Screen` | server | control | joining, playing | screen `u32`, revision `u32`, kind (0 inventory, 1 workbench, 2 furnace, 3 chest, 4 large chest, 5 nothing open), optional block, which a kind from 1 to 4 has and no other, the slots that hold something, optional held stack, optional furnace state; the screen is 0 for the kinds 0 and 5 and counts from 1 for those of blocks |
| 74 | `Slots` | server | control | joining, playing | screen `u32`, revision `u32`, the slots that changed, optional held stack, optional furnace state; the screen is that of the last `Screen` |
| 75 | `World` | server | control | joining, playing | time of day `u32`, difficulty, game mode |
| 76 | `Sound` | server | control | joining, playing | logical name text 256, optional position |
| 77 | `Effect` | server | control | joining, playing | logical name text 256, position |
| 78 | `Players` | server | control | joining, playing | 0 joined or 1 left, then entity, username text 64 |
| 79 | `Message` | server | control | joining, playing | optional username of the player it is from, then 0 and a text 1,024, or 1, a translation key text 256 and a list 16 of values text 256 |
| 80 | `KindAdded` | server | control | joining, playing | number of the kind, full id |
| 81 | `Closing` | server | control | hello, sign-in, packs, joining, playing | error code, text 1,024 |
| 82 | `Done` | server | control | playing | sequence |
| 83 | `Denied` | server | control | playing | sequence, error code of a denial |
| 84 | `Waypoints` | server | control | joining, playing | waypoints |
| 85 | `ResumeToken` | server | control | joining, playing | token 32 bytes |

### Values

| Value | Form |
| --- | --- |
| sequence | `u32` |
| entity | `u64`, no two alike at a time; a player's entity is the player id |
| kind | `u16` |
| full id | text 256 that follows the id rules (`game-mechanics/BLOCKS.md`, Ids) |
| states | list 32 of name text 64 and value text 64, no name twice |
| look | kind, states |
| stack | kind, count 1 to 64, states, wear `u32` |
| block | x, y, z as `i32`; y inside the height of the world |
| chunk | x, z as `i32`, counted in chunks; its blocks inside the range of `i32` |
| position | x, y, z as `f32`, each finite and at most 2^31 from 0 |
| turn | about the vertical axis from -2π to 2π, up or down from -π/2 to π/2, as `f32` |
| health | `f32`, finite, not below 0 |
| face | 0 east, 1 west, 2 up, 3 down, 4 south, 5 north |
| difficulty | 0 peaceful, 1 easy, 2 medium, 3 hard |
| game mode | 0 survival, 1 creative |
| hotbar slot | 0 to 8 |
| slot | 0 hotbar and 0 to 8; 1 backpack and 0 to 26; 2 crafting grid and 0 to 8; 3 crafting output; 4 furnace input; 5 furnace fuel; 6 furnace output; 7 chest and 0 to 53; 8 the stack on the pointer; 9 the item list and a look |
| slots | list 128 of: slot, optional stack |
| furnace state | work done on one item in thousandths 0 to 1000, fuel burning `bool` |
| moves | forward, back, left, right as `bool`; stick x and y from -1 to 1 as `f32`; keep footing, jump, duck, start running, start or stop flying as `bool`; turn |
| body | position of the feet, vertical speed `f32` finite, turn; ducking, running, flying, jumped, swimming, swimming pose as `bool` |
| waypoint | id `u32`, name text 32, position, tracked `bool` |
| waypoints | list 100 of waypoints |
| player present | entity, username text 64 |
| entity look | 0 player: username text 64, optional look of the held item; 1 creature: kind, then as `bool` whether it is young, fades away in daylight, strikes or shoots, is upright against a wall, is a bird in the air, stands about at ease; 2 lying item: stack; 3 arrow; 4 falling block: look |
| bearing | hurt, dying, ducking, swimming, holding the key that keeps from walking off an edge as `bool`; the last is for players and hides their username, as ducking does |
| methods | list 16 of: id text 64, label text 64 |
| error code | its text of section 7 |
| details | 0 nothing; 1 protocol version `u32` and game version text 64; 2 methods; 3 reason text 1,024; 4 pack id text 256. Only those section 7 gives for the code; where it says "if given" or "if known", also 0 |

### Land

The land of a chunk is bytes with their length, compressed with zstd. Unpacked, at most 1 MiB, it is

1. the palette: list 65,536 of looks;
2. for each of the 65,536 places of the chunk the number of its look in the palette, from 0, as a list of `u16`; x first, then z, then the level;
3. the fluid levels: list 65,536 of place `u16` and level 0 to 8, in the order of the places, none twice.

Land that is damaged or not one whole chunk counts as a message that does not decode.

## Open points

- Measured size of a compressed chunk, which sets the limits for land.
- Whether positions need compression for many creatures.
