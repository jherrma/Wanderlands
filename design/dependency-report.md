# Dependency report for `src/`

Measured on `main` at `0cfba17`, 2026-12-10. Nothing here is assumed: every number comes from the script in the appendix, which reads the source files. The proposal that answers this report is [SRC-STRUCTURE.md](SRC-STRUCTURE.md).

## Summary

| Measure | Value |
|---|---|
| Rust files under `src/` | 24 |
| Modules | 24 (two crate roots, `main` and `lib`; 20 modules of the binary; `worldgen` and `worldgen::seed` in the library) |
| `mod` declarations | 22 |
| Dependency edges in shipped code | 35 |
| Further edges that only tests add | 13 |
| All edges | 48 |
| Groups of modules that depend on each other in a circle | 1, with 6 modules: `main`, `crosshair`, `menu`, `player`, `pointing`, `world` |
| Cycles (each closed path counted once) | 9 |
| Cycles that only tests add | 0 |

All nine cycles pass through `main`, the root of the binary. Removing the five edges that point at `main` removes all nine.

## How it was measured

- A module is one `.rs` file. `src/main.rs` is the module `main` and `src/lib.rs` is `lib`.
- An edge from A to B means that A names an item of B: a path that starts with `crate::` or `wanderlands::`, or, in a file that declares modules, a path that starts with the name of one of them (`player::PlayerPlugin` in `main.rs`). Paths in comments and in string literals are not counted.
- A path that names an item of the crate root (`crate::AppState`) is an edge to `main`.
- Code after a file's `#[cfg(test)]` line is test code. An edge is "test only" when no shipped code of that file has it.
- A `mod` line alone is not counted as an edge, because declaring a module does not use it. The cycle count is also given with `mod` lines counted, for comparison.
- Groups are found with Tarjan's algorithm for strongly connected components. Cycles are counted by a depth-first search that lists every closed path once.
- `use super::*` in a test module is a module reading itself and is not an edge. No other `super::` path exists in `src/`.

Limits of the method: it reads text, not the compiler's view. It would miss an item reached through a glob import of another module or through a macro; `src/` has neither today. It was not checked against a compiler tool, because the brief asks for no build.

## Two crates

`src/` holds two crates with the same name. `lib.rs` is the library and holds only `worldgen`. `main.rs` is the binary and holds the other 20 modules as private modules. So the game's rules live in the binary, although `lib.rs` says the library holds "the game's rules and world".

Consequences found in the code:

- 14 of the 20 binary modules start with `#![allow(dead_code)]`, because a private item of a binary that nothing calls yet is a warning, and warnings fail the check.
- The tests in `tests/` cannot call any game rule, because a binary has no public items.
- `sapling` and `plants` reach the seed as `wanderlands::worldgen::WorldSeed`, while every other path starts with `crate::`.
- `scripts/test-web.sh` runs `cargo test ... --bins`, so the 12 tests of `worldgen::seed` do not run in the web version today.

## Cycles

The one group, in shipped code:

```
main -> crosshair -> main
main -> menu -> main
main -> player -> main
main -> pointing -> main
main -> world -> main
main -> player -> world -> main
main -> pointing -> player -> main
main -> pointing -> world -> main
main -> pointing -> player -> world -> main
```

Cause: `main.rs` holds two things. It holds the list of plugins, so it uses seven modules. It also holds `AppState` and `WINDOW_TITLE`, which five of those modules use.

| Edge that closes the cycles | Item |
|---|---|
| `crosshair` to `main` | `AppState` |
| `menu` to `main` | `AppState`, `WINDOW_TITLE` |
| `player` to `main` | `AppState` |
| `pointing` to `main` | `AppState` |
| `world` to `main` | `AppState` |

With `mod` lines counted as edges the group grows by `bed` (its tests use `player`) and the count is 11 cycles. The cause and the cut are the same.

Apart from this group the graph has no cycle. In particular the block modules (`blocks`, `stone`, `wood`, `leaves`, `sapling`, `stairs`, `fence`, `bed`, `bedrock`, `furnace`, `plants`, `workbench`, `block_world`) form no cycle, with or without their tests.

## Most incoming and outgoing edges

Shipped code:

| Module | Incoming | | Module | Outgoing |
|---|---|---|---|---|
| `blocks` | 12 | | `main` | 7 |
| `main` | 5 | | `pointing` | 4 |
| `world` | 3 | | `sapling` | 3 |
| `assets` | 3 | | `player`, `stairs`, `menu`, `world`, `leaves` | 2 each |
| `wood` | 3 | | | |
| `fonts`, `player` | 2 each | | | |

With tests: `blocks` 13 incoming, `assets` 8, `main` 5; `main` 7 outgoing, `sapling` 5, `pointing` 4.

