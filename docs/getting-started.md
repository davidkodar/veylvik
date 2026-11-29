# Getting started

A first session with Veylvik: open an example, find your way round Studio, make a title that
draws itself on, add shapes and motion, and export a video. It takes about half an hour. The
[features](features.md) page lists everything Veylvik does, and the [reference](reference.md)
has the exact behaviour behind each part.

## Install and open an example

Install Veylvik as the [README](../README.md#try-veylvik) describes, then open one of the
example projects in the repository's `examples` folder:

```bash
veylvik open examples/title-draw-on.veylvik
```

or start **Veylvik Studio** from your launcher and choose **File → Open**. Press **Space** to
play. The four examples are small enough to read node by node:

| Example | What it shows |
|---|---|
| `title-draw-on.veylvik` | A rectangle's outline drawing itself on, then a title's letters coming into focus one by one |
| `shapes-and-rings.veylvik` | One Shapes node holding a badge, and a turning ring of dots made by repeating one dot |
| `growing-tree.veylvik` | A Growth node growing a glowing tree, generation by generation |
| `along-a-path.veylvik` | A shape travelling a dashed route, a label moving with it as its child, and marks marching along the route |

## Find your way round Studio

- **Pages** across the top: **Compose** to build a picture, **Animate** for keys and timing,
  **3D** for scenes, **Export** to deliver. Ctrl+1 to Ctrl+4 switch between them.
- **Viewer** in the middle shows the composition, or the selected node with **Selected node**
  at the bottom of the inspector. Scroll to zoom, drag to pan, double-click to fit.
- **Nodes** below the viewer: the graph. Every picture is a node; wires carry pictures from
  left to right, and a **Merge** lays its foreground over its background. Tab, or **Add
  node**, finds a node by name.
- **Inspector** on the right: the selected node's settings. Changes are tried out live and
  become one undo step when applied (**Apply**, or they apply after a short pause).
- **Library** on the left: materials, effects and templates; one click applies one to the
  selected node.
- **Ctrl+K** searches every command; **?** lists the keys.

## A title that draws itself on

1. **Add → Text** and type the title in the inspector's **Text** tab.
2. In the **Style** tab, under **Outline**, give it a **Stroke width** and a **Stroke colour**;
   untick **Fill** for outlined letters.
3. In the **Animate** tab choose **Letters** as the text animation. Each letter now starts at
   the **Opacity**, **Moved** offset, **Size**, **Turned** angle and **Blurred** softness you set
   and comes to rest over the **Duration**, one after another by the **Stagger**, in the
   **Order** you choose. **Movement** sets how it eases (**Overshoot** bounces a little).
4. For a frame round it, **Add → Masks and shapes → Rectangle**, untick **Fill**, give it a
   stroke, and key **Trim end** from 0 to 1: with the playhead at the start set it to 0 and
   press the diamond beside it, move on a second, set it to 1 and press the diamond again. The
   outline now draws itself on from its top left corner.
5. Merge the rectangle and the title over a background (**Add → Generators → Solid**).

Rectangles, ellipses, paths, texts and the shapes in a Shapes node all have the same outline
settings: fill, stroke width and colour, caps and corners, dashes (**Dash**, **Gap**, **Dash
offset**) and trim (**Trim start**, **Trim end**, **Trim offset**). Keyed, the dash offset makes
marching ants and the trim draws lines on.

## Shapes, repeats and growth

- **Shapes** (Add → Masks and shapes) holds up to 64 shapes in one node, each with its own
  fill and stroke colours, trim and opacity. **Add rectangle** and **Add ellipse** add one;
  **Edit its points in the viewer** gives a shape handles. An SVG drawing in plain colours
  imports as one Shapes node (**File → Import media**).
- **Repeat** (Add → Transform and distort) lays out copies of its image. **Steps** places each
  copy one step on from the last: a **Turn** of 360 divided by the **Count**, about an
  **Anchor** point, makes a ring. **Along a path** spreads the copies over a Path or Shapes
  node; key **Slide** and they march.
- **Growth** (Add → Masks and shapes) grows branching lines from a root: set the generations,
  branches, spread and taper, and key **Growth** from 0 to 1. Brighter-than-white colours and
  a **Bloom** after it make it glow.

## Moving things

- **Affine transform** moves, turns and scales a layer about its pivot. Connect a Path or
  Shapes node to its **path** input and the layer rides it: key **Along** from 0 to 1, and tick
  **Turn with path** to face the way it goes.
- Connect another Affine transform to its **parent** input and the layer moves with that one,
  its own move first. One parent can carry many layers.
- Any animatable setting takes an expression (the **⋯** button beside it): `100 +
  wiggle(2, 30, 1)` drifts it smoothly round 100, about twice a second, never more than 30
  either way; a different seed gives another drift.
- A layer is cut to the frame before it is moved, so draw what will move inside the frame
  and let the transform carry it out of it, not the other way round.

Keys are set with the diamond beside a setting, or automatically once you turn on **Edit →
Automatic keyframes**. The **Animate** page shows them on the timeline with their curves.

## Export

Open the **Export** page, or press the **Render** button, and choose a delivery card (for
example H.264 for the web, ProRes or DNxHR for an editor, HDR10) or set your own. Exports are always rendered at full
quality, whatever the viewer shows.

A video is encoded in parts of 240 frames. If Veylvik or the machine stops during an export,
start the same export to the same file again: it keeps the finished parts and goes on from
where it stopped. An image sequence goes on in its folder the same way.

## From the command line and assistants

```bash
veylvik render examples/growing-tree.veylvik /tmp/tree.png 72 24          # one frame, at 3 s
veylvik render-video examples/growing-tree.veylvik /tmp/tree.mp4         # the whole video
veylvik render-sequence examples/growing-tree.veylvik /tmp/tree 0 119    # frames 0 to 119
veylvik mcp examples/growing-tree.veylvik                                 # an MCP server for an assistant
```

`veylvik mcp --studio` drives the open Studio live instead. The [reference](reference.md#mcp)
lists the tools.

## Where next

- [Features](features.md): everything Veylvik does, area by area.
- [Reference](reference.md): exact behaviour, limits and formats.
- [Video export](video-export.md), [video footage](video-footage.md), [planar
  tracking](planar-tracking.md), [subject segmentation](subject-segmentation.md).
