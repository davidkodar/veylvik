# Getting started

A first session with Veylvik: open an example, find your way round Studio, make a title that
draws itself on, add shapes and motion, and export a video. It takes about half an hour; the
sections after it go on to 3D, particles, simulations and your own footage. The
[features](features.md) page lists everything Veylvik does, and the [reference](reference.md)
has the exact behaviour behind each part.

## Install and open an example

Install Veylvik as the [README](../README.md#try-veylvik) describes, then open one of the
example projects in the repository's `examples` folder:

```bash
veylvik open examples/title-draw-on.veylvik
```

or start **Veylvik Studio** from your launcher and choose **File → Open**. Press **Space** to
play. The examples are small enough to read node by node:

| Example | What it shows |
|---|---|
| `title-draw-on.veylvik` | A rectangle's outline drawing itself on, then a title's letters coming into focus one by one |
| `shapes-and-rings.veylvik` | One Shapes node holding a badge, and a turning ring of dots made by repeating one dot |
| `growing-tree.veylvik` | A Growth node growing a glowing tree, generation by generation |
| `along-a-path.veylvik` | A shape travelling a dashed route, a label moving with it as its child, and marks marching along the route |
| `gold-letters.veylvik` | Gold 3D letters dropping into place one by one beside a chrome ball, the camera pushing in with shallow focus |
| `particle-word.veylvik` | A burst of dust gathering into a word, standing formed, then blowing away on the wind |
| `breaking-word.veylvik` | A 3D word breaking into letters and pieces with glowing cut faces, falling onto the floor |
| `cloth.veylvik` | A sheet falling and draping over a ball and a box, and a banner streaming from a pole in gusting wind |

The examples are made by code (`crates/veylvik-presets/src/examples.rs`), so they open in every
later version of Veylvik; a test renders each of them.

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

## A 3D scene

Open `gold-letters.veylvik` and switch to the **3D** page. A 3D scene is made of nodes too, joined
on scene wires instead of picture wires:

- **Words** is an ordinary text node; **Title in 3D** (Add → 3D → **3D text**) extrudes it, with a
  bevel, a gold colour, Metallic 1 and a low Roughness. Its **Letters** settings drop each letter
  in, one after another.
- **Chrome ball** and **Floor** are **3D shapes** (a sphere and a plane laid flat). **Sun** is a
  **Light** that casts shadows, **Studio** an **Environment** that lights and reflects from all
  round.
- **Camera** has two keys on its position, so it pushes in. **Aim at** keeps it pointed at the
  title wherever it moves, and **Focus on** with an **F-stop** of 2.8 keeps the title sharp and the
  ball soft.
- **Scene** (**Merge scenes**) gathers the parts, and **Render scene** turns the scene into a
  picture, which is merged over the background like any other layer.

In the 3D page's viewer, **Navigate** lets you orbit, pan and dolly round the scene without
touching the camera, and **Scene camera** goes back to looking through it. For the final picture,
set Render scene's **Quality** to **Path traced**: true reflections, soft shadows and light
bouncing between objects, at the cost of render time. The **Library** has materials for 3D text
and shapes, and the **Templates** tab has a ready-made gold title.

## Particles

Open `particle-word.veylvik`. **Dust** is a **Particles** node (Add → Generators) with the text node
**Word to form** connected to its **Target**: each particle is given a place on the word and steers
there over the last part of its life. **Release** (at 5 s) lets every particle go at once, and the
**Wind** carries them off. The word itself is never merged into the picture; it only tells the
particles where to go.

**Start from a look**, at the top of the Particles inspector, sets a node up as sparks, embers,
snow, rain, magic dust, confetti, fireworks or a flock, among others. Particles can also be born
from a picture's shape (**Emitter**), from a 3D object's surface (**Emit from**), and lit by a 3D
scene's lights.

## Simulations

Simulations move 3D objects by physics, from their **Start** time on. The same setup always moves
the same way, so scrubbing and rendering agree.

- `breaking-word.veylvik`: **Fracture** cuts the 3D word into letters and then pieces (**Inside
  look** gives the cut faces a glowing colour of their own), and **Rigid bodies** throws them with a
  **Burst** and lets them fall onto **Floor**, connected to its **Colliders** input so they land on
  it. The camera aims at a **Marker**, an empty point in the scene: aimed at the word itself, it
  would follow the middle of the pieces as they scatter.
- `cloth.veylvik`: two **Cloth** nodes. **Sheet cloth** drops a plane onto the ball and box on its
  Colliders input; **Banner cloth** pins a plane's left edge to the pole and blows it with wind and
  gusts.
- **Fluid** (Add → 3D) turns closed solids into liquid that pours, splashes and settles.

The first look at a late frame takes a moment while the simulation works up to it; after that it
is kept. Once a simulation looks right, save the project and press **Bake** in the node's
inspector: the motion is written beside the project and played back from then on, exactly as it
is, in later versions of Veylvik too.

## Your own footage

**File → Import media** adds a video, image sequence or still as a footage node (pasting a copied
file with Ctrl+V works too). From there:

- **Planar tracking** follows a flat surface (a sign, a screen, a wall) so a graphic sits on it:
  see [planar tracking](planar-tracking.md).
- **Solve camera** (beside the viewer) works out how the real camera moved, so 3D objects stay put
  in a moving shot; it adds a ground that catches shadows when it finds one, and offers a test
  cube to check the fit.
- **Select subject** (Tools menu) cuts a person or object out with a local AI model, hair
  included: see [subject segmentation](subject-segmentation.md).
- **Chroma key** (Add → Keying) keys a green or blue screen.

[Video footage](video-footage.md) explains how Veylvik reads colour, HDR and log footage.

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
