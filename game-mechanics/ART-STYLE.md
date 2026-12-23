# Art style

Texture sizes, the blocky look of models, and how block textures are drawn and coloured. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Art style

The look of blocks, items and creatures (`specification/ORIGINALITY.md`). Status of every line: reference.

- One block is 16 pixels wide: a texture pixel on a block is 1/16 of a block.
- Every block texture is 16 by 16 pixels per face.
- Every item, status and equipment icon is 64 by 64 pixels.
- Models of blocks, creatures and the player are built from boxes (cubes and other right-angled boxes): the look is blocky.
- The width and height of every creature texture are multiples of 16 pixels.
- Birds (`BIRDS.md`) are drawn with pixels half the size of a block's: a texture pixel on a bird is 1/32 of a block. Status: original.

## Block textures: look

How every block face is drawn. origin: original. Status of every line: operator.

- A face is one flat base colour with a few small marks on it. From a few blocks away it reads as one calm colour; close up, the marks tell the material.
- Each material has three tones: a base, one darker and one lighter tone, each one clear step from the base in the same hue (see Block textures: palette). A face uses no other tones of that material: no in-between tones and no gradients. A face that shows two materials, such as the side of the grass block, uses the tones of both.
- On natural materials (dirt, grass, stone, bark) the base tone covers at least 80 % of a face. Built faces (planks, the end of a log) may show more of their other tones, because there the marks are the structure.
- Marks are small rectangles, 2 to 12 pixels in area: 2 by 2, 2 by 1, 3 by 2, 4 by 2, or a line 1 pixel wide and 3 to 5 long. There are no single stray pixels, no checkerboard or dithering, and no diagonal or curved lines.
- A natural face carries about 8 to 12 marks, the dark ones about twice as many as the light ones. Marks do not touch each other, not even at a corner, and keep at least 2 pixels apart.
- A face has no outline and no frame.
- Light comes from above: where a part is raised or separate (the grass band, each board), its top row has the light tone and the seam under it the dark tone. A texture has no shading of its own from the sides.
- The outer corners of a face are square. An inner shape that stands for something round, such as the heartwood on the end of a log, has each corner cut off by one pixel.
- Every face tiles without a seam: its left and right edges continue each other, and so do its top and bottom edges. A mark that reaches an edge continues on the opposite edge. Marks are spread evenly, with no three in a line, so no stripes appear when the face repeats.
- The direction of the marks tells the material: dirt and stone have squarish marks with no direction; bark has upright lines; the seams of planks are level lines; the top of the grass block has small level light flecks and small square dark tufts.
- **Dirt**: a few dark clods and light crumbs.
- **Grass block**: its top is grass with tufts and flecks; its side is a grass band a few pixels high, with its top row in the light tone and short square drips hanging from it into the dirt below; its bottom is dirt, the same face as the dirt block.
- **Tilled dirt**: level furrows on top. Dry, it is light brown. Wet, it is dark brown. It has no water drops or patches and no gloss. Status: operator.
- **Stone**: fewer and larger marks than dirt, dark and light. That the pattern repeats from block to block may be visible.
- **Log**: the side is bark with upright dark grooves and shorter light ridges; the end is a bark frame around a heartwood square with cut corners, one square growth ring and a small core.
- **Planks**: four narrow boards, each with a light top row and a dark seam under it; some boards have an upright joint, at different places on different boards, so the joints are staggered. Every tree type's planks have this layout.
- **Tree types**: oak, birch, beech and pine each have their own shade of bark, of the end of the log and of planks, and all four keep the same layout of marks.
- An item that is a block, and its icon, use the same tones and the same kind of marks as the block (`specification/INTERFACE.md`, Icons).

## Block textures: palette

The three tones of each material (see Block textures: look). Status: operator. The values are not powers of two, because they are colours.