`bedrock` has no edge in shipped code. `lib` has no edge at all.

## What the edges show

1. **`blocks` is a hub because it holds four unrelated things.** Twelve modules import it. Only one of them (`workbench`) imports a block definition. The others import the tool types (`Tool`, `ToolClass`, `Material`), the game mode (`GameMode`) or the id rules (`is_valid_id`, `BASE_NAMESPACE`). `pointing` imports `blocks` only for `GameMode`.
2. **`world` and `block_world` are two worlds.** `world` is the flat test world with its drawing; `player` and `pointing` use it. `block_world` is the real storage; only `sapling` uses it, and `plants` in tests.
3. **`world` mixes data and drawing.** It holds the flat world's data, which `player` needs, and its mesh and plugin, which need `assets` and `AppState`.
4. **Copied constants.** `TICK` (50 ms) is defined in 6 files (`blocks`, `furnace`, `leaves`, `stairs`, `stone`, `wood`) and `player` has `TICKS_PER_SECOND`. `CHUNK_WIDTH` is defined in 3 files (`block_world`, `furnace`, `world`). `"wanderlands:air"` is defined in `block_world` and again in `plants`. Each copy avoids an import today and is a value that can drift.
5. **Kinds depend on kinds through one type.** `leaves`, `sapling` and `stairs` import `wood` for `TreeType`. `stairs` also needs `WoodBlock` and `WoodKind`.
6. **`furnace` holds three things that are not a block:** `ItemStack` (an item stack), `SimulationDistance` (a world setting) and the furnace itself.
7. **Test-only edges point three ways out of the block modules:** to `assets` (does the texture exist), to `worldgen` (a seed for a draw) and to `player` (one bed test walks a body against a bed).

## Open pull requests

These add edges that are not in the table below, because they are not on `main`:

| Pull request | Adds |
|---|---|
| #343 | `block_highlight` to `main` (`AppState`), `player` (`Body`), `world` (`ShownWorld`); `main` to `block_highlight`. This adds cycles of the same kind, through `main`. |
| #345 | `recipes` to `wood` (`TreeType`, `WoodKind`); changes inside the block modules. |
| #346 | changes inside `main` and `player`; no new module. |
| #347 | changes inside `assets`; no new module. |

## The proposal, checked the same way

The edges of today's code were mapped by hand onto the files of the proposal (step 2 of its plan) and run through the same check:

| Graph | Nodes | Edges | Cycles |
|---|---|---|---|
| Proposed files, shipped code | 44 | 81 | 0 |
| Proposed files, with tests | 45 | 114 | 0 |
| Proposed folders, shipped code | 16 | 24 | 0 |
| Proposed folders, with tests | 16 | 29 | 0 |
| Table of allowed dependencies, all 38 areas | 38 | 199 | 0 |

The file count rises because the plan splits files. The edge count rises for two reasons: each copied constant becomes an import (`TICK` adds six edges), and a file that is split needs an edge between its parts. The count that matters for goal 2 is the folder graph: 24 edges between 16 folders, where the busiest folder below the plugin list has 4 outgoing edges (`blocks`, `player`).

Every folder edge of today's code lies inside the table of allowed dependencies, with two exceptions that only tests have. Both are named in SRC-STRUCTURE.md under "Test-only edges".

This mapping is a hand-made table, so it is a check of the design, not of moved code. The proposal asks for a test that repeats the check on the real files after the move.

## All edges

