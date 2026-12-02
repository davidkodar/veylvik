# Veylvik features

Everything Veylvik can do today, area by area. Veylvik is a native Rust node compositor for Linux that renders on Vulkan through wgpu, with the Studio editor, the `veylvik` command line, a headless MCP server and live MCP control of the open editor. The [reference](reference.md) has the exact behaviour, limits and formats behind each item.

## Node graph editing

- Hide/show the node/animation editor independently of playback and the ruler; reopen from Nodes/Animation or View with its previous height restored.

- Connect nodes by dragging between output and input sockets, in either direction; Escape or dropping on empty space cancels.
- Each accepted rewire is one undo step; invalid connections fail atomically.
- Named inputs are also editable in the inspector.
- Node cards use vector icons, editable name headers, text excerpts and material/finish summaries. Input captions include **Background** and **Foreground** on merges. Captions and summaries hide progressively at smaller zoom levels; full names remain available on hover.
- Category strips remain distinct from selection outlines, and long names truncate within the card.
- **Add node** button, **Add → Search nodes…** or **Tab**: searchable picker over all registered node types, recipes and text outlines (by name or description); Up/Down, Enter to add, Escape cancels.
- New effects connect to the selected node; procedural nodes appear where the picker opened.
- Gradient endpoints and shape defaults follow the composition size.
- **Add** menu submenus: Generators (Solid, Noise, Fractal noise, Gradient, Procedural fire, Dust, Particles, Force, Drips, Smoke, fog and clouds); Masks and shapes (Ellipse, Rectangle, Path mask, Shapes, Growth, Paint, Channel mask, Grow/shrink, Combine masks); Transform and distort (Affine transform, Transform, Repeat, Displace, Lens distortion, Grid warp, Shape warp); Colour and filters (Exposure, Colour correct, LUT, OCIO, Colorize, Blur, Bloom, Light wrap, Zoom blur, Custom shader, OpenFX effect, Match grain, Lens blur); Time and motion (Motion blur, Time remap, Optical flow, Sound); Compositing (Merge, Blend, Fade, Apply mask, Surface blend); 3D (shapes, 3D text, image cards, Own size, models, transforms, Merge scenes, cameras, lights, environments, point clouds, particle copies, camera projection, Gaussian splats, Figure, Marker, Flutter, Fracture, Rigid bodies, Cloth, Fluid, Render scene); Materials and light; Keying; Tracking. Every node type is in exactly one submenu or has its own entry.
- **Add → Image or footage…**, **Add → Text**, **Add → Text outlines…**, **Add → Effect library…**.
- Editable recipes: **Glow effect**, **Outline effect**.
- **Find** / **Ctrl+F**: locate a node by name, operation type or UUID (all words, case-insensitive), Enter selects and previews it.
- Preview any node without changing composition output; **Set as output** / **Set selected node as output**.
- Shift-click to add/remove from selection; Shift-drag empty canvas to box-select; Ctrl+A selects all visible nodes.
- Drag a selection together (including hidden members of collapsed groups) as one undoable layout edit.
- **Duplicate node** (Ctrl+D): copies node with animation and input connections.
- **Duplicate branch** (Ctrl+Shift+D): copies node and all upstream nodes, shared ancestors copied once, groups/animation/asset keys preserved, placed outside existing bounds.
- **Copy selected nodes** (Ctrl+C) to the system clipboard as a versioned selection; **Paste nodes** (Ctrl+V) at the cursor.
- Paste preserves internal wiring, keyframes, text/fonts and complete groups; same-project links reconnect, unavailable/cross-project inputs become **Input: ...** placeholder nodes.
- Copy and paste works across projects; cut is not supported yet.
- Node context menu: preview, rename, bypass (single-input nodes), duplication, group controls, upstream arrangement, placement pinning, output selection, safe deletion.
- Referenced nodes and the output cannot be deleted from the context menu.
- Canvas context menu: **Add node**, arrangement and fit controls.
- Pan by dragging the background, Ctrl+scroll to zoom, **Fit** to see the whole graph.
- **Arrange**: lays out connected branches as one undoable edit, collapsed effects as one stage, unused branches separately; never deletes nodes.
- **Layout**: arrange the selected upstream branch; session-only placement pins.
- **Auto arrange**: session-only mode that adapts spacing and fits the view; dragging a node turns it off.
- Optional node role strips and wires with a role-colour legend; selected connections brighter; unused nodes labelled.
- Node positions saved with the project; each drag is one undo step.

## Preferences and appearance

