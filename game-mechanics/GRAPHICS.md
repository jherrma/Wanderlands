# Graphics and speed

The graphics settings' steps and starting values, the presets and the performance target. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). origin: original.

## Display settings

`specification/MENUS.md` (Settings).

| Setting | Choices | Start for a new player | Status |
|---|---|---|---|
| Window mode | window, borderless full screen | a release build: borderless full screen; a debug build: window | operator |
| Render resolution | 50, 60, 70, 80, 90, 100, 150 and 200 percent | 100 percent | operator |
| Frame rate limit | 30, 60, 90, 120, 144, 240, unlimited | unlimited | operator |
| Vertical sync | on, off | off | operator |

- Frames per second in menus: at most 60. Losing the window's focus sets no limit of its own. Status: operator.

## Presets

Low, Medium, High and Ultra. What each sets is open until the other graphics settings are decided. The pick on the first start: Low on integrated graphics, High with a separate graphics card, never Ultra. Status: operator.

## Performance target

- Weak reference machine: a laptop with an AMD Ryzen 7 2700U and its integrated Radeon Vega graphics, at 1920 by 1080. A faster one, such as an AMD Ryzen 5 5600G, is covered by it. Status: operator.
- With the Low preset: at least 60 frames per second. Status: operator.
- View distance at that frame rate: 169 chunks if possible; 81 chunks is acceptable. Status: operator.