| Material | Base | Dark | Light |
|---|---|---|---|
| Dirt (also the lower part of the grass block's side, and its bottom) | `#8A5A3A` | `#754A2E` | `#9B6A47` |
| Tilled dirt, dry (status: proposed) | `#A87650` | `#946541` | `#BA8A63` |
| Tilled dirt, wet (status: proposed) | `#5C3A28` | `#4A2D1F` | `#6E4A35` |
| Grass (top of the grass block, band on its side) | `#4FA83E` | `#3F9033` | `#5FBF4A` |
| Stone | `#8D949A` | `#6F767C` | `#A9B0B6` |

Wood. The end of a log has its heartwood in the base tone, its growth ring in the dark tone and its core in the seam colour; its frame is bark. Planks have their seams in the seam colour.

| Tree type | Bark: base, dark, light | Log end: base, ring | Planks: base, light | Seam and core |
|---|---|---|---|---|
| Oak | `#7A5230`, `#6B4428`, `#8E6236` | `#C99A5B`, `#B5864A` | `#C8974F`, `#D6A862` | `#8E6236` |
| Birch | `#DCD7CB`, `#C2BAA5`, `#F0EEE9` | `#E3CC97`, `#D7B66A` | `#E2C88E`, `#EBD9B1` | `#CB9D36` |
| Beech | `#9A9288`, `#857C71`, `#AAA39B` | `#D3A27A`, `#C78854` | `#C98F66`, `#D2A381` | `#9D6137` |
| Pine | `#6E4A32`, `#5E3F2B`, `#7B5338` | `#D8B06A`, `#CE9C44` | `#DDB46E`, `#E5C58E` | `#BC872C` |

Other materials.

| Material | Base | Dark | Light |
|---|---|---|---|
| Oak leaves | `#2F8F3C` | `#287A33` | `#3FA64B` |
| Birch leaves | `#7FB347` | `#6C983C` | `#8EC850` |
| Beech leaves | `#4A7F2C` | `#3F6C25` | `#538E31` |
| Pine needles | `#2B6350` | `#255444` | `#367A63` |
| Sand | `#E2D09A` | `#C0B183` | `#F0E3BA` |
| Gravel | `#93877C` | `#7D7369` | `#A5978B` |
| Bedrock | `#43474C` | `#2F3236` | `#5A5F65` |
| Obsidian | `#2C2340` | `#1E172E` | `#483A68` |
| Snow | `#F1F5F9` | `#DBE5EE` | `#FFFFFF` |
| Cloud | `#FFFFFF` | `#D9D9D9` | `#FFFFFF` |
| Glass | `#C4E2EC` | `#A5CAD8` | `#FFFFFF` |
| Coal in ore | `#2B2F33` | `#1F2225` | `#5A6066` |
| Copper in ore | `#CC7439` | `#AD6330` | `#E48240` |
| Iron in ore | `#DDB594` | `#BC9A7E` | `#F8CBA6` |
| Gold in ore | `#F0C037` | `#CCA32F` | `#FFDE70` |
| Diamond in ore | `#4CCBCB` | `#41ADAD` | `#8DE9E4` |
| Workbench | `#B8853F` | `#9C7136` | `#CE9547` |
| Stick of the torch | `#9A6B3A` | `#835B31` | `#AC7841` |
| Flame | `#FFB52E` | `#E8702A` | `#FFF2B0` |
| Bed cloth | `#E9E6DF` | `#CFC9BE` | `#FAF9F6` |
| Yellow petals | `#F5CB33` | `#DB9A22` | `#FFE26B` |
| Red petals | `#D93A3A` | `#B83131` | `#F34141` |
| Orange petals | `#EE8130` | `#CA6E29` | `#FF8A33` |
| White petals | `#ECEEEA` | `#CBD0C8` | `#FFFFFF` |
| Pink petals | `#EE9ABF` | `#CA83A2` | `#FFA5CD` |
| Blue petals | `#4A6FE0` | `#3450B4` | `#6D8DF0` |
| Potato leaves | `#4C8A3A` | `#417531` | `#559B41` |
| Carrot leaves | `#5FAF3C` | `#519533` | `#6AC443` |
| Young wheat | `#6E9E3C` | `#5E8633` | `#7BB143` |
| Ripe wheat | `#D9B23F` | `#B08A30` | `#F0D06A` |

- For a material not in these tables, the base is a mid tone; the dark tone is the base about 15 % darker and the light tone about 12 % lighter, in the same hue.