| From | To | Items used by shipped code | Items used only by tests |
|---|---|---|---|
| `bed` | `blocks` | GameMode, Tool | BASE_NAMESPACE, Material, ToolClass, is_valid_id |
| `bed` | `player` | - | Body, MoveInput, tick |
| `bedrock` | `blocks` | - | is_valid_id |
| `block_world` | `blocks` | is_valid_id | - |
| `crosshair` | `fonts` | - | whole_pixel_ui_scale |
| `crosshair` | `main` | AppState | - |
| `fence` | `blocks` | Tool | BASE_NAMESPACE, Material, ToolClass, is_valid_id |
| `fonts` | `assets` | AssetLookup | - |
| `furnace` | `assets` | - | AssetSource, BuiltIn |
| `furnace` | `blocks` | GameMode, Material, Tool, ToolClass | BASE_NAMESPACE, BLOCKS, is_valid_id |
| `furnace` | `stone` | - | STONE_BLOCKS |
| `leaves` | `assets` | - | AssetSource, BuiltIn |
| `leaves` | `blocks` | GameMode, Tool | BASE_NAMESPACE, Material, ToolClass, is_valid_id |
| `leaves` | `wood` | TreeType | - |
| `main` | `assets` | AssetLookupPlugin | - |
| `main` | `crosshair` | CrosshairPlugin | - |
| `main` | `fonts` | InterfaceFontPlugin | - |
| `main` | `menu` | MainMenuPlugin | - |
| `main` | `player` | PlayerPlugin | - |
| `main` | `pointing` | PointingPlugin | - |
| `main` | `world` | FlatWorldPlugin | - |
| `menu` | `fonts` | interface_text | - |
| `menu` | `main` | AppState, WINDOW_TITLE | - |
| `plants` | `block_world` | - | BlockRegistry, BlockWorld |
| `plants` | `blocks` | GameMode, Tool | BASE_NAMESPACE, Material, ToolClass, is_valid_id |
| `plants` | `worldgen` | - | WorldSeed |
| `player` | `main` | AppState | - |
| `player` | `world` | ShownWorld | - |
| `pointing` | `blocks` | GameMode | - |
| `pointing` | `main` | AppState | - |
| `pointing` | `player` | Body, EYE_HEIGHT | - |
| `pointing` | `world` | ShownWorld | - |
| `sapling` | `block_world` | BlockKind, BlockWorld | AIR, AIR_ID, BlockRegistry, HIGHEST_LEVEL, STONE_ID |
| `sapling` | `blocks` | GameMode, Tool | BASE_NAMESPACE, Material, ToolClass, is_valid_id |
| `sapling` | `leaves` | - | ID |
| `sapling` | `wood` | TreeType | - |
| `sapling` | `worldgen` | - | WorldSeed |
| `stairs` | `assets` | - | AssetSource, BuiltIn |
| `stairs` | `blocks` | GameMode, Material, Tool, ToolClass | BASE_NAMESPACE, is_valid_id |
| `stairs` | `wood` | TreeType, WoodBlock, WoodKind | - |
| `stone` | `assets` | - | AssetSource, BuiltIn |
| `stone` | `blocks` | GameMode, Material, Tool, ToolClass | BASE_NAMESPACE, BLOCKS, is_valid_id |
| `wood` | `assets` | - | AssetSource, BuiltIn |
| `wood` | `blocks` | GameMode, Material, Tool, ToolClass | BASE_NAMESPACE, is_valid_id |
| `workbench` | `blocks` | BlockDef, ToolClass | BASE_NAMESPACE, GameMode, Material, Tool, break_time, drops, is_valid_id |
| `world` | `assets` | AssetLookup | - |
| `world` | `main` | AppState | - |
| `worldgen` | `worldgen::seed` | RandomSeedError, SeedStream, WorldSeed | - |

## Appendix: the script

Run as `python3 depgraph.py <repository root>`. It prints the counts, the groups, the cycles and the table above.