- **Edit → Preferences** (`Ctrl+,`): Playback, Audio, Appearance, Workspace, Performance, Recovery, Editing, Viewer and timeline, Keyboard and layouts, New projects and System sections, with Apply, Cancel and per-section reset.
- Restart from the playback range’s first frame on Play/Space, or resume from the paused frame. Loop toggle on the timeline; with looping off playback stops on the final frame.
- Dark, Light, Midnight Blue and Evergreen palettes; **Follow system** reads the active Omarchy palette or the desktop portal light/dark preference and updates while running.
- Immediate theme preview with Cancel restoring the saved theme; interface scale from 75% to 200% applies on Apply. Display themes never affect rendered pixels.
- Defaults for automatic node arrangement, animated library hover previews and fast viewer filtering.
- Renderer GPU buffer budget, automatic by default (half the graphics card's memory) or set by hand (restart required, environment override retained); playback store limits (memory, disk, memory left free for other programs); recovery enable/disable and 10–300 second interval.
- **Show video as a player does** (Viewer and timeline): encode the viewer with the Rec.709 video curve instead of sRGB, so imported Rec.709 footage looks as it does in a video player; renders and exports are unchanged.
- Settings persist per user in `$XDG_CONFIG_HOME/veylvik/preferences.json` (normally `~/.config/veylvik/preferences.json`), independently of projects and undo history.

## Viewer

- GPU colour scopes with Klipp-aligned 10-bit traces, scale units, density rendering, low-pass measurement and 75% vectorscope targets: RGB histogram, luma waveform, RGB parade and Cb/Cr vectorscope, individually or in a resizable **Four-up** panel. Double-click to expand/restore, choose live B or captured A, and adjust trace intensity. Display-referred full-range sRGB, with explicit sampling and stale-preview labels.

- **Capture A** retains a completed GPU preview as a session reference; compare with live B using a draggable wipe or side-by-side view, swap sides, replace or clear A. Shared navigation and exposure/alpha controls; comparison is view-only and never affects exports.

- GPU-resident display on the same Vulkan device as the UI; optional disk caching performs pixel transfers.
- Inclusive In/Out playback ranges, I/O shortcuts, range caching, GPU/disk cache indicators and adjustable cache budgets.
- Full/Half/Quarter completed preview sizes reduce retained memory; effects still evaluate at project resolution and exports remain unchanged.
- Scroll to zoom around the pointer, drag to pan; **Fit** or double-click centres the frame; **100%** / **Actual pixels (100%)** maps one image pixel to one physical pixel.
- Displays dimensions and zoom; integer zoom aligns to physical pixels.
- **View exposure** −16 to +16 stops (display only).
- **Alpha** / **Show alpha** view of coverage as greyscale; **Reset view** / **Reset display settings**.
- Transparency over a checkerboard; bilinear filtering in linear premultiplied colour; SDR display transform.
- Previous preview stays visible while rendering, marked when stale.
- Playback plays from pictures kept as the screen shows them: frames are prepared in the background while the editor is idle (shown as a green bar on the timeline), kept in memory and on disk, and found again after an edit that does not change them or in the next session. When a composition is too slow to play live, Play waits until the frames ahead are prepared, saying how long, with **Play now** to play live instead; render errors stop playback.
- **Viewer full screen** (F11): the picture alone, edge to edge.
- **Reflections view** in the 3D toolbar shows which light each part of a 3D surface reflects, in that light's colour.
- On-canvas handles (hidden during playback/stale previews, never exported):
  - Ellipse: centre and X/Y radii.
  - Gradient: start/end handles, radius in radial mode.
  - Affine transform: centre (translate), two axis handles (independent X/Y scale, flip through zero), square handle (rotation).
  - Transform: translation handle.
  - Text: source-coordinate handles, resizable layout box, optional safe-area guides and centre snapping.
  - Path mask: points, Bézier handles, pen, whole-mask transform (see Masks).
  - Planar tracking corners and tracking area; point tracking patch and search box.
- Handle gestures are inspector drafts until Apply; animated parameters get keys at the playhead.
- **View → Render statistics** window.

## Inspector and parameters

- Edits are drafts until **Apply** (Ctrl+Enter, also while editing a field); **Revert** discards; one Apply = one undo step.
- Apply/Revert stay visible above the scrolling inspector.
- Scalar controls: value, previous-key arrow, keyframe diamond, next-key arrow, reset icon, `...` for interpolation and detailed key editing.
- Red diamond removes the key at the playhead; outlined diamond adds one; amber outline marks animated between keys.
- Reset restores the registered default at the playhead, preserving other keys.
- **Pick color** for Solid and Colorize (0–1 range, alpha unchanged); numeric RGB keeps HDR and negative values; opening the picker never rewrites values.
- Image node **Replace source…** keeps identity, connections and position (one undo step).
- Footage inspector shows resolution, duration, frame count, average frame rate, colour assumptions and active decode backend.

## Animation

- Every scalar parameter can be constant or keyframed at exact rational times (`ticks/rate`).
- Interpolation: Linear, Hold (`step`), Ease in/out (`smooth`, cubic smoothstep), Auto smooth (`monotone`, no overshoot), and per-segment Bézier.
- Per-key outgoing segment override: Auto, Smooth, Linear, Hold or Bézier; **Use curve default** removes overrides.
- Curves hold their end values outside the keyed range; 1–4096 keys per curve.
- **Expressions and links**: any scalar can follow a formula instead of keys, such as `sin(time * 4) * 10`, `noise(time * 2) * 0.3` or `[Title].size * 0.5 + 10`, linking to other nodes' parameters by name; loops are refused and results stay within the parameter's range.
- Inspector: **At playhead** edits or inserts a key, preserving interpolation.
- Expanded key list edits exact rational times and values, removes keys, shows a read-only curve preview.
- **Remove key at playhead**; removing the last key keeps its value as a constant.
- **Make constant here** replaces a curve with its value at the playhead.
- Timeline: play/pause, frame-step buttons and Left/Right arrows, scrubbing.
- Timeline **Prev key** / **Next key** and marker strip of the selected node's keys (gold diamonds, red at playhead); Alt+Left/Right.
- **Animation** workspace (beside **Nodes**):
  - **Keyframes** view with parameter lanes; **Curves** view with renderer-identical interpolation.
  - Click, Shift-click and box-select keys across one or more parameters; Shift-click parameters to keep a selection.
  - Drag keys: time and value in Curves, time only in Keyframes or multi-parameter selections; offset snaps to whole frames; Escape cancels.
  - **Copy keys** / Ctrl+C, **Paste at playhead** / Ctrl+V, Delete; collisions are rejected.
  - **Add key**, interpolation selector, **Fit composition**, **Fit keys**; scroll zooms, Shift-scroll pans time.
  - **Bézier** under **Selected outgoing segments** shows yellow tangent handles for acceleration and overshoot.
  - Group operations across up to 64 parameters; clipboard up to 4096 keys; every operation one undo step.
  - Resizable lower workspace.
- MCP: `set_key`, `remove_key`, `set_parameter` with full curves including Bézier segments.

## Masks and vector paths

- **Path mask**: closed vector contours of line, quadratic and cubic Bézier segments; Non-zero or Even-odd fill rule; antialiased white alpha.
- Pen tool in the viewer: click for corners, drag for curves, close on the first point to commit.
- Pen commits as a replacement shape or an additional contour; Escape cancels; Backspace/Ctrl+Z removes the latest unfinished point.
- Edit points and Bézier control handles directly in the viewer with live GPU draft preview.
- Right-click an anchor: insert a point after it (splits the segment without changing the curve), make smooth, make corner, delete (minimum three anchors).
- Precision coordinates, fill rule, segments and contours in the inspector.
- **Transform mask** mode: drag inside bounds to move all contours, corners to scale, sides to stretch, round handle to rotate about the centre.
- **Keep proportions** for corner scaling; Shift snaps rotation to 15 degrees.
- **Animate shape**: keyframe point positions directly; linear interpolation between matching shapes.
- Shape key diamond add/remove, previous/next navigation, keys shown on the timeline.
- Optional onion outlines: previous shape in blue, next in violet.
- Disabling shape animation freezes the current shape (undoable); topology changes and pen redraw are disabled while animated.
- Limits: 4096 commands, ±32768 coordinates, 256 shape keys, 65,536 keyed commands.
- **Ellipse mask**: centre, X/Y radii, radial feather (all animatable).
- **Grow/shrink mask**: signed radius −256 to +256 px (dilate/erode), square neighbourhood.
- **Combine masks** modes: Union, Intersect, Subtract (directional), Exclude overlap; soft-alpha.
- **Channel mask** channels: Luminance (Rec.709), Red, Green, Blue, Alpha.
- **Apply mask**: multiply an image by mask alpha (mask RGB ignored).
- Feathering by following a mask with **Blur**.
- **Place behind object** (text, Surface blend or Planar warp): pick a source layer, outline the foreground object, and Veylvik adds path, grow/shrink, blur, masked foreground and merge in one undoable step.
- Outline inspector for occlusion: edge expansion, softness, **View result**, **Redraw over source**.
- Occlusion outlines can be animated with the path animation tools; no automatic object detection.
- Animate a whole mask with an Affine transform node.

## Motion design

- **Outlines** on Path, Rectangle, Ellipse, Text and every shape in a Shapes node: fill on or off, a stroke of any width in its own colour (brighter than white allowed), flat, round or square caps, sharp, round or cut corners, dashes (dash, gap, keyable offset for marching ants) and trim (start, end, offset; keyed, it draws an outline on at an even speed). Open lines as well as closed outlines; the pen finishes an open line with Enter.
- **Letters** text animation: each character, word or line starts at its own opacity, offset, size, turn and blur and comes to rest, staggered first to last, last to first, middle out, ends in or at random, with an even, settling, smooth or overshooting movement; a blurred letter comes into focus without a step, and an outlined text's strokes fade with it.
- **Shapes** node: up to 64 shapes in one node, each with fill and stroke colours, trim and opacity, laid together in scene-linear light; points edited in the viewer. An SVG drawing in plain colours imports as one Shapes node, and 3D text extrudes it.
- **Path following and parenting**: an Affine transform rides a Path or Shapes node (Along, Turn with path) and moves with a parent transform, through chains of parents.
- **Repeat** in steps (rings, spirals, fans: each copy turned, sized and moved one step on from the last) or along a path (copies spread and marching, turned with it).
- **Growth**: branching lines grown generation by generation from one root (trees, lightning, veins, circuitry), keyed by one Growth setting.
- **wiggle(frequency, amount, seed)** in expressions: a smooth wandering shake for any animatable setting.

## Text and titles

- **Text** node: editable GPU vector text from bundled, embedded or installed fonts; white alpha source for any material or colour.
- A project can name an installed font by family and style instead of embedding it; it is found through Fontconfig by its own names and never stood in for.
- Counting numbers: `{n}` in the text shows a keyable Number with a chosen count of decimals.
- **Edit scene text…** finds titles even under material/effect groups.
- Double-click a title or **Edit text** for an in-viewer editor with caret, selection, clipboard and typing undo.
- Inspector tabs: **Text / Layout / Transform / Style / Animation**; sliders with numeric entry and per-control **Reset**; **Keys** opens animation controls.
- Editable: wording, font, alignment (left/center/right), colour, underline, wrapping, tracking, line spacing.
- Keyframable: size, position, rotation, horizontal/vertical scale.
- Mirror and flip buttons that preserve keys.
- Layout: box width/height, padding, top/middle/bottom alignment, shrink-to-fit, overflow report, **Layout box** in the viewer.
- Transform: nine-point anchor, linked scales, centre-in-frame.
- Language and explicit right-to-left direction (per line); OpenType feature tags in **Font options**.
- Selected character ranges: relative size and font overrides (bundled Sans styles); ranges follow edits.
- Style fills: Colour, Gradient, Material, Image/animation; **Use colour fill** / **Use gradient fill**; **Plain colour** bypasses a material.
- **Add material or effect…**, **Browse effects…**; changing material reuses its node and keeps animation.
- Attached effects can be disabled, reordered, removed and adjusted inline.
- Quick actions: outline, shadow, glow, shine, bevel relief.
- **Fill text with an image or effect**: clip another branch (still, animated procedural or material) to text alpha.
- **Saved text styles** in `$XDG_DATA_HOME/veylvik/title-styles` (typography and procedural fills/effects; image assets rejected).
- Text animation: none, typewriter, rise, scale, spin; by character, word, line or whole title; entrance/exit timing, stagger, easing; renders headless too.
- Font picker: **Bundled**, **System**, **Added** fonts by family, style selector, preview, favourites, recent fonts.
- Bundled fonts: Liberation Sans regular/bold/italic/bold-italic, Hack regular, Inter Light/SemiBold/Black, Bebas Neue, DM Serif Display regular/italic (SIL Open Font License).
- System fonts via Fontconfig in the background; **Refresh fonts**.
- **Add font…** copies TTF/OTF/TTC into `$XDG_DATA_HOME/veylvik/fonts`; collections expose faces.
- **Use file once…** embeds a font in the current project only; selected system/added fonts are embedded (up to 8 MiB).
- Bitmap-only fonts rejected; named variable instances excluded.
- **Text outlines…** / CLI `outline-text` / MCP `outline_text`: convert text to an editable Path mask (alignment, line height, RTL, language, font index).
- Not implemented: mixed-direction paragraphs, automatic font fallback, variable font axes, independently coloured runs.

## Generators

- **Solid**: straight scene-linear RGBA (HDR allowed).
- **Noise**: deterministic cell noise; seed, scale 1–8192 px.
- **Fractal noise**: seed, scale, octaves 1–8, roughness, evolution (keyframe for animation).
- **Gradient**: Linear or Radial; animated start/end coordinates.
- **Ellipse mask**, **Path mask**, **Text** (see above).
- **Procedural fire**, **Smoke, fog and clouds** (see Atmosphere); **Particles** and **Force** (see Particles).
- **Rectangle**: a filled rectangle in any colour, with rounded corners (up to a pill or a circle) and a feathered edge.
- **Image** and **Footage** sources (see Footage).

## Keying

- **Chroma key**: colour-difference key for green, blue or any coloured backdrop; brightness-independent, so unevenly lit, shadowed and HDR parts of a screen key alike.
- **Key colour** with one-click **Green screen** / **Blue screen** presets; the screen need not match exactly.
- **Pick** eyedropper on colour parameters (Key colour, Solid, Colorize): click to sample a 5 × 5 area or drag to average a rectangle, exact scene-linear HDR values read back off the UI thread; samples the node's input, so a chroma key picks the screen, not its result; Esc cancels.
- **Tolerance** (how much of the screen goes) and **Softness** (edge falloff), keyframable.
- Skin, greys and colours without the key's bias stay opaque; near-black pixels are kept.
- **Despill**: limits the key colour in what remains to the average of the other channels, removing fringes and bounce light.
- **Luma key**: **Low**/**High** luminance thresholds with a linear ramp; swap them to key out bright areas (white backdrops); HDR values allowed.
- Chroma key matte controls: Darks, Clip black and Clip white, Shrink, Soften, a **Show** choice (the result or the matte as grey), and optional **Keep** and **Garbage** mask inputs. Without them the plain key is one pass.
- Both keep input alpha and output premultiplied colour; inspect the matte with **Show alpha**; refine with Grow/shrink mask, Blur and Combine masks (garbage mattes).
- **Refine matte**: cuts a subject out with a coarse matte (such as a Subject matte) and snaps the edge to the image: opacity re-estimated near the edge from local subject and background colours, recovering fine detail and correcting soft or misplaced edges; reliability checks keep patterned subjects and background grain clean; the confident interior stays opaque.
- **Decontaminate** in Refine matte: blur-fusion foreground colour estimation removes the old background's colour from semi-transparent edges.
- **Radius**, **Detail** and **Decontaminate**, keyframable; all live on the GPU, so changing them needs no new analysis.
- **Add → Keying** submenu.

## Colour

- **Exposure**: −32 to +32 stops.
- **LUT**: 3D `.cube` LUTs (2–65³, DOMAIN_MIN/MAX, 1D refused) applied in scene-linear light: **Input** and **Output** curve and gamut (Rec.709, sRGB, linear, PQ, HLG, Apple Log, S-Log3, LogC3/4, V-Log; Rec.709, Rec.2020, P3-D65, S-Gamut3(.Cine), ARRI Wide Gamut 3/4, V-Gamut) so camera and creative LUTs both work; trilinear lookup on the GPU; **Mix**; **Choose .cube…**, opened automatically when added.
- **Colour correct**: Temperature, Tint, Lift, Gain, Contrast (around 18 % grey), Gamma, Saturation; fixed order; alpha kept; no clamping; every control keyframable; identity at defaults is skipped.
- **Colorize**: map luminance to Shadows/Highlights (low/high) RGBA colours, HDR or transparent.
- Duotone via the **Duotone Print** starter.
- Viewer colour picker never rewrites HDR values.

## Filters and distortion

- **Blur**: radius 0–256 px with a **Box** or **Gaussian** filter, two-pass GPU.
- **Lens blur**: round out-of-focus bokeh up to 128 px with a highlight boost and threshold; single-pixel lights become solid discs; animate the radius for a rack focus. Connect a depth pass (such as Blender's Depth layer) and set Focus for real depth of field: the focus depth stays sharp, blur grows with distance from it, and sharp foreground does not smear into the blurred background.
- **Multi-layer OpenEXR**: Footage reads any layer of Blender-style multi-layer EXR stills and sequences (Combined, Depth, Normal, light groups and other passes) from a Layer menu; ZIP, PIZ, DWAA and the other common compressions.
- **Transform**: X/Y translation, bilinear.
- **Repeat**: copies of the picture in a grid (up to 32 across and down), in steps round a ring or spiral, or along a drawn path, each optionally fainter (see Motion design).
- **Zoom blur**: streaks out from a centre, as a fast push in.
- **Diffraction spikes**: telescope rays from the brightest light (Hubble's four, JWST's six with a fainter pair), with a colour fringe.
- **Light wrap**: the background's light spills a little over the foreground's edges, so a layer sits in a plate.
- **Affine transform**: X/Y translate, signed X/Y scale (flip), clockwise rotation, pivot.
- **Displace**: map red/green displaces X/Y, animated strength up to ±8192 px, alpha-weighted.
- **Grow/shrink mask**, **Channel mask** as filters on alpha.

## Compositing and blending

- **Merge**: premultiplied foreground over background.
- **Blend** modes: Normal, Add, Multiply, Screen, Overlay, Soft light, Darken, Lighten, Difference; keyframable opacity.
- **Apply mask**.
- **Fade**: **Start**, **End** or **Until the end**, **Fade in**, **Fade out** (linear ramps), keyframable **Opacity**; edited in frames, stored as exact rationals.
- A layer faded fully out is neither rendered nor decoded.
- **Surface blend** (background = clean surface, foreground = layer): Opacity, Surface lighting, Surface texture, Wear / cracks, Dark-recess threshold, Surface distortion, Match softness, Match grain; all keyframable.
- Surface blend starting looks: **Painted**, **Weathered paint**, **Soft print**, **Clean decal**, Neutral.
- **Compare clean surface** (viewer-only); **Blend onto tracked surface** upgrades a simple merge in place.
- **Use as background** / **Use as foreground** for materials, with **Background placement · advanced**.
- All blending in scene-linear Rec.709 premultiplied, no RGB clamping.

## Materials and surfaces

- **Text surface** (`material`) families: gold, silver, aluminium, bronze, phosphor, wood, light oak, dark oak, marble, light brick, red brick, concrete, paper, aged paper, red/brown/tan/dark/black leather, glossy plastic, car paint (metallic flakes under a clear coat), carbon fibre (twill weave), holographic foil, glass, liquid metal, pearl, slate and fabric (28), plus an image texture.
- **Image texture** surface: put any image, logo or footage on a material's optional Texture input to light, bevel and reflect it like a material (footage plays inside text).
- **3D scenes**: 3D text (with bevels), shapes, image cards, glTF models (parts with their colour, texture, metallic and roughness), cameras, sun/spot/point lights with soft shadows, and an HDR or image Environment (lighting, reflections and backdrop), rendered on the GPU (Add > 3D), with any library material as an object's look. Contact occlusion grounds objects; depth of field uses real lens maths with Focus on an object (Focus in the 3D toolbar picks it with a click); motion blur renders several moments across the shutter. Orbit, pan, dolly and walk through a scene in the viewer with camera, light, frame and path guides; frame selection, keep aimed, smoothed walk recording and one-click camera moves (orbit, push in, pull out, crane, fly by); move, rotate and scale handles and aim handles for lights.
- **More in 3D scenes**: ring and other primitive shapes; image cards with a tint and opacity; textures on any shape; **Aim at** turns an object, camera or light towards another thing; **Marker** nodes are empty points to aim and focus at; **Own size** renders a picture at its own size (a huge sky panorama, a small card) wherever an image goes; objects can come and go over time; **Camera orbit** circles a target with its own timing and easing; **Surround lights** add softboxes that light a whole orbit; **Flutter** sends waves through planes, cards and models like a banner in wind; **Fracture** breaks shapes and 3D text into shards or letters and **Rigid bodies** lets them fall, collide, bounce and pile up on a floor and colliders, thrown by a burst if wanted, the same way every time; **Cloth** turns planes and cards into sheets that hang from pinned edges, drape over solids, fold without passing through themselves and stream in gusty wind, and can be baked like rigid bodies; **Fluid** turns solids into liquid, filled with it or pouring it from a spout, that splashes, flows over solids and pools, drawn as a smooth surface in the solid's own look (molten gold, water), and can be baked too; a Render scene can output its depth, for lens blur, particles and fog shaders.
- **Walking figure** (`figure_3d`): a human figure that walks with measured joint curves, planted feet and a natural sway of hips and shoulders, in any direction and at any pace, with a body of real proportions; particles can be born on it to make a body of light.
- **Model animations**: an imported glTF model plays its file's own animations: choose a clip (listed on import with its length), its start, speed and whether it loops; parts move, turn and scale as the file keys their nodes, each with the nodes above it. Skinned characters and shape morphs are not played.
- **Camera projection**: cast footage through a camera onto 3D objects, so a still shot can be moved through; one click from a camera solve.
- **Gaussian splats**: show `.ply` and `.splat` splat captures in a 3D scene.
- **Camera solve**: Layer tools > Solve camera… follows hundreds of features through footage on the GPU and solves the camera's path, rotation and lens, including its barrel or pincushion distortion (tripod pans included), then adds a keyed camera, the CG bent like the lens when it distorts, a levelled shadow-catching ground, the solved points, the footage's grain and the render over the footage, with a verdict (Excellent, Good, Usable, Rough). Also `veylvik solve-camera` and the MCP `solve_camera` tool.
- **Metal that looks like metal by default**: a new Material, the four metal starters and the library's metal looks are lit by strip lights and given a brushed, lightly ridged and worn finish. **Ridges**, **Imperfections** and **Brush angle** are settings on every material, and apply to looks on 3D text and shapes too. Older projects are unchanged.
- **Shine here**: with a light selected, click a surface in the 3D viewer and the light moves to where its reflection shows at that spot, so highlights are placed by pointing at them.
- **Area-light shadows and guides**: area lights cast soft shadows, light surfaces that use a library look, and show their panels in the viewer.
- **Working in a solved shot**: click a solved point to put a shape, 3D text, card or model there; Surface mode turns three or more points into the ground or another shadow catcher, or lays text flat on that floor, table or wall; Match the shot aims a sun from the footage (or Pick light on the light in the frame) and sets the environment's level.
- **Grid warp**: a mesh of 2 to 17 points a side over the image (Add > Transform and distort > Grid warp); drag the points in the viewer and the image under them follows, smoothly in between. Amount keys the warp in and out; changing the number of points keeps the warp so far.
- **Shape warp**: draw a start shape round a feature and an end shape where it should go (Add > Transform and distort > Shape warp); the picture inside follows and the surroundings stretch within Reach. Key Amount from 0 to 1 for a morph.
- **Custom shader**: a node that runs your own WGSL function on every pixel (Add > Colour and filters > Custom shader). Declare controls in comments (`// slider NAME MIN MAX DEFAULT`, `// colour NAME R G B`) and they appear as named, keyable sliders; read the inputs with `image(at)` and `second(at)`. The inspector's editor says whether the code compiles as you type, naming the line, and only runs code that does.
- **Bloom**: bright light spreads as a warm glow with a hot core and a long falloff, with optional horizontal lens streaks; put it after the merge so titles light their background.
- **Realistic metal in 3D**: 3D text and shapes take separate finish settings: Brushed (reflections stretch across the grain), Brush angle, Grain (fine visible streaks), Ridges (shallow undulations that break reflections into bands) and Imperfections (uneven polish and faint wear), and area lights (soft boxes and strip lights) reflect in them as soft bands; one area light can be a whole row of uneven strips (Strips, Variation, Seed). Tight bevels keep clean highlights.
- **Viewer full screen**: F11 (or View > Viewer full screen) shows the viewer alone on the whole screen, without panels or 3D guides; F11 or Escape brings them back. Guides > Hide all hides every 3D guide at once.
- **Gold title scene**: the Gold title (3D) card in Library > Templates (double-click) builds brushed gold 3D lettering under studio strip lights on a dark wall with a warm beam, as ordinary nodes sized to the composition; change the words on its Title node. Also `veylvik demo FILE --gold-title`.
- **Lens distortion**: removes a lens's barrel or pincushion distortion (k1, k2) to straighten footage, or puts it on so 3D and graphics bend like the footage.
- **Match grain**: adds fresh grain like the footage's to a clean layer, by brightness, colour and size; Measure from plate reads it from the footage.
- **Materials over MCP**: agents list every material (families, catalogue looks, your saved ones) and apply them to titles.
- **Contact shadow**: soft occlusion where a title meets the surface behind it, leaning away from its lights.
- **Keyed colours and lights**: animate material colours and every light's colour, intensity, position and rotation, with keys on the timeline.
- **Layered material**: paint over metal (or any two materials) through a mask, with automatic edge wear that chips corners first.
- **PBR maps** on any material: Normal (OpenGL or DirectX, with strength), Roughness and Height maps, for example from ambientCG.
- **Animated material recipes**: Chrome Shine Sweep, Glint Reveal, Heat to Embers, Rust Spreading, Chipping Paint, Paper Burn and Wet to Dry loop over four seconds with their keys exposed as group controls.
- **Material library**: 67 looks in Metal, Glossy, Glass, Neon, Natural and Leather (including clear and frosted glass, frosted acrylic, ice, ruby, sapphire, emerald, diamond, five neon colours, liquid metal and gold, pearl, oil slick, slate, sandstone, denim, linen, red velvet and embossed paper): the 19 family starters plus copper, rose gold, chrome, black chrome, brushed steel, anodised blue/red/purple, holographic foil, gloss red and matte white plastic, blue enamel, black rubber, blue/red/graphite car paint, carbon fibre, black and green marble, walnut, ebony, painted white brick, navy and green leather and kraft paper. Looks are data (family, colours, optics, finish); applying one to styled text brings its whole finish.
- **Colours**: repaint any patterned surface (grain, veins, mortar and bricks, stains, leather, glow) with up to three colours; existing projects keep the original colours.
- **Reflect the shot**: connect the footage as the material's optional Environment so chrome, gold and glossy surfaces reflect the shot (blurred by roughness) and matte ones take its light; **Shot reflection** blends it with the studio (default 0.6).
- **Light rig** node: shared lights (environment, ambient, up to eight area lights) for any number of surfaces through their **Lights** input; **Share these lights** / **Use own lights** in the material inspector; drag its lights in the viewer.
- **Lights that follow a track**: connect a Planar track to a Light rig and tick **Follow the track** on a light; it rides on the tracked object and keeps aiming at the subject.
- **Match the shot**: one click places the key light where the footage's light comes from, in its colour, and sets the environment to the shot's brightness.
- Optional node inputs: hollow sockets in the graph, drag a link off to disconnect, **None** in the inspector port list.
- **Look** slider: one control from polished to matte for every material.
- **Show on my text**: with text selected, every Materials card previews on your own words and font.
- **Save as my material…** stores the whole look under a name; **Library → Materials** has **Favourites** (star any material) and **My materials** with live GPU swatches, rename and delete. Saved materials apply to text, as backgrounds and as foreground layers.
- Text surface controls: scale, bevel, roughness, lighting, grain, emission. **Smooth bevel highlights** is enabled by default, including older material nodes; continuous two-dimensional bevel normals and subpixel shading reduce stepped metallic highlights without altering alpha coverage. Disable it under **Surface response** for legacy shading.
- The viewer antialiases downscaled images in linear premultiplied colour by default. **Fast view** opts into basic bilinear filtering for previews only.
- Gold, Silver, Bronze and Aluminium each offer **Polished**, **Satin**, **Matte** and **Brushed** finishes in the material inspector, collapsed material group, and text **Style → Material** controls. Recipes set roughness, grain and brushing without changing lighting or bevel; manual adjustments show **Custom**. Choosing a recipe replaces roughness/grain keyframes.
- **Directional brushing** works across all four metals and can be switched independently of roughness. Older projects preserve their existing aluminium brushing.
- Shared GPU material lighting: filtered HDR studio environment with strength/rotation, up to eight editable rectangular area lights, and conductor reflectance or dielectric IOR. **Reset studio lighting** adopts the default rig; additional light cards are opt-in.
- **Light guides** appear while Studio lighting is open: select and drag enabled emitters in X/Y, view their projected rectangle and direction line, and hide the overlay with a checkbox. Off-screen lights have edge indicators; guides never enter exports. Depth, size and rotation stay in the inspector.
- **Shadow** offers manual offsets or **Follow scene lighting**, reading the nearest material on its Lighting branch. Choose one or all enabled area lights, receiving-plane distance, softness and strength. Text Style exposes this checkbox directly on the attached shadow entry. Original offset/blur shadows offer **Enable light-following shadow**, an undoable upgrade that keeps downstream wiring. Existing groups are unchanged until upgraded. Environment highlights alone do not cast shadows.
- Material library spheres and composition surfaces share the shader. Flat text faces reflect differently from curved spheres; bevel, roughness and lighting angle affect the result.
- **Tarnish and dirt** (`patina`): tarnish, verdigris or rust; amount, dirt, scale, wear, scratches, seed.
- **Glass surface**: clear or frosted; bevel, refraction, roughness, IOR, transmission, tint, dispersion; separate background input. Frosting is a smooth gaussian blur of the background (reach = roughness, up to 256 px), grain-free at any strength.
- **Surface reflection**: metal or glass; bevel, curvature, roughness, strength, rotation, scale, X/Y offset; separate reflection input (any image or animated branch).
- **Sun glints**: seed, size, intensity, threshold, evolution, density, angle.
- **Metallic shine**: alpha-preserving specular sweep; X/Y, width, angle, intensity.
- Image-based 2.5D shading, not ray tracing or 3D meshes.

## Atmosphere, fire and particles

- **Smoke, fog and clouds** styles: smoke, soot, fog, drifting fog, clouds; seed, position, size, evolution, density, detail, lighting.
- **Procedural fire**: seed, position, width/height, evolution, intensity, turbulence; transparent background; repeats every four units.
- Particle starters (Dust Motes, Fireflies, Embers, Snowfall, Starfield): 18 editable particles each from ellipse/animation/colour/blend nodes, staggered four-second lifetimes, seekable; controls for colour, glow, amount. For real particle systems, see Particles.

## Particles

- **Particles** (Add > Generators): up to two million on the GPU, born in a box, from a point, on any text, shape or footage (Emitter, with Inherit giving them its colours), on the surface of a 3D object or imported model (**Emit from**), and moved by launch speed, gravity, wind and swirling turbulence. Every frame is worked out from its time alone, so scrubbing and out-of-order renders match.
- **Targets**: connect Target and they fly onto that image and assemble it, or **Gather on** a 3D object's surface; **Hold** keeps them in place once they arrive, and **Release at** lets every one go together, carried off by the wind.
- **Looks**: dots, streaks, trails along the path they took, lines between near neighbours, sprites or a sheet of sprite cells (random, in sequence or looping), and 3D objects copied onto each particle (Particle instances). Size, opacity, speed and colour can follow curves over each particle's life; colour variation gives each its own hue; **Coolest/Hottest** colour each as a star of its temperature (blackbody) and **Brightness spread** makes most faint and a few far brighter; **Clump** draws several grains round each particle for dense bodies of ten million or more; **Light limit** rolls dense glowing light off instead of adding up to white.
- **Forces**: painted force fields, a pull point with vortex, an obstacle matte to bounce off, the solids of a 3D scene to collide with, and up to eight separate **Force** nodes (attract, vortex, wind, turbulence, drag) with their own places, reaches and keys.
- **Bursts**: particles burst into more where they end or where they hit something, for fireworks and sparks.
- **In 3D**: particles have depth, are filmed by the scene's camera (parallax with a solved camera), hidden behind 3D objects, blurred by the camera's lens (round **Bokeh** discs if you like), streaked by its shutter, and can stay points like stars or be **With the camera** like lens dust. **Lit** particles take light and shadow from the scene's lights and solids; **Sparkle** gives each grain a turning facet that flashes in the light (**Sparkle spread**, **Glint white**); **Shading** lights grains as the surface they were born on; **Ribbon shading** lights a stream as the sheet it flows in; **Self shadow** lets grains shade one another, and **Shaded by** lets another system's grains shade them too.
- **Flocks** steer by their neighbours (cohesion, separation, alignment), are simulated and kept once a second, can be born on an image's shape, and can be baked to a file so an approved flock never changes.
- **Start from a look**: Sparks, Embers, Snow, Rain, Confetti, Magic dust, Whirlpool, Disintegrate, Assemble, Fireworks, Network and Murmuration.

## Starter effects library (83 effects)

Opened with **Add → Effect library…**; searchable by name, description or category, with category counts. Cards play short examples; **Before / After**, pause and scrubbing; **Try example**; **Apply to my composition** with named input binding; **Connect into selected layer** option. Sizing: **Fit composition** (default), **Fill composition**, **Authored pixels**.

### Light (16)
- **Halation**, **Chromatic Fringe**, **Lens Flare** (can be hidden by a picture, or follow an object in a 3D scene), **Deep Sky**, **Distant Galaxy**, **Distant Sun**.
- **Sun Glints**: tiny animated sun-mirror flashes on bright polished details.
- **Metallic Shine**: crisp diagonal reflection sweep over isolated text or logos.
- **Prismatic Glow**: cyan and rose light spill with a subtle chromatic offset.
- **Neon Outline**: luminance edges become luminous cyan contours with a halo.
- **Soft Bloom**: broad luminous bloom around bright details.
- **Anamorphic Streaks**: long horizontal light streaks from bright details.
- **Dream Focus**: soft screened diffusion retaining original detail.
- **Light Sweep**: moving shaft of light in a four-second loop.
- **Soft Vignette**: feathered elliptical shading toward the centre.
- **Spotlight**: soft pool of light travelling around the composition.

### Surface (18)
- Recipes: **Weathered Bronze**, **Brushed Light Sweep**, **Sky-lit Gold** (see Curated material recipes) and the animated **Chrome Shine Sweep**, **Glint Reveal**, **Heat to Embers**, **Rust Spreading**, **Chipping Paint**, **Paper Burn** and **Wet to Dry**.
- **Paint on Surface**: blend a layer into a real surface with lighting, texture, wear, distortion and grain.
- **Edge Engrave**: directional luminance edges etched into a dark cyan drawing.
- **Duotone Print**: luminance mapped to an ink-and-paper palette with adjustable mix.
- **Silver Relief**: directional edge contrast as metallic relief.
- **Ink Bleed**: luminance spreads into a soft ink silhouette.
- **Film Grain**: fine animated procedural grain.
- **Scanlines**: fine horizontal lines for a screen texture.
- **Hologram**: cyan remapping, scanning lines and a drifting ghost image.

### Distortion (5)
- **Liquid Shimmer**: animated flowing distortion (four-second loop, protected edges).
- **Frosted Glass**: fine refraction and diffusion like textured glass.
- **Heat Haze**: tall flowing refraction with protected edges.
- **Gravitational Lens**: a black hole bending the picture behind it into an Einstein ring, with a shadow and an optional accretion disk arched over and under it.
- **Underwater**: slow broad refraction and blue-green tint.
- **Glitch Slices**: horizontal slices shifting sideways in a repeatable glitch.

### Motion (7)
- **Dissolve to Dust**: the picture breaks into grains of its own colours that the wind carries off.
- **Television Switch-off**: an old set switching off, with its sound.
- **Shutter Motion Blur**: branch-local fractional-time exposure, separate preview/final quality.
- **Smooth Slow Motion**: GPU optical-flow retiming with source cadence, confidence diagnostics and conservative fallback.
- **Chromatic Echo**: opposing cyan and rose echoes drift around the source.
- **Radial Echo**: expanding copies form a graphic tunnel.
- **Orbit Echo**: two tinted ghost images orbit the source.

### Particles (5)
- **Dust Motes**: soft floating dust with staggered fades.
- **Fireflies**: warm glowing points wandering and pulsing.
- **Embers**: orange sparks rising and fading.
- **Snowfall**: layered white flakes falling and drifting.
- **Starfield**: twinkling points in a looping star flight.

### Materials (26)
- **Condensation**, **Wet Ink Drips**, **Clear Water Drips**.
- **Polished Gold**, **Polished Silver**, **Brushed Aluminium**, **Aged Bronze**, **Phosphor** (emissive, with bloom), **Carved Wood**.
- **Light Oak**, **Dark Oak**, **White Marble**, **Light Brick**, **Red Brick**, **Rough Concrete**, **Clean Paper**, **Weathered Paper**.
- **Red Leather**, **Brown Leather**, **Tan Leather**, **Dark Leather**, **Black Leather**.
- **Surface Reflection**: reflect clouds, another object or an image in metal.
- **Clear Glass Material**: bevelled glass with refraction, dispersion and a reflection input.
- **Frosted Glass Material**: diffused glass with softened background and reflected light.
- **Metal Patina**: uneven tarnish, dirt, scratches; verdigris or rust variants inside.

### Atmosphere (5)
- **Light Smoke**, **Dense Dark Smoke**, **Fog Layer**, **Drifting Fog**, **Clouds**.

### Example scenes (Try example)
- Every starter opens a complete editable eight-second template, also listed by name in Library > Templates: each with its own headline and small line between rules, type, palette, backdrop and entrance (rise, focus, scatter, drop, slide, unfold, type, wipe, swing or drift), arriving, holding and leaving so it loops.
- Examples: **Hyperion** (Anamorphic Streaks), **Afterglow** (Soft Bloom), **Neon Nights** (Neon Outline), **Legacy** (Metallic Shine), **Inferno** (Embers, gold type, fire, floor reflection), **Toxic** (Fireflies), **Eroded** (Dust Motes), **Whiteout** (Snowfall), **Supernova** (Starfield), **Memories** (Dissolve to Dust).
- Detailed examples render at 1920 × 1080; untouched examples do not mark the project modified.

## Effect groups and presets (.veyfx)

- **Group…** / **Edit → Create effect group…** collapses nodes feeding the selected output; uncheck sources to expose them as inputs.
- **Edit effect…**: rename, expose scalar/colour/seed parameters, name controls and inputs, capture defaults, optional scalar ranges.
- Collapsed group inspector edits exposed controls (drafts, keyframes, colours); **Reset to default**; **Show in animation**.
- **Open group / Close group**, **Duplicate effect** (Ctrl+D), **Ungroup** (pixels unchanged).
- Groups have one output, cannot overlap or nest; add no render passes.
- **Save to library** captures values, animation, defaults and wiring into `$XDG_DATA_HOME/veylvik/effects`.
- **Export preset…** writes a portable `.veyfx`; **Import preset…** validates and copies one into the library.
- Presets include procedural nodes and text outlines; image files must be named inputs (not bundled).
- Limits: 16 MiB per preset; library scans 256 files / 64 MiB; invalid entries reported.
- MCP `get_preset` (starter ID or group UUID) and `insert_preset` (input bindings, `sizing` fit/fill/original, position, dry run).
- MCP `apply` group commands: `put_group`, `ungroup`, `set_control`, `connect_group`.

## Footage and media

- **File → Import media…**: MP4, MOV, M4V, MKV, WebM, AVI, MPEG video (FFmpeg required), PNG, JPEG, TIFF, WebP, OpenEXR; first video stream imported. An SVG drawing comes in as editable vector shapes (with its gradients and clips), ready to extrude as a 3D logo; an audio file as a **Sound** node.
- **Sound** node: a sound file on the timeline with its own timing and gain, heard in playback and in exports; effects can bring their own sounds (up to eight).
- **File → Import numbered sequence…**: pick the first PNG/EXR frame; consecutive frames discovered; `.veyseq` manifest written beside it.
- Import also accepts `.veyseq` files and completed Veylvik `sequence.json` exports.
- **File → New from media…**: composition matched to source size and (for video/sequences) frame rate and duration.
- First mismatched import into an empty composition offers **Match composition** (optional frame rate and duration) or **Keep settings**.
- **Match composition to this media…** in the inspector or context menu, with optional proportional scaling of scene controls.
- **Footage** node timing: **Timeline start**, **Source in**, **Use source end** / exclusive **Source out**; frame fields with reset buttons.
- Placement modes: **Fit**, **Fill**, **Original size**, **Stretch**, **Native pixels (top-left)** (legacy).
- Transparent before start and after trimmed end; multiple Footage nodes can share a source with independent timing.
- Replacing a still with a video promotes it to Footage.
- Hardware decoding: NVIDIA NVDEC, then Intel/AMD VA-API, then software; each candidate is test-decoded; fallback reported in the inspector.
- Hardware failure during playback retries the frame through software.
- NVIDIA direct CUDA-to-Vulkan GPU copy (matching device UUIDs); otherwise host-staged planes.
- Supports NV12 and 10-bit P010 4:2:0 on the hardware path.
- Vulkan does chroma reconstruction, range/matrix conversion, rotation, transfer decoding and primaries conversion.
- **Input colour** on Footage: **Auto (from file)** or an explicit curve (Rec.709, sRGB, linear, PQ, HLG, **Apple Log**, **Sony S-Log3**, **ARRI LogC3**, **ARRI LogC4**, **Panasonic V-Log**) and gamut (Rec.709, Rec.2020, P3-D65, S-Gamut3, S-Gamut3.Cine, ARRI Wide Gamut 3/4, V-Gamut); choosing a camera curve picks its usual gamut; 18% grey decodes to 0.18; below-black sensor noise maps to zero instead of tinting dark scenes.
- Colour: explicit conversion to scene-linear Rec.709; SDR, PQ and HLG transfer (PQ at 100-nit reference, no tone mapping; HLG as scene light with reference white matched to PQ's at 2.03, so iPhone HDR imports directly); incomplete tags reported; documented defaults for untagged sources.
- Variable frame rate and reordered frames handled via packet timestamps.
- Rejected with explicit errors: alpha WebM, constant-luminance BT.2020, unsupported primaries, anamorphic, interlaced.
- Decode at placed size (never larger than source), area-averaged in linear light; 256 MiB per-frame decode budget.
- Footage outside its range, or behind a zero-opacity Blend/Surface blend or a fully faded Fade, is not decoded.
- Sequences: lazy bounded loading, same-size frames, missing/changed frames reported as errors, endpoints held outside range; max 10,000 frames.
- PNG input: 8/16-bit RGB, RGBA, greyscale, palettes; sRGB or untagged; 64 MiB file / 128 MiB decoded limits.
- OpenEXR input: single-part scanline RGBA half/float, Raw/RLE/ZIP1/ZIP16, Rec.709/D65.
- **Reload source images** (Ctrl+R) in the background; failures retain previous inputs.
- **Playback sound**: footage audio is mixed like export and plays with the playhead; choose the output device and volume in Preferences → Audio, which also shows the device in use.

## Point tracking

- **Track motion…** in the source inspector; click a feature in the viewer (gold patch box, blue search box).
- **Track forward** / **Track backward** to an end frame; adjustable search radius.
- Works on image sequences, footage or any animated node output.
- Review the path; choose a target (text, mask or layer) and optional X/Y offsets.
- **Apply tracked movement** inserts a translation node with editable position keys (one undo step).
- **Update target's position keys** replaces keys in the retracked interval only.
- Cancellation keeps accepted samples; at least two samples needed.
- Translation only, integer-pixel precision, fixed reference patch; GPU matching.
- Starting point-tracking analysis is Studio-only.

## Planar tracking

- **Track surface** in the inspector (also from Planar track / Planar warp palette entries).
- Drag four viewer corners around a rigid textured surface on a reference frame.
- End frame or **To start** (backward); **Both directions** tracks from a mid-shot reference to both ends.
- **Tracking settings**: feature radius, search radius, match tolerance, grid 8–16 cells per side (64–256 features).
- **Motion** models: **Automatic** (default), **Position**, **Position, rotation, scale**, **Affine (shear)**, **Perspective**.
- **Refine with area alignment** (default on): GPU photometric alignment with gain/offset.
- **Occlusion matte**: any mask node (e.g. animated pen outline) excludes foreground objects.
- **Re-anchor when matches thin out** (default on; below 24 matches, one retry).
- **Separate tracking area** (amber) distinct from pinned corners (cyan); area can follow the screen for floors/roads/sand.
- Camera-plane clipping: tracking continues as the surface passes beside/behind the camera; warps clip at the camera plane.
- Live viewer follow; green circles (inliers), coral crosses (rejected); feature count and reprojection error; **Show feature matches**.
- Timeline quality strip: green, amber, red (lost), grey (no sample).
- **Save reusable track** (Planar track node) or **Create tracked layer**.
- **Correct corners / retrack section**, **Cancel correction**, **Update reusable track** (replaces only analysed frames).
- **Planar warp** modes: **Follow surface**, **Fit image to surface**, **Stabilize surface**; any number of warps per track.
- **Match surface appearance** creates a Surface blend with a starting look.
- Up to three GPU pyramid levels plus full-resolution refinement; up to 4096 frames.
- Headless: CLI `track` and MCP `track_surface` with motion, refine, back_to, occlusion, region, area_follows, radii, tolerance, reanchor.
- Live: `track_surface` drives the open Studio's Track surface window; progress and the result are reported by `inspect` (`job`).

## Subject segmentation

Details: [Subject segmentation](subject-segmentation.md).

- **Fine edges** (ViTMatte Fine, when installed): matting at full size in tiles for curls and single strands; **Steady** smooths mattes over time so edges do not flicker.
- Three trackers: **EdgeTAM** (fastest, default), **SAM 2.1 Base+** and **SAM 2.1 Large** (more precise and consistent over time), chosen per selection in Studio or with `--model`.
- **Select subject…** (Inspector or **Tools**): left-click the subject in the viewer, right-click or Alt-click to exclude; instant blue mask preview per click; **Undo point**, **Clear**.
- **Track subject** with progress and **Stop** (keeps tracked frames); optional **Also track back to the start**; one undo step adds Subject matte and Subject cutout.
- **Hair and soft edges** (with the ViTMatte model, default on when installed; `--no-matting` in the CLI): matting of an uncertain band around the tracked outline at native resolution, recovering hair shape, flyaway strands and soft contours; outside the band the matte stays as tracked; about 55 ms per frame for a full-length person at 1080 × 1920.
- **Detail pass for small parts** (default on, `--no-detail` in the CLI): a second, zoomed tracking pass around the subject at one constant scale, about 2.5 times the detail on a full-length portrait shot; completes feet, toes and fingers; skipped automatically when the subject fills the frame.
- One-click results: **Keep subject**, **Replace background** (new background colour, rewirable), **Put layers behind** (a title between shot and subject).
- **Tools → AI models…**: every local model with size, licence and status; one-click **Install** with progress and **Cancel**, **Uninstall**, **Enabled**; info button with hover summary and click-through pros, cons, speed, graphics memory and model page.
- Click-prompted subject mattes from a local AI model (EdgeTAM, Apache-2.0), tracked through the shot; about 30 ms per frame on an RTX 4080.
- Points that mark or exclude areas (1–32); forward, backward or both directions from the prompted frame; up to 4096 frames.
- Analyses the rendered source node at composition size, so placement, trims and timing are included.
- Writes a 16-bit matte sequence (`.veyseq`) beside the project and adds a **Subject matte** Footage node and a ready **Subject cutout** (Refine matte) wired to the source.
- Smooth edges: model logits are resampled before the sigmoid, never upsampled as a binary mask.
- Model manager: explicit install with pinned revision, size and SHA-256; uninstall; enable and disable; each model lists its uses, pros, cons, speed, memory and licence.
- Runs in an isolated worker process on CUDA, with no silent CPU fallback.
- Headless: CLI `segment` and MCP `segment_subject` with points, frame range, back_to, model, detail and matting.
- Live: `segment_subject` drives the open Studio's Select subject window, reported by `inspect` (`job`).

## OpenFX plugins

- **OpenFX effect** node (Add > Colour and filters): runs an OpenFX image-effect plugin (`.ofx.bundle`) found in `OFX_PLUGIN_PATH`, `/usr/OFX/Plugins` or `/usr/local/OFX/Plugins`, chosen from a searchable list by group.
- Its settings appear in the inspector with keys, curve settings drawn as editable curves, and its inputs named by the plugin's own clips.
- Plugins that read other frames (frame holds, time offsets, retimes, time blur) are given those frames.
- Plugins run in a separate helper process, with frames shared in memory: a crash or hang fails one render, not the editor.
- Not yet: on-screen handles for plugins, and their keys on the timeline.

## Nuke scripts

- **File → Import Nuke script…** (or `veylvik import-nuke`): rebuilds a `.nk` script as a new composition: Read, Constant, Merge, Grade, ColorCorrect, Transform, Blur, Text, Write and Dot nodes, with their animation curves as keys, and a list of anything that did not come over (expressions keep their defaults with a note).

## Matching a look

- **Tools → Compare look…** (and MCP `compare_look`): measures the picture in the viewer against a reference picture or a moment of a video, region by region: distinct grains per area, how much they stand out, their size, fine detail, streaks (how much the detail runs one way, and which way), brightness, how much is lit, the background's level, and colour as shares of hue bands; with moving media also how it shimmers. Each region gets plain advice on what to change.
- `measure` reads numbers back from a rendered frame (brightness percentiles, peak, coverage, where a picture lands), and `sample` reads a setting's values over a range of frames.

## Export

- **Export current preview…** (Ctrl+E): PNG (SDR sRGB, straight alpha) or OpenEXR (32-bit float RGBA, linear Rec.709, premultiplied, ZIP16).
- EXR keeps HDR, negatives and emission at zero alpha.
- **Export image sequence…** (Ctrl+Shift+E): inclusive frame range, new folder, PNG or EXR, background progress, **Cancel export**.
- Sequences: `frame-000000.png|exr`, `sequence.json` manifest with timing, region, format, colour space, alpha and status (`rendering`/`complete`/`cancelled`); 1–10,000 frames; negative frame indices allowed.
- **Export video…**: MP4 with H.264 or HEVC 10-bit, SDR Rec.709; or ProRes 422 HQ, or ProRes 4444 with straight alpha, in a `.mov` for titles and overlays; a start timecode can be written into the file.
- Size presets or even custom dimensions (2–8192), fitted and centred with a background colour; custom frame rate and range; up to 10,000 frames.
- Quality: draft, high (default), master.
- Encoders: NVIDIA NVENC first, then Intel/AMD VA-API; software only with **Allow software encoding if hardware is unavailable**.
- NVIDIA direct Vulkan-to-CUDA-to-NVENC GPU path; RAM-staged fallback reported; experimental DMA-BUF path for AMD/Intel (unverified).
- Audio: AAC 48 kHz stereo 192 kbit/s; sound of every Footage node feeding the output, at timeline position and trims.
- **Include footage audio** toggle; **Music** file with level −60 to +12 dB.
- Cancel discards the partial file; an existing file is replaced only when you confirm it in the save window; published atomically.
- **Picks up after a crash**: a video is encoded in parts of 240 frames beside the output and joined at the end; exporting the same thing again keeps the finished parts and goes on from the first missing one. An image sequence cut short goes on in its folder the same way.
- Crop (`--crop` / `region`) and preview-node (`--node`) rendering in CLI/MCP.

## Project safety

- Atomic saves that detect changed or deleted files on disk before replacing.
- Save/export refuse to overwrite input images.
- Undo/redo: 64 snapshots, 128 MiB; every transaction atomic.
- Recovery dialog offers **Discard** for a stale copy or confirmed **Discard all**; active editor sessions and saved projects are protected.
- Crash recovery copies of applied edits at the configured interval (ten seconds by default) in `$XDG_STATE_HOME/veylvik/recovery`; **File → Recover unsaved work…**.
- Unsaved-changes prompts on close, open and new.
- Missing media: projects still open, unavailable sources marked in the menu bar and inspector, repair via Replace source / Reload.
- **Project files:** collect images, video, sequences, LUTs and lossless resolved OCIO conversions with relative paths, streamed copying, cancellation and SHA-256 verification. Fonts and tracking data travel in the project. Folder search / Locate proposes relinks; unique collected-content matches preselect, ambiguous and name-only matches require a choice. Batch relink is one undoable transaction.
- 16 MiB document size limit.
- **File → New composition…** (Ctrl+N): pick a format card (HD, 4K UHD, Vertical, Square, HD 720, 2K and 4K cinema, Vertical 4K), a frame rate (23.976 to 60) and a length (5 s to 2 min); **Custom** in each row reveals the manual fields (any size, an exact frame-rate fraction, seconds or frames). The length is kept in seconds when the frame rate changes.
- **Start screen**: opening Veylvik without a file shows new compositions in one click (HD, 4K UHD, Vertical, Square, Custom, or from a video or image), the projects opened lately with a picture of each, and templates. **File → Start screen** brings it back.
- **Timecode**: the current position, the composition's length, the playback range and the ruler read as hours:minutes:seconds:frames; type a timecode (`5:12` is five seconds and twelve frames) or a frame number, and drag to scrub. 29.97 and 59.94 use drop-frame counting. The **Timecode** button in the transport switches to frame numbers and back.
- **Paste or drop files**: copy files in a file manager and press Ctrl+V in Veylvik, or drop them on the window, and a project opens, or videos, PNG and EXR images and image sequences are added to the composition (on the start screen, a composition is started from the file). Dropping needs a desktop that delivers drops to the window, which Wayland sessions do not yet; pasting works everywhere.
- **Viewer aids**: look at the colour, one channel (red, green, blue), the luminance or the alpha; **Overlays** draws safe areas, the centre, thirds, a pixel grid and rulers, and shows the position and scene-linear colour of the pixel under the pointer. None of it is part of the picture or an export.
- **Timeline**: **markers** (press M; named flags on the ruler that save with the project, comma and period step between them), the composition's **sound as a waveform** under the ruler, and **layer bars** for footage clips and fades that slide when dragged and trim when an end is dragged.
- **Graph reading aids**: a **colour tag** and a **note** on any node, **backdrops** (a named, coloured frame that stays around its nodes however the graph is arranged; click its name to select them), an **overview map** in the corner when the graph is larger than its panel, and optional **thumbnails** of each node's output on its tile (Nodes > More > Thumbnails on nodes).
- **Commands and shortcuts**: **Ctrl+K** finds any command by name and runs it; **Help > Keyboard shortcuts** lists every command and lets you change its key (click the key, press the new one), with reset per command and for all.
- **Automatic keyframes on or off** (Edit menu, off by default): when off, changing an animated setting where it has no key is a try-out that is shown but not kept until you choose **Add keyframe**; moving on drops it. When on, such a change adds a keyframe and the status line says so.
- **Undo history and messages**: Edit > Undo history lists every step by name and goes to any of them with a click; the status line keeps what it showed, errors marked, in a Messages window (click the status line).
- **Inspector tools**: copy one node's settings and paste them onto the selected nodes (Alt+C, Alt+V); with several nodes selected, a change in the inspector also applies to the others of the same kind; a filter field shows only the sliders you name.
- **Layouts and a second viewer**: View > Layout switches between Standard, Wide viewer, Viewer only and Graph (Alt+1 to Alt+4) and saves your own arrangements by name; **Viewer in its own window** shows the picture in a second window for another screen; Ctrl+Plus and Ctrl+Minus scale the interface.
- Dialogs open centred on the window and can be dragged.
- **Pages** in the top bar arrange the window for one job: **Compose** (the full editor), **Animate** (timeline and curves with room, the library kept on the left), **3D** (the viewer large; the left panel switches between the scene's objects, cameras and lights, to select, and the library) and **Export** (the picture with the list of exports beside it, an Export button and This frame). Entering Export opens the export dialog: keep the default or pick a delivery, open **More settings** in the same dialog for size, frame rate, range and sound, press **Export**, choose where to save, and it renders. The page lists what is rendering, waiting and done. Saving a video over an existing file replaces it when you confirm in the save window. Ctrl+1 to Ctrl+4 switch; returning to Compose restores its editor. The File menu's export items and the Render button open the Export page.
- **Projects from elsewhere**: a project opened the first time that reads files outside its own folder asks first (Allow, or open without them); OpenFX plugins load freely only from the standard plugin folders.
- **File → Composition settings…**: canvas, frame count, frame rate as one undo step, optional control scaling; **Display** transform.
- **OCIO colour management**: independent GPU preview/output transforms, explicit branch conversion node, built-in or local OCIO 2.5 configurations and resolved LUT dependencies. Preview never bakes into export; explicitly enabled output conversion also affects EXR. AgX requires a supplied configuration such as Blender’s.
- **Working colour space**: linear Rec.709 or ACEScg for compositing/grading/spatial passes; material colour interpretation and public frames remain Rec.709 through explicit conversions.
- **Display transform**: **Standard** (clip at white) or **Filmic (ACES-style)**: smooth highlight roll-off for HDR and log footage in the viewer, PNG frames and sequences, MCP previews and MP4 export; EXR stays scene-linear; **View → Filmic display** toggle; MCP `display` command; one undo step.

## Automation

### CLI (`veylvik`)
- `open [FILE] [--control-dir DIRECTORY | --no-control]`: start Studio.
- `demo FILE [--motion|--procedural|--gold-title]`: write an example project.
- `import IMAGE.png|IMAGE.exr FILE`: create a project from an image.
- `import-nuke SCRIPT.nk NEW_FILE`: rebuild a Nuke script as a composition, listing what did not come over.
- `ofx list|describe|render ...`: list, describe and try OpenFX plugins.
- `outline-text FONT TEXT NEW_FILE [--size --origin --canvas --align --line-height --rtl --language --font-index]`.
- `collect FILE NEW_DIRECTORY`; `verify-collection DIRECTORY`.
- `nodes`: node catalogue as JSON.
- `check FILE`: validate graph and assets, report working/source bytes.
- `render FILE OUTPUT.png|.exr [TICKS RATE] [--node UUID] [--crop X Y W H]`.
- `render-sequence FILE DIRECTORY START END [--format png|exr] [--node] [--crop]`.
- `solve-camera FILE NEW_FILE SOURCE_UUID [START END] [--focal MM] [--sensor MM]`: solve a shot's camera.
- `render-video FILE OUTPUT.mp4 [--codec h264|hevc10|prores|prores4444] [--quality] [--size W H] [--fps N D] [--range A B] [--allow-software] [--no-audio] [--audio FILE] [--audio-gain DB]`.
- `track FILE NEW_FILE SOURCE_UUID START END "corners" ["area"] [--screen-area] [--motion ...] [--no-refine] [--back-to FRAME]`.
- `segment FILE NEW_FILE SOURCE_UUID FRAME END "x,y x,y,- ..." [--back-to FRAME] [--model ID] [--no-detail] [--matting|--no-matting]`: subject matte sequence and node.
- `models [install|uninstall|enable|disable ID]`: AI model catalogue and installer.
- `mcp [FILE]` (headless; with no file, start with `new_project` or `open_project`) and `mcp --studio [SOCKET|DIRECTORY]` (live relay).
- JSON on stdout, JSON errors on stderr, non-zero exit on failure.

### Headless MCP tools
- Reading: `inspect`, `graph`, `get_node`, `nodes`, `sample` (a setting's values over frames), `diagnostics`, `materials`, `get_preset`, `measure` (numbers from a rendered frame), `compare_look` (a frame's look against a reference, region by region, with advice).
- Editing: `apply`, `add_node`, `add_effect`, `insert_preset`, `duplicate_branch`, `apply_material`, `gold_title`, `particle_look`, `surround_lights`, `stand_on_ground`, `shine_here`, `match_shot`, `outline_text`, `undo`, `redo`.
- Projects and media: `new_project`, `open_project`, `new_from_media`, `import_media`, `save`, `replace_sound`.
- Analysis: `track_surface`, `solve_camera`, `segment_subject` (with progress notes on long calls).
- Rendering: `render`, `render_sequence`, `render_video`, `preview_image`.
- `apply` commands: `put`, `set_parameter`, `set_key`, `remove_key`, `remove`, `connect`, `output`, `resize`, `frame_count`, `frame_rate`, `place`, `markers`, `annotate`, `backdrops`, `put_group`, `ungroup`, `set_control`, `connect_group`; atomic batches up to 4096, dry run, one undo step.
- Every mutation, save or render requires the current revision.

### Live MCP tools (open Studio)
- The same 38 tools as the headless server, with `preview` (pause, seek and choose a node) in place of `replace_sound`; tools that read a picture (`preview_image`, `measure`, `compare_look`) work on Studio's completed preview.
- Edits appear in the editor and share its undo history; session UUID plus revision guard every edit.
- `new_project` (width, height, frame rate, frame count), `open_project`, `new_from_media` refuse unsaved changes unless `discard_changes`.
- `import_media` (video, PNG, EXR, `sequence: true`, `match_composition`).
- `preview` pauses and seeks; `preview_image` captures the completed frame as inline PNG.
- Live `save`, `render`, `render_sequence` and `render_video` go through Studio's own save and render queue.

### Control socket
- `$XDG_RUNTIME_DIR/veylvik/control.sock` by default (`VEYLVIK_CONTROL_SOCKET` overrides); directory 0700, socket 0600.
- Stale sockets replaced; a second editor uses `control-<PID>.sock`; **MCP** tooltip in the menu bar shows the path.
- Relay answers `initialize` and `tools/list` itself, connects per call, picks up restarted editors; five-second busy timeout.
- 4 MiB message bound; MCP protocol 2025-11-25 over newline-delimited JSON-RPC.

## Performance and architecture

- GPU-only rendering on Vulkan; no CPU fallback.
- Scene-linear Rec.709 premultiplied RGBA32F, HDR and negatives preserved.
- Graph compiled into an immutable plan; unreachable nodes pruned; identity nodes aliased; identical operations shared.
- Bounded memory: the GPU budget is half the graphics card's memory by default (256–8192 MiB; `VEYLVIK_GPU_BUDGET_MIB` or the preference overrides), with the frame, vector and node-result caches each a share of it; out of memory frees the caches and retries instead of failing the render.
- Results are known by what they are made of: a node's picture is kept while its settings and inputs do not change, video frames are named without decoding, and played pictures can be kept between sessions.
- Work is skipped where it shows nothing: hidden layers, empty particle systems, and layers clear outside a box are run over that box only.
- Compiled GPU programs are kept between runs, so the first frame after a start does not wait for the driver.
- Vector masks via Vello Hybrid geometry and Vulkan coverage.
- Preview scheduler on a worker; no blocking IO on the UI thread.
- **Render statistics** / MCP `diagnostics` report buffers, caches and reuse.
- **Help → About Veylvik…** with build, GPU, driver, RAM and **Copy details**.

## Platform and packaging

- Linux, Wayland and X11; headless commands need no display.
- Primary target x86_64 Arch/Omarchy; aarch64 supported by the package recipe.
- `bin/package` builds an Arch package: `veylvik`, `veylvik-studio`, launcher entry, SVG icon, **Open with Veylvik** for `.veylvik`.
- Desktop portal file dialogs; optional live system/Omarchy appearance.
- The editor is a library another application can show in its own window, sharing its renderer, menus, undo, timeline place and settings with the host.
- Rust 1.98.1 pinned; application/document/render code forbids `unsafe`; native media, interop and OCIO boundaries are isolated; GPL-3.0-only.

### Curated material recipes
- **Weathered Bronze**: satin bronze with editable patina, dirt and worn edges.
- **Brushed Light Sweep**: directional aluminium with a travelling reflection.
- **Sky-lit Gold**: studio-lit gold with animated cloud reflections and an editable reflection graph.

These recipes accept text or any transparent silhouette. Their examples use neutral backgrounds; materials and effects remain separate editable nodes.