```python
#!/usr/bin/env python3
"""Module dependency graph of src/, from the code. Usage: depgraph.py <repo>"""
import re, sys, os, json
from collections import defaultdict
repo = sys.argv[1]; src = os.path.join(repo, "src")
files = {}
for d, _, fs in os.walk(src):
    for f in fs:
        if f.endswith(".rs"):
            p = os.path.join(d, f); rel = os.path.relpath(p, src)
            files[rel] = open(p).read().split("\n")
def modname(rel):
    if rel == "main.rs": return "main"
    if rel == "lib.rs": return "lib"
    m = rel[:-3].replace(os.sep, "::")
    return m[:-5] if m.endswith("::mod") else m
mods = {modname(r): r for r in files}
BIN = {m for m in mods if "::" not in m and m not in ("lib", "worldgen")}  # modules of the binary crate
top = lambda m: m.split("::")[0]
def strip(line):  # drop comments and string literals
    line = re.sub(r'"(\\.|[^"\\])*"', '""', line)
    return line.split("//")[0]
def split_top(s):
    out, depth, cur = [], 0, ""
    for c in s:
        if c == "{": depth += 1
        if c == "}": depth -= 1
        if c == "," and depth == 0: out.append(cur); cur = ""
        else: cur += c
    out.append(cur); return [x.strip() for x in out if x.strip()]
def expand(path):  # "a::{b, c::d}" -> ["a::b", "a::c::d"]
    m = re.match(r"^(.*?)\{(.*)\}$", path, re.S)
    if not m: return [path]
    return [q for part in split_top(m.group(2)) for q in expand(m.group(1) + part)]
edges = defaultdict(lambda: {"prod": set(), "test": set()})   # (src, dst) -> symbols
decl = []
for rel, lines in files.items():
    me = modname(rel)
    test_from = next((i for i, l in enumerate(lines) if l.startswith("#[cfg(test)]")), len(lines))
    text_parts = [("prod", "\n".join(strip(l) for l in lines[:test_from])),
                  ("test", "\n".join(strip(l) for l in lines[test_from:]))]
    for kind, text in text_parts:
        for m in re.finditer(r"^\s*(?:pub\s+)?mod\s+([a-z_0-9]+)\s*;", text, re.M):
            child = m.group(1) if me in ("main", "lib") else me + "::" + m.group(1)
            if child in mods: decl.append((me, child))
        refs = []
        for m in re.finditer(r"\b(crate|wanderlands|super)::((?:[A-Za-z_0-9]+::)*(?:\{[^;]*?\}|[A-Za-z_0-9*]+))", text, re.S):
            for p in expand(m.group(2)): refs.append((m.group(1), p))
        if me in ("main", "lib") or rel.endswith("mod.rs"):  # paths relative to this module
            for m in re.finditer(r"(?<![:\w])([a-z_0-9]+)::((?:[A-Za-z_0-9]+::)*(?:\{[^;]*?\}|[A-Za-z_0-9]+))", text, re.S):
                child = m.group(1) if me in ("main", "lib") else me + "::" + m.group(1)
                if child in mods:
                    for p in expand(m.group(2)): edges[(me, child)][kind].add(p.split("::")[-1])
        for root, p in refs:
            parts = p.split("::")
            if root == "super": continue      # only `use super::*` in test modules: a module reading itself
            # longest module prefix
            dst, k = None, 0
            for i in range(len(parts), 0, -1):
                cand = "::".join(parts[:i])
                if cand in mods: dst, k = cand, i; break
            if dst is None:   # an item of the crate root
                dst = "main" if (root == "crate" and (me in BIN or me == "main")) else "lib"
            sym = "::".join(parts[k:]) or "(module)"
            if dst != me: edges[(me, dst)][kind].add(sym)
json.dump({"mods": mods, "decl": decl,
           "edges": [[a, b, sorted(v["prod"]), sorted(v["test"])] for (a, b), v in sorted(edges.items())]},
          open("graph.json", "w"), indent=1)

def sccs(nodes, es):
    adj = defaultdict(list)
    for a, b in es: adj[a].append(b)
    idx, low, on, st, out, n = {}, {}, set(), [], [], [0]
    def go(v):
        idx[v] = low[v] = n[0]; n[0] += 1; st.append(v); on.add(v)
        for w in adj[v]:
            if w not in idx: go(w); low[v] = min(low[v], low[w])
            elif w in on: low[v] = min(low[v], idx[w])
        if low[v] == idx[v]:
            c = []
            while True:
                w = st.pop(); on.discard(w); c.append(w)
                if w == v: break
            out.append(sorted(c))
    for v in sorted(nodes):
        if v not in idx: go(v)
    return [c for c in out if len(c) > 1 or (c[0], c[0]) in es]
def cycles(nodes, es):   # every elementary cycle, each once (start = smallest node)
    adj = defaultdict(list)
    for a, b in sorted(es): adj[a].append(b)
    found = []
    def dfs(start, v, path):
        for w in adj[v]:
            if w == start: found.append(path[:])
            elif w > start and w not in path: dfs(start, w, path + [w])
    for s in sorted(nodes): dfs(s, s, [s])
    return found
if __name__ == "__main__":
    nodes = set(mods)
    prod = {(a, b) for (a, b), v in edges.items() if v["prod"]}
    test = {(a, b) for (a, b), v in edges.items() if v["test"]}
    print("modules", len(nodes), "| files", len(files))
    print("mod declarations", len(decl))
    print("use edges: production", len(prod), "| test-only", len(test - prod), "| all", len(prod | test))
    for name, es in (("production", prod), ("production+test", prod | test), ("production+test+mod declarations", prod | test | set(decl))):
        print(f"\n[{name}] SCCs:", sccs(nodes, es))
        cs = cycles(nodes, es); print(f"[{name}] elementary cycles: {len(cs)}")
        for c in cs: print("   ", " -> ".join(c + [c[0]]))
    for name, es in (("production", prod), ("production+test", prod | test)):
        fin, fout = defaultdict(int), defaultdict(int)
        for a, b in es: fout[a] += 1; fin[b] += 1
        print(f"\n[{name}] incoming:", sorted(fin.items(), key=lambda x: -x[1])[:8])
        print(f"[{name}] outgoing:", sorted(fout.items(), key=lambda x: -x[1])[:8])
        print(f"[{name}] no edges at all:", sorted(n for n in nodes if not fin[n] and not fout[n]))
    print("\nEDGES")
    for (a, b), v in sorted(edges.items()):
        print(f"| `{a}` | `{b}` | {', '.join(sorted(v['prod'])) or '-'} | {', '.join(sorted(v['test'] - v['prod'])) or '-'} |")
```
