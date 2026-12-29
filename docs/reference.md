# Veylvik reference

The complete behaviour reference: commands, limits, colour and alpha rules, every
node, the editor, and the MCP interface. For an overview, see the [README](../README.md).

## Build and run

The workspace pins Rust 1.98.1 for reproducible builds (declared minimum 1.95)
and requires a Vulkan driver. Headless commands need no
display server; the native editor supports Wayland and X11.

```sh
cargo build --workspace --release --locked
./target/release/veylvik demo /tmp/example.veylvik
./target/release/veylvik check /tmp/example.veylvik
./target/release/veylvik render /tmp/example.veylvik /tmp/frame.png 24 24
```

On Arch/Omarchy, build a local desktop package from the checkout:

```sh
./bin/package
sudo pacman -U target/packages/veylvik-0.1.3-1-x86_64.pkg.tar.zst
```

`bin/package` creates a source archive with a verified SHA-256 checksum, builds
locked release binaries through `makepkg`, and writes the package under
`target/packages/`. It uses your configured Git name and email for package
metadata. Set `CARGO_NET_OFFLINE=true` to build from an existing dependency cache.
The recipe supports native x86_64 and aarch64 builds; the filename reflects the
host architecture. Required build tools are Cargo/Rust, Arch `base-devel`, and
`desktop-file-utils`.

The package installs `veylvik` and `veylvik-studio`, a **Veylvik** launcher entry,
and an SVG icon, and registers `.veylvik` compositions for **Open with Veylvik**.
The launcher uses the same Wayland app ID as the editor. File dialogs require a
working desktop portal backend. Remove the package with `sudo pacman -R veylvik`;
project files and recovery data remain in their original locations.

Render time is exact `TICKS / RATE` seconds; `24 24` renders at one second.

`veylvik segment` produces a tracked subject matte from a local AI model, and
`veylvik models` installs, removes, enables and disables those models. Models
are never bundled or downloaded without an explicit install. See
[Subject segmentation](subject-segmentation.md).
Commands return JSON on stdout, errors as JSON on stderr, and a nonzero exit
status on failure. Rendering requires Vulkan; no silent CPU fallback occurs.

Import a still image, inspect available nodes, or render a crop:

```sh
./target/release/veylvik import photo.png /tmp/photo.veylvik
./target/release/veylvik nodes
./target/release/veylvik render /tmp/photo.veylvik /tmp/crop.png --crop 0 0 64 64
```

`render --node UUID` previews any existing node without changing the saved output.
`--crop X Y WIDTH HEIGHT` uses composition pixel coordinates and must lie inside
the composition. Crops are extracted after full-frame evaluation, so blur and
transform dependencies match a full render. This does not yet reduce GPU work.

The render compiler aliases constant zero exposure, zero translation, and
zero-radius blur directly to their input. Their authored nodes remain editable,
but they require no GPU dispatch or extra image slot. Animated controls retain
their passes even when the current evaluated value happens to be zero.
Identical pure operations with the same resolved inputs also share execution,
including whole two-pass blurs. Parameters and animation curves must match
structurally; labels, UUIDs and node positions do not affect sharing. Image and
vector sources retain their separate upload and coverage-cache policies.

## HDR frame export

Use an `.exr` output filename with CLI/MCP `render` or Studio's **Export…** picker
for lossless OpenEXR. Files contain 32-bit float R/G/B/A channels, linear Rec.709
primaries with D65 white, premultiplied alpha, and ZIP16 scanline compression.
RGB values retain HDR highlights, negatives, and emission at zero alpha. No
unpremultiplication, display transform, or RGB clamping is applied. Cropped output
is a standalone image with its origin at zero, as for PNG.

```sh
./target/release/veylvik render animation.veylvik /tmp/frame.exr 24 24
```

Encoding streams through a same-directory temporary file; failures before
publication preserve the existing destination. `.png` still exports SDR sRGB
with straight alpha. Other frame extensions are rejected. The supported OpenEXR input subset is described below.

## Animation sequences

```sh
./target/release/veylvik render-sequence animation.veylvik /tmp/frames 0 95
```

Start and end are inclusive absolute frame indices at the composition's rational
frame rate. Negative frame indices are supported. Each request allows 1–10000
frames and validates every timestamp before writing. Optional `--node` and
`--crop` work as for a single frame. Use `--format exr` for HDR OpenEXR frames;
PNG remains the default. The output directory must not exist, unless it holds this same
export cut short (see below); its parent must already exist. Outputs never replace earlier
renders.

Files are `frame-000000.png` or `frame-000000.exr` onward, with timing, region, source frame range, and
completion recorded in `sequence.json`. Only `status: "complete"` denotes a
finished sequence. Interrupted or failed jobs can leave a `rendering` manifest
and usable completed frames. The library supports cancellation between frames,
recorded as `cancelled`. The manifest also records a key naming the export (the composition,
the frames, format, region, layers and this build); exporting the same thing again into a
folder left `rendering` or `cancelled` keeps its frames and goes on from the first one
missing, in the command line and Studio's render queue alike. A finished sequence, or a
folder made by another export, is refused as before. CLI progress is newline-delimited JSON on stderr; the
final result is JSON on stdout. One plan and source set serve the entire render,
and frames are written one at a time. The manifest records format, color space and alpha convention. PNG and OpenEXR
sequences use the same respective color and alpha rules as single-frame export;
no video encoding or audio is included.

**Project files** are JSON with a format number and the Veylvik that saved them; every
project saved from Veylvik 0.1.0 on opens in every later Veylvik (older formats and
older node versions are brought up to date as they are read; a file from a newer
Veylvik is refused with a message that says so). See [format.md](format.md).

MCP `render_sequence` takes `revision`, `path`, `start`, `end`, and optional `node`
and `region`, plus `format` (`png` or `exr`) and `layers`. It runs synchronously and returns the sequence manifest.

**Layered EXR.** An EXR sequence can carry more layers beside the picture (at most 16):
each is another node's picture under a name, rendered at the same frame (`layers:
[{"name", "node"}]` on MCP, `--layer NAME=UUID` on the CLI, or the Layers list of the
export dialog, which offers every Render scene and ticks its depth and render passes).
They are named as compositing programs read them: a Render scene's depth as
`NAME.Z`; normals and position as `NAME.X`, `.Y`, `.Z`; motion as Nuke's
`forward.u`, `forward.v`, `backward.u`, `backward.v`; objects as Cryptomatte's
`NAME00.R` to `.A` and objects_more as `NAME01` (give both the same name), with the
`cryptomatte/<key>/` name, hash (`MurmurHash3_32`), conversion (`uint32_to_float32`)
and manifest (each object's node label and its id) in the header, so a Cryptomatte
reader picks objects by name; any other node as `NAME.R`, `.G`, `.B`, `.A`. The
picture itself stays `R`, `G`, `B`, `A`. Layer values are written as they are, in
32-bit float with lossless ZIP compression. The stdio
adapter does not yet expose mid-request cancellation or progress notifications.

## Blend controls

**Blend** combines foreground and background with Normal, Add, Multiply, Screen,
Darken, Lighten, Difference, Overlay or Soft light. Overlay darkens where the
background is dark and brightens where it is bright, so the background's texture
shows through the foreground (paint on a wall, a logo on cloth); Soft light is a
gentler version. Both work on perceptual (square-root) values of colours within
0..1, so brighter HDR values are held at 1 where the two overlap. Its opacity scales foreground RGB and alpha and
can be keyframed. All modes use source-over union alpha. Add sums premultiplied
RGB; its alpha remains in [0,1]. Blending operates in scene-linear Rec.709 without
RGB clamping, so HDR and negative values remain available downstream. Screen
can produce negative values for HDR inputs. Existing **Merge** nodes retain their
foreground-over-background behavior.

**Depth merge** puts two layers together by their depth pictures: **Image** with its
**Depth**, and **Other** with its **Other depth**. A depth picture's red is the distance
from the camera in scene units, as a Render scene with **Depth** on gives it; where a depth
picture is empty or not wired, that layer is infinitely far. A new Depth merge wires only
its Image: connect the depths. At each pixel the nearer layer goes over the
other (premultiplied), so two 3D renders, or 3D and footage, interleave without one standing
wholly in front. A flat layer (footage, a title, a matte painting) takes a **Solid** as its
depth: its red is the layer's distance. A Render scene's depth has hard edges while its
picture's edges are soft, so an empty depth pixel takes the nearest distance of its 3 × 3
neighbours: an object's soft rim keeps the object's depth. **Softness** (scene units, 0 by
default) crossfades which layer is in front where their distances differ by less than it,
hiding the seam where two surfaces cross; at 0 a tie keeps Image in front. With
**Holdout**, only Image is kept, cut wherever Other depth stands in front of it (Other is not
read and need not be wired): a 3D object cut by what stands before it, to be merged later.
This is flat depth, one distance a pixel: where two soft or see-through layers overlap at an
edge (hair, smoke, motion blur), the pixel still has only one front, and a thin fringe can
show; deep pictures with many samples a pixel are not supported.

**Colorize** maps input luminance to **Shadows** and **Highlights** colors.
The colors are straight scene-linear RGBA, including HDR or negative RGB. The
node interpolates their premultiplied values and multiplies by source coverage.
Input luminance is clamped to black–white before mapping; fully transparent input
stays transparent. Endpoint alpha can turn a noise field into colored coverage.
Colors are static parameters; place animated nodes before or after the mapping.

**Fade** shows a layer only while it is on screen. **Start** is the first frame it
appears; **End** the first frame it is gone, or **Until the end** of the composition.
**Fade in** and **Fade out** ramp it linearly up after the start and down before the
end, and must fit between them. **Opacity** multiplies the result and can be keyframed
for anything beyond a simple ramp. Premultiplied colour and alpha scale together, and a
layer faded fully out at a frame is neither rendered nor decoded, so footage behind it
costs nothing. Times are exact rationals like footage timing; the inspector edits them
in frames.

**Chroma key** makes a green, blue or other coloured backdrop transparent with a
colour-difference key. It measures how strongly each pixel leans towards **Key colour**'s
dominant channel (for green, green minus the larger of red and blue) relative to the
pixel's own brightness, and compares that with the key, so shadowed, brightly lit and HDR
parts of an uneven screen key alike and the screen need not match the key exactly; the
**Green screen** and **Blue screen** buttons set typical screen colours. Pixels leaning at
least 1 − **Tolerance** as much as the key become transparent, and over a further
**Softness** they fade back to opaque. Skin, greys and colours without that bias stay
opaque, and near-black pixels, which carry no reliable colour, are kept. **Despill**
limits the key's channel in what remains to the average of the other two, removing
coloured fringes and bounce light.

The key's matte can then be shaped, best while looking at it: **Show** set to
**Matte** gives the matte in grey (white is subject, black is gone) instead of the
picture. **Keep darks** treats pixels far darker than the screen as subject
whatever their colour leans to: the share of the screen's brightness below which a
pixel counts as subject (0.05 for a new node; 0 keys by colour alone, as files
from before it do). It holds dark hair and shadow detail that a soft key would
otherwise eat into. **Clip black** makes matte values at or below it fully
transparent, clearing a veil of leftover screen; **Clip white** makes values at or
above it fully opaque, filling thin spots in the subject. **Shrink** moves the
edge inwards by that many pixels (negative grows it) and **Soften** blurs it, each
up to 32 pixels. Two optional mask inputs override the key: **Keep** (its alpha is
always subject) and **Garbage** (its alpha is always removed: rigging, the edge of
the screen). A key that uses none of these is one pass, exactly as before; each
adds a pass. **Luma key** keys by Rec.709 luminance instead:
transparent at or below **Low**, opaque at or above **High**, with a linear ramp between;
set Low above High to key out bright areas such as a white backdrop. Both keep input
alpha, output premultiplied colour, work on HDR values and can be keyframed.

**Cryptomatte** makes a matte of objects picked out of a 3D render: connect a Render
scene with Output objects (`pass: objects`) to **Objects**, and one with objects, third and
fourth (`objects_more`) to **Objects more** for pixels shared by more than two objects. The
matte is white with alpha equal to the picked objects' share of each pixel, exactly as
rendered, so its edges are as soft as the objects'. **Objects** lists them by name (the 3D
object's node label; renaming the node changes its id) or as `#` and its Cryptomatte id in
eight hex digits, at most 256. In Studio, **Pick** and click in the viewer: the object
covering most of that pixel goes in, or out if it is in already; **Add object** lists the
composition's 3D objects. Connect the matte to a Mask's mask to cut those objects out or
keep the rest. It reads Veylvik's own objects passes; Cryptomatte layers in another
program's EXR cannot be read yet (a footage picture follows Veylvik's alpha rules and is
colour-converted and placed, which would change the ids).

**Refine matte** cuts a subject out of **Image** with a coarse matte on **Matte** (its
alpha), such as the Subject matte from segmentation, and gives the matte the image's own
edges. Near the matte's edge it averages the colours of pixels the matte is sure are
subject and sure are background, within **Radius** pixels (default 6), and re-estimates each
pixel's opacity from where its colour lies between the two. That snaps a soft or slightly
misplaced edge to the real one and recovers fine detail. The estimate is used only where it
is reliable: both colours nearby and different enough (higher **Detail** accepts closer
colours), and the pixel's colour on the line between them, so a patterned subject such as a
striped shirt keeps the coarse edge. Where the matte was unsure the edge is re-estimated
fully; where it was sure of the background, only within about three pixels of the edge, so
background grains that happen to match the subject stay out. The confident interior always
stays opaque. **Decontaminate** then re-estimates the subject's colour at semi-transparent
edges by blur-fusion foreground estimation, so no trace of the old background shows over a
new one. Output is the premultiplied subject; HDR values are kept, and only negative colour
that the estimate would introduce at edges is clipped. The subject's colour is taken from
pixels the matte is sure of (weighted by the cube of their opacity), and a mostly
transparent pixel, whose own colour is mostly the old background, takes that surrounding
subject colour instead of keeping its detail. At **Detail** 0 the matte's own alpha stands
untouched and only the colour is cleaned: that is how a cut-out made with edge matting is
set up, since the matting model has already resolved the edge, and re-estimating it from
colour breaks down when the background is as dark or as busy as the hair in front of it.

Edge matting comes in two grades. The standard model (ViTMatte, 104 MB) works on the
subject scaled to at most 1536 pixels a side and gives hair a soft rim. **Fine edges**
(ViTMatte Fine, 387 MB, installed from the subject window or Tools > AI models) is a
larger model run at the picture's full size in overlapping 1024-pixel tiles that
cross-fade, only where a tile holds part of the edge band: it resolves curls and single
strands and is steadier against busy or dark backgrounds, at about three times the
matting time (about a second a frame for a head and shoulders at 1080 × 1920). It is
used when it is installed; `edges: "standard"` or `"fine"` on `segment_subject` chooses.

The matting band is only ever a band around the tracked outline (about 2% of the
subject's diagonal to each side). Beyond it the matte is exactly opaque or transparent,
however unsure the tracker was there: a background that looks like the subject would
otherwise be handed to the matting model, whose answer for it changes from frame to
frame and shows as flicker.

**Steady edges over time** (on by default; `steady: false` on `segment_subject` turns it
off) then compares every frame's matte with the frame before and after, each first
lined up with it along the footage's own motion (optical flow on the GPU), and gives
each pixel the middle of the three values. An edge that moves consistently is kept; a
patch that appears or vanishes for one frame goes. Where a neighbour's motion cannot be
trusted (a fast, blurred hand) it can only fill, never remove: a hole that opens for
one frame in something opaque before and after is closed, while a fast edge crossing the
background is left alone. It adds about 70 ms a frame at 1080 × 1920.

A subject cut-out writes its mattes (one 16-bit PNG a frame and a `.veyseq`) to a
`Subject mattes` folder beside the project; through the headless MCP server that is
beside the file the session last saved, when it has saved one.

**Planar warp** places a picture with a Planar track in one of four ways: **Follow
surface** keeps the picture where it lies on the reference frame and moves it with the
surface; **Fit image to surface** stretches the whole frame onto the tracked corners;
**Fit inside surface, keeping shape** puts the whole frame inside them without squeezing
it, as large as fits and centred, judging the surface's proportions from its edges on the
reference frame (a surface seen at a steep angle looks narrower than it is, so draw the
corners to the shape wanted); **Stabilize surface** holds the tracked surface still. To
make a tracked graphic belong to its surface, merge it with **Surface blend** (the
surface's light, fine detail and recesses, softness, grain and wear) or with a Blend set
to Overlay or Soft light rather than a plain Merge.

**Pick** beside a colour parameter (Chroma key's Key colour, Solid, Colorize's Shadows and
Highlights) is an eyedropper: click in the viewer to sample a 5 × 5 area, or drag to
average a rectangle; Esc or pressing Pick again cancels. It samples exact scene-linear
values, including HDR, rendered on the file worker so the editor never waits. Nodes with
an image input sample what feeds them, so a chroma key picks the screen even while the
viewer shows its keyed result; generators sample the viewed image. Coverage-weighted
averaging returns straight colour, and fully transparent areas are refused. The sample
becomes an inspector draft; Apply keeps it. Check a matte
with **View → Show alpha**, then refine it with **Grow/shrink mask** and **Blur**, or
combine it with a garbage **Path mask** through **Combine masks**.

**Colour correct** grades footage and renders in scene-linear light, in a fixed order:
white balance (**Temperature** warms or cools by up to a stop between red and blue,
**Tint** shifts towards magenta or green), **Lift** (offset) and **Gain** (multiply),
**Contrast** around 18 % grey, **Gamma**, then **Saturation** with Rec.709 luminance.
It works on unpremultiplied colour and multiplies coverage back afterwards, so alpha
is unchanged and transparent pixels stay transparent. Values are not clamped: HDR
highlights survive, and negative values keep their sign through contrast and gamma.
Every control can be keyframed. At the defaults (0, 0, 0, 1, 1, 1, 1) the node is an
exact identity and the renderer skips it. Use **Exposure** for whole-stop brightness
changes and **Colorize** for mapping luminance to colours.

**LUT** applies a 3D `.cube` LUT (Adobe/Resolve format, sizes 2 to 65, with optional
`DOMAIN_MIN`/`DOMAIN_MAX`; 1D LUTs are refused). Because LUTs work on encoded values and
Veylvik works in scene-linear light, **Input** names what the LUT expects and **Output**
what it produces, each a curve (Rec.709, sRGB, linear, PQ, HLG, Apple Log, S-Log3, LogC3,
LogC4, V-Log) and a gamut (Rec.709, Rec.2020, P3-D65, S-Gamut3, S-Gamut3.Cine, ARRI Wide
Gamut 3/4, V-Gamut); Auto means Rec.709. The node converts scene-linear colour into the
input gamut and curve, looks it up with trilinear interpolation, and decodes the result
from the output curve and gamut back to scene-linear Rec.709. A camera LUT such as
S-Log3 / S-Gamut3.Cine to Rec.709 therefore takes the camera's curve and gamut as Input
and Rec.709 as Output, applied to footage that Input colour has already decoded; a
creative look made for Rec.709 video takes Rec.709 both ways. **Mix** blends with the
original. It works on unpremultiplied colour and keeps alpha. **Choose .cube…** picks
the file; adding a LUT from the Add menu opens the chooser straight away. The `.cube`
file is a project asset like an image, so save-as, recovery, missing-media repair and
reloading treat it the same way.

## Preferences

Open **Edit → Preferences** or **Ctrl+,**. Settings are per user, stored atomically in
`$XDG_CONFIG_HOME/veylvik/preferences.json` (fallback `~/.config/veylvik/preferences.json`).
They do not modify the composition or its undo history. Apply saves; Cancel discards
changes, including the live theme preview. Each section has its own reset.

- **Playback:** optionally start from the playback range’s first frame every time Play/Space starts playback.
  Pausing keeps the current frame visible. Looping defaults on and can also be toggled
  with the timeline loop button. Without looping, playback stops at the final frame;
  starting again from that frame starts at the range’s first frame.
- **Audio:** play footage sound during playback (default on), the output device and the
  volume (0–200%). **System default** follows PipeWire's (or the sound server's) choice
  and is recommended; the list also offers PipeWire, PulseAudio and JACK, then hardware
  outputs by card name, marked *direct* because they bypass the sound server. ALSA
  plumbing (rate converters, up/downmixers) is hidden. **In use** shows the open device,
  its rate, channels and sample format and the backend (for example *ALSA via
  PipeWire*), or why there is no sound. A missing device stays silent rather than
  switching elsewhere. The device list is read in the background.
- **Appearance:** Dark (default), Light, Midnight Blue, Evergreen, or Follow system.
  Omarchy's active `colors.toml` is read from its state directory, with the
  legacy configuration path supported. Other desktops use their portal colour-scheme
  preference; unavailable settings fall back to Dark. Changes are polled every two
  seconds, without changing desktop configuration. Theme previews immediately;
  interface scale (75–200%) applies on Apply. These settings do not affect renders.
- **Workspace:** automatic arrangement for new/opened graphs. Changing this preference
  also updates the current graph; applying an unrelated preference preserves manual placement.
- **Performance:** animated library hover previews, default fast viewer filtering,
  and GPU buffer budget (64–16384 MiB, default 2048). The budget requires restart and
  covers renderer buffers, not total driver memory. `VEYLVIK_GPU_BUDGET_MIB` overrides
  it. CLI render budgets remain environment-controlled. Fast filtering never affects export.
- **Recovery:** enable recovery copies and choose a 10–300 second interval. Disabling
  pauses future writes; existing copies remain available under File → Recover unsaved work.

## Native editor

```sh
./target/release/veylvik open /tmp/example.veylvik
# Or start an unsaved demo:
./target/release/veylvik open
# Save the editable ribbon animation as a project:
./target/release/veylvik demo /tmp/ribbons.veylvik --motion
# Or an asset-free procedural energy animation (960 × 540, six seconds):
./target/release/veylvik demo /tmp/energy.veylvik --procedural
./target/release/veylvik open /tmp/energy.veylvik
```

The viewer consumes GPU-resident frames on the same Vulkan device as the UI.
Playback lets each requested preview finish, then skips ahead to the current
clock time if rendering is slower than the composition frame rate. Scrubbing
and explicit edits still replace obsolete requests. Render errors stop playback.
The timeline’s **Range**, **In** and **Out** controls limit playback to an inclusive
frame range. **I** and **O** set its boundaries at the playhead when no text field is
focused. Range settings belong to the current session; they do not change export
ranges or the composition. **Cache range** renders up to 10,000 frames sequentially,
then restores the playhead. Stop caching, seeking or editing interrupts it.

Completed previews have a separate playback cache, including temporal effects and
the preview colour transform. Preferences → Performance sets GPU retention (default
512 MiB, capped at half the renderer budget) and optional disk retention (default
zero/off). Memory pressure evicts frames; a range larger than the budget will only
be partly retained. At most 4,096 frame entries are retained. Green ruler marks
indicate GPU frames, blue marks disk frames; the count reports unique cached frames
in the range. The reset icon clears playback cache ownership.

**Preview: Full / Half / Quarter** changes the size of completed frames retained and
displayed. Effects still evaluate at full project resolution before GPU reduction;
this saves cache memory but does not reduce first-frame effect evaluation cost.
Project coordinates, text layout and export resolution are unchanged.

Optional disk caching transfers pixels from/to the GPU and compresses lossless
RGBA32F data on the preview worker. It uses session directories beneath
`$XDG_CACHE_HOME/veylvik/playback` (fallback `~/.cache/veylvik/playback`), removed on
normal shutdown; recognized directories from dead processes are cleaned on the next
disk-cache session. It is not a persistent project cache. Cache failures fall back
to rendering and appear as a Cache notice. Plan/output/source changes invalidate
retention; external footage and OCIO dependency metadata are checked every two
seconds. Reload still images after changing their files. Custom frame sources must
supply cache dependencies to opt in. Exports release playback GPU retention first.

**Capture A** holds the completed preview on the GPU as a session-only reference.
Choose **Compare: Wipe** (drag the divider; double-click it to centre) or
**Side by side**. A stays frozen while B follows edits, node selection and playback.
**Swap A/B** swaps sides, **Replace A** captures a new completed result, and **Clear A**
releases the reference. Off retains A for later comparison. Opening another project
clears it. Comparison uses shared zoom/pan, Fit/100%, exposure, alpha and filtering;
turn comparison off to manipulate objects in the viewer. Capture is disabled while
the preview is stale or an inspector draft is unapplied. A retains its capture-time
preview resolution and OCIO transform; B uses the current transform. Comparison
does not change exports or project history. One reference frame retains GPU memory
until cleared; no CPU pixel copy is needed. Colour scopes are described below.

**Hide editor** on the transport row collapses the node/animation canvas while
keeping playback and the time ruler visible. **Show editor**, **Nodes**, or
**Animation** reopens it at its previous height. **View → Node / animation editor**
provides the same toggle. This is session layout state and does not modify the project.

**Scopes** toggles a resizable panel with **Four-up** (default), Histogram, Waveform,
RGB parade and Vectorscope. Double-click a plot to expand it or return to Four-up.
Choose **B: live** or **A: reference**; A requires Capture A. Trace intensity only
changes drawing, never image pixels. Hiding the panel releases its retained result
and stops scope calculation. Scopes do not change project history or exports.

The measurement domain is **Display RGB, full range**: the completed preview's OCIO
transform, viewer exposure, filmic/clamped display transform, then sRGB encoding.
Colour is unpremultiplied; fully transparent and non-finite pixels are excluded.
Viewer zoom, checkerboard, guides and Alpha mode are not measured. This is not a
scene-linear/HDR exposure scope or a legal-range broadcast compliance check.
A retains its captured colour transform; shared viewer exposure affects A and B.

Scope presentation follows Klipp's conventions: 1024 levels, waveform columns
matched to the panel's physical width (256–4096), fractional level splats, and
source-column coverage. Four-up uses one row in wide panels and a 2 × 2 grid in
taller panels. Vectorscope measurement uses a 2048 × 2048 chroma grid, 75% RGB/CMY
targets, a hue ring and a 123-degree skin-tone reference. Scope drawing integrates
the bins covered by each screen pixel rather than stretching a small raster.

**10-bit**, **%**, and **IRE** scales use the same code mapping as Klipp. The trace
always spans 0–1023; IRE maps code 64 to 0 and code 940 to 100, with those reference
lines marked. Full-range endpoints therefore read about −7.3 and 109.5 IRE. These
markings do not convert the full-range signal to legal range.

Waveform/parade brightness follows a saturating density curve; sparse samples stay
dim and dense traces approach white. **Trace** uses Klipp's geometric intensity
scale: 0.5 is normal, 0 is six times dimmer, 1 six times brighter. **Low pass** (on by
default) applies a source-size-scaled Gaussian only to waveform/parade measurement.
Histogram/vector always measure original pixels. The histogram has a logarithmic
count axis, subdued fills, bright channel contours, four-code smoothing, and scale
normalisation that excludes endpoint clipping spikes.

Paused previews measure every source pixel up to a 16-million-sample safety limit.
Playback uses automatic power-of-two sampling while retaining at least roughly two
million samples when the source has that many; smaller previews are measured whole.
Measurements refresh at most about 15 times per second during playback, immediately
when paused or settings change. The current sample dimensions are visible. Preview
Half/Quarter settings affect the source; sampled scopes can miss isolated pixels.
The source remains display-referred, not a raw scene-linear/HDR exposure instrument.

Accumulation and drawing stay on Veylvik's shared GPU device without pixel readback.
The bounded scope grid uses roughly 20–80 MiB depending on waveform width, outside
the renderer working-buffer budget. Hiding scopes releases the retained result.
There is no runtime or build dependency on Klipp; measurement and presentation
conventions are aligned with its scope implementation.

**View exposure** adjusts only the display by −16 to +16 stops. **Alpha** shows
coverage as grayscale, independent of exposure; **Reset view** restores normal
color viewing. These controls do not change the document, history or exports.
**Select subject…** (Inspector or **Tools**) cuts out a person or object from a few
clicks in the viewer and tracks it through the shot; **Tools → AI models…** installs,
removes, enables and describes the local models it uses. See
[Subject segmentation](subject-segmentation.md).
Scroll over the viewer to zoom around the pointer and drag to pan. **Fit** or
a double-click centers the whole frame; **100%** maps one image pixel to one
physical display pixel, including on scaled displays. Navigation changes only
the view; exports still use the complete requested frame. Live MCP inspection
reports viewer settings separately from the composition (`scale: null` means
fit mode; pan coordinates are logical UI points).
Select and arrange nodes, drag between output and input sockets to connect them,
add procedural nodes, and preview any node without changing composition output.
The menu bar groups application commands under **File**, **Edit**, **Add**,
**View**, and **Help**, with shortcuts shown beside their commands. **Add** also
provides categorized node submenus and editable effect recipes. The project name
and unsaved indicator stay on the right; long names truncate without hiding menus.

**Help → About Veylvik…** shows the version, build number, source commit, build
profile, platform, OS, CPU, active Vulkan GPU and driver, system RAM, and the
app’s resident memory. **Copy details** copies these facts for a bug report.
Build numbers follow the source commit count, like Klipp; builds from modified
source are marked. The package builder carries this identity into source archives.
The GPU buffer budget is an application limit, not the GPU’s physical VRAM.

Opening the bundled demo starts clean. Playback, seeking, and preview selection
do not require a save on quit; document edits and unapplied inspector changes do.
You can still save the untouched demo explicitly with **File → Save**.

Contextual buttons remain beside their work: **Add node / Find / Fit / Arrange**
in the graph, **Apply / Revert** and selected-node actions in the inspector,
playback and key navigation on the timeline, and display controls in the viewer.

**Add node** in the graph, **Add → Search nodes…**, or **Tab** opens searchable node choices. Type part of a name or
description, use Up/Down to choose, and Enter to add; Escape cancels. New effects
connect to the selected node, and procedural nodes appear at the graph position
where the picker opened. Gradient endpoints and shape defaults follow the
composition size. **Text** adds an editable title over the composition. Image and outlined-text choices open their import dialogs.
Socket drags work in either direction; Escape or dropping on empty space cancels.
Each accepted rewire is one undo step. Named inputs are also editable in the inspector. Inspector
changes are drafts until **Apply**; one apply creates one undo step. Apply and
Revert stay visible above the scrolling inspector. **Ctrl+Enter** applies the
current draft, including while editing a parameter field. Invalid
connections fail atomically. **Revert** discards the draft. Apply or revert before
selecting another node or using undo/redo.

**Reusable effect groups:** **Add → Glow effect / Outline effect** creates a collapsed
node group with public controls. **Group…** in the graph or **Edit → Create effect
group…** groups nodes feeding the selected output. Uncheck source nodes to expose
their connections as inputs. Groups currently have one output and cannot overlap
or nest; every member must contribute to the output. To change group membership
in the editor, ungroup and regroup the desired nodes.

Select a collapsed group to edit its exposed controls in the inspector. Changes
remain drafts until **Apply**, including scalar keyframes and color edits. **Edit effect…**
renames the effect, exposes scalar/color/seed parameters, names controls and inputs,
and captures defaults. Optional scalar ranges must fit the underlying parameter
bounds and contain its current curve and default. These ranges apply to internal
node edits and automation too. **Reset to default** is an ordinary inspector edit.
**Show in animation** opens the underlying node in the animation workspace.

**Open group / Close group** reveals or hides internal nodes without changing the
project. A collapsed input socket reconnects all of its internal consumers together.
**Duplicate effect** (or Ctrl+D on a collapsed group) copies its internal nodes,
controls and animation while retaining external input connections. **Ungroup**
removes only the boundary; pixels and node parameters remain unchanged. Groups,
input names, defaults and controls save with the composition. Nested groups are not implemented yet.

**Add → Effect library…** opens searchable starter and saved effects. The bundled
**Prismatic Glow** adds cyan/rose light spill; **Neon Outline** adds luminous
contours; **Liquid Shimmer** adds a smooth four-second flow loop with protected
frame edges. The library contains **79 starter effects**, searchable by name,
description or category, with category counts in the left sidebar and a search field above the results. Every starter remains an editable group with public controls.

The expanded set includes:

- **Light:** Soft Bloom, Anamorphic Streaks, Dream Focus, Light Sweep, Soft Vignette,
  Spotlight and Metallic Shine (plus Prismatic Glow and Neon Outline).
  **Halation** is film's red halo round bright highlights (a Bloom with a warm
  tint, low threshold and wide spread: Strength, From brightness, Spread and
  Mix). **Chromatic Fringe** draws red and blue a little apart toward the
  frame's edges, as a real lens focuses them, so bright edges near the corners
  gain a red fringe on one side and a blue one on the other and the middle is
  untouched; Amount is how far apart at the corners (pixels at 1920 wide) and
  Falloff how fast it grows from the middle. **Gravitational Lens** puts a black
  hole in front of the picture, with real thin-lens bending: each point is lit
  from where the mass bends its light from (moved away from the middle by the
  square of the Einstein radius over the distance), so what lies straight behind
  spreads into a ring and things near it are seen twice. **Mass** is that radius
  as a share of the frame's height, **x** and **y** place it, **Shadow** is the
  dark middle as a share of the radius (0: a lens without a hole, as a galaxy
  bends light). **Disk** adds a glowing accretion disk: all of its light is bent,
  so its far half rises over and under the shadow and its near half's light
  makes a thin ring round it, while the near half seen straight passes in front;
  **Tilt** is how open we see it (0 edge-on), **Spin** how fast its streaks turn
  (faster inside, as orbits are), **Beaming** how much brighter its side coming
  towards us is, **Repeat after** how many seconds its streaks repeat (cross-faded so
  the end meets the start; 0 never: inner parts turn faster, so they never repeat by
  themselves), and **Disk colour** its cooler outer colour (its inner edge is
  white-hot). Like the Fringe it works on the picture itself; on a star field it
  gives the familiar picture of such a hole.
  Lens Flare, Distant Galaxy, Distant Sun and Deep Sky (a whole sky of stars and
  gas, added to the image as light) are each one Custom shader node: their controls are the shader's own sliders, and the
  code can be opened and changed. To keep a shader of your own, group its node
  and choose Save to library. The Lens Flare follows a 3D object when its
  shader node is given a scene and a Follow object (see the Shader node): it
  then ignores its own x and y, fades as the object nears the frame's edge or
  slides behind another object, and goes out behind the camera. In the library
  effect, open the group and connect the scene to the shader inside: the effect
  gains a Scene input of its own.
  A picture connected to the shader's Second input says where the light can be
  seen: the flare is as strong as that picture's alpha round the light (a matte
  of the open sky, or the light's own picture with hills, clouds or dust taken
  away), so things that are not 3D objects (a painted hill, a shader's fog) dim
  and hide it too. A custom shader tells whether its inputs are connected with
  has_image() and has_second().

A connection made to a node inside an effect group from outside it becomes one
of the group's inputs at once, named after the port, and an input whose
connections are all removed is dropped; no second step is needed.
- **Surface:** Edge Engrave, Duotone Print, Silver Relief, Ink Bleed, Film Grain,
  Scanlines and Hologram.
- **Distortion:** Frosted Glass, Heat Haze, Underwater and Glitch Slices (plus Liquid Shimmer).
- **Motion:** Chromatic Echo, Radial Echo and Orbit Echo, and Television
  Switch-off (a Custom shader: key its Off control from 0 to 1 where the picture
  should collapse to a line, then a point, then dark). It brings its own sound.
  **Dissolve to Dust** breaks the picture into grains of its own colours at
  **When** and lets the wind carry them off, rising and swirling (**Grains**,
  **Wind**, **Gravity**, **Swirl**), while the picture fades out as they leave:
  for titles, credits and logos that blow away. It is a Particles node with the
  picture as its emitter, and the picture's fade follows the dust's start by an
  expression, so moving When moves both.

An effect may bring sounds with it (`sounds` in the preset: a label, a file, a
start time and a level). Inserting the effect adds each as a **Sound** node on
the timeline, outside the effect's group, so it can be moved, trimmed, turned
down or deleted like any other; removing the effect leaves it. The file is a
path beside the effect, or `builtin:NAME` for a sound Veylvik ships (written
once to `$XDG_CACHE_HOME/veylvik/sounds`); `builtin:switch_off` is the only one
so far. A Sound node may name a bundled sound the same way. To keep effects
light, a sound an effect brings must be an audio file (wav, mp3, flac, ogg,
opus, m4a, aac or aiff) of at most 4 MiB; an effect file naming a larger or
other file is refused when it is loaded. A longer sound is added as a Sound
node of your own. **Save to library** in Studio asks which of the composition's
Sound nodes the effect brings (none unless ticked, eight at most): each ticked
sound is copied into the library's `sounds` folder, named by its contents, and
keeps its start, level and trims, so the effect still works when the project
it came from is gone. Removing a saved effect leaves its sound file there.
- **Particles:** Dust Motes, Fireflies, Embers, Snowfall and Starfield.
- **Materials:** Gold, Silver, Aluminium, Bronze,
  Phosphor, Carved Wood, Light/Dark Oak, White Marble, Light/Red Brick,
  Rough Concrete, Clean/Weathered Paper, and Red/Brown/Tan/Dark/Black Leather.
  Surface Reflection, Clear Glass, Frosted Glass Material and Metal Patina add
  connected reflections, refraction and optional weathering.
- **Atmosphere:** Light Smoke, Dense Dark Smoke, Fog Layer, Drifting Fog and Clouds.

Material details also offer **Use as background** and **Use as foreground**.
**Use as background** replaces the scene backdrop by default, keeping the text,
animation and effects above it. Starter scenes identify their backdrop explicitly;
older graphs can use an unambiguous background chain. **Background placement ·
advanced** lets you choose a node/group output to replace, or place the material
behind the finished composition (visible only through transparent areas). Ambiguous
or flattened scenes require an explicit choice instead of silently hiding a layer.
Old backdrop nodes remain available, and the change undoes in one step.
**Use as foreground** composites a full-frame surface over the existing output;
reduce **Material layer composite** opacity to reveal the image below. Both modes
use the composition resolution and leave surface controls editable inside the group.
The optional node field `scene_background` records backdrop intent in saved scenes
and is also available through MCP's node schema.

Apply a material to an isolated text/logo image or a white shape mask. **Text surface**
replaces RGB using the source alpha. Metals reflect a filtered HDR studio environment
and optional rectangular area lights, using alpha-derived bevel normals on text and
shapes. Library spheres use the same material shader with spherical normals; a flat
text face will not reflect the studio in the same way as the sphere.

Besides the 19 original families there are glossy **plastic** (one colour under a
dielectric gloss with a faint orange-peel texture; roughness runs from enamel to
rubber), **car paint** (paint and flake colours; flakes tilt the clear coat so
highlights sparkle), **carbon fibre** (a 2×2 twill whose sheen follows the tow
direction) and **holographic foil** (a white mirror tinted by a rainbow that shifts
with surface angle and position and drifts with Reflection motion). **Glass** is a see-through family: with the shot on its Environment input it shows
what is behind it, bent by the bevel according to its refractive index (from the
look's optics: glass 1.5, ice 1.31, emerald 1.58, ruby and sapphire 1.77, diamond
2.42), tinted by its colour and weighted by Fresnel, with studio reflections and reflections of the
scene itself along the rims; thick, steep edges darken, and frosting adds a milky lift.
Clear glass reads the shot at full resolution; Roughness frosts it through the
shot's roughness levels; dense stones split colour at their edges. Applying a glass
look to text connects the composition's backdrop automatically. **Liquid metal**
swells and ripples as Reflection motion plays; **Pearl** adds an angle-dependent
thin-film sheen (a dark body gives an oil slick); **Slate** draws cleft layers;
**Woven fabric** a plain weave of warp and weft colours. Neon looks are glowing
phosphor recoloured: saturated tubes whose core warms towards white. Applied to text,
a glowing look adds a Neon glow (a gaussian blur added back over the surface) after
the material, and any other look removes it again.

The **Image texture** family takes its colour from the material's optional **Texture**
input: any image, logo or footage, sampled where it lies in the frame (so footage
plays inside text; transform the texture upstream to place or tile it). It is lit,
bevelled and reflective like any material; the texture's own detail tilts the
normal a little, scaled by Grain, and Roughness sets its gloss. A pack pass stores the
texture's straight colour beside the bevel height, so a textured material that also
reflects the shot still reads three images. Without a texture the surface is
black. As the look of a 3D shape, it shows the shape's own **Texture** input, once
across the shape as a plain textured shape shows it (straight colour, no holes cut),
in the preview and when path traced.

Every material also takes optional **PBR maps**, placed like the texture (sampled
where they lie in the frame) and usable with any family, for example a CC0 set from
ambientCG with its colour map on Texture:

- **Normal map** tilts the surface on top of the bevel (whiteout blending, so both
  survive). OpenGL maps (green up, `_NormalGL`) are the default; tick **DirectX
  normal map** (`normal_directx`) for green-down maps. **Normal strength** scales the
  tilt (0 switches the map off, 1 is as authored, up to 4).
- **Roughness map** sets roughness per pixel. Roughness 0.5 reads the map as
  authored; lower values make the whole surface glossier and higher ones rougher, so
  the Look slider still works.
- **Height map** adds relief: white is **Height depth** pixels high (default 4, up
  to 64) and its slope shades like a normal map. A height map and the normal map
  derived from it shade identically.

Maps are data, not colour: the pack pass undoes the sRGB decode that import
applies, recovering the stored 8/16-bit values. PNG import also accepts greyscale
PNGs with a pure-gamma grey ICC profile (common on roughness maps) and decodes them
with that gamma, so their darkest values can read up to about 0.03 high; other ICC
profiles are still refused. The three maps are packed into one image (normal xy,
roughness, height) that the material reads as a fourth image. Map controls appear in
the inspector once their map is connected. Nodes that make a picture may have up to eight input ports (Merge scenes takes sixteen scenes);
a pass binds four images.

**Layered material** (`material_layers`) layers two materials of one shape: connect
two renders of the same title to **Under** (for example brushed steel) and **Over**
(for example red car paint). Over shows where the optional **Mask** input's alpha is
(everywhere without one), scaled by **Mix**. **Edge wear** wears Over away along the
Under input's edges to reveal Under: the shape's alpha blurred over **Wear width**
pixels measures how near each pixel is to an edge, and corners (where it falls
lowest) wear first. **Breakup** lets fractal noise of **Noise size** pixels and a
**Seed** carry chips further in and roughen their borders, and the paint's
thickness shades the bare surface just inside each chip. Wear 0 is clean paint;
light wear chips edges and corners; heavy wear leaves paint mainly in the middle of
strokes. Output colour and alpha mix like the inputs, so both should share a shape.

Seven animated recipes loop over four seconds as editable groups: **Chrome Shine
Sweep** (a shine travels across mirror chrome), **Glint Reveal** (rose-gold glints
flare, hold and fade), **Heat to Embers** (steel heats to embers and cools; thin parts heat first and
hotter: the title minus its own gaussian blur marks edges, corners and thin strokes,
which glow yellow-white and lead the heat, while thicker parts lag at a deep red)
**Rust Spreading** (rust patches grow over steel and recede), **Chipping Paint** (red
car paint chips off brushed steel from the edges and comes back, through Layered
material),
**Paper Burn** (embossed paper burns away along a ragged noise front, with a charred
band and a glowing ember line on the edge; one Burn progress control scales the noise
so every band moves together) and **Wet to Dry** (sandstone that starts dark, glossy
and beaded with water and dries matte). The library's
catalogue adds 48 looks built from these families as data (family, colours,
reflectance, roughness, grain, brushing); their swatches render on the GPU like
saved materials, and applying one to styled text brings its whole finish, while a
family starter still changes only the family.

**Colours** repaint a patterned surface without changing its pattern: wood and oak
have dark and light grain, marble stone and veins, brick mortar plus dark and light
brick, concrete, paper and leather one colour each, weathered paper light and dark
stains, phosphor its glow. Metals take their colour from the optical response
instead. Colours are linear Rec.709, 0–1, stored as the node's `colours` (three RGB
triples; `null` keeps the surface's own colours, so older projects render exactly as
before); **Reset colours** returns to them, and choosing another surface resets them
because its colour roles differ.

**Finish and strip lights.** Three settings shape a material's surface beyond its
roughness, grain and brushing, each 0 by default so older projects render exactly
as before. **Ridges** (0–1) are long shallow undulations along the grain that tip
parts of the surface towards the light and parts away, breaking reflections into
soft bands, as on worked metal. **Imperfections** (0–1) leave the plate not quite
flat, its polish uneven from place to place, and faintly scratched a little off the
grain, some scratches catching the light and some dull. **Brush angle** (degrees)
turns the grain that brushing, ridges and wear follow. They act in the surface
shading itself, so they also apply to library looks on 3D text and shapes. A flat
metal face mirrors only one direction of its surroundings, so it needs something
bright there to reflect: `StudioRig::strips` is a dim room (environment 0.35) with
eight long thin strip lights in front of the surface, tilted 14 degrees, in two
groups so their reflections cover the frame. A new Material node starts as gold in
that studio, brushed, with roughness 0.15, Brush angle 65, Ridges 0.7 and
Imperfections 0.3; the Gold, Silver, Bronze and Aluminium starters and the
library's metal looks take the strips, Brush angle 65, Ridges 0.6 and Imperfections
0.3 while keeping their own roughness, grain and brushing, so their named finish
(Polished, Satin, Matte, Brushed) stays. Projects saved earlier keep the studio
and finish they were saved with. Library samples of strip-lit metals are still
rendered in the plain studio, because on the round sample the strips show as a
small striped patch. Both are sized by the material's **Scale**, like its other textures (drawn for the default of 180 pixels), so a material applied in a larger frame, where Scale is larger, keeps the same look.

**Reflect the shot** (material inspector) connects the footage behind the layer to
the material's optional **Environment** input, so the surface sits in the shot
instead of a studio: metals reflect the footage with their own colour and Fresnel
response, roughness picks a blurred copy (a six-level box pyramid from half
resolution down, blended between levels), and dielectrics such as wood or leather
take their diffuse light from the shot's average colour. The shot stands in for the
world behind the camera: it is mirrored about the layer's position and shifted along
the reflected direction, so bevels pick up surrounding footage, and Reflection
motion slides it. **Shot reflection** (0–1, default 0.6) blends the studio's
reflections with the shot's; 1 is a pure mirror of the footage, which can vanish
into an evenly lit plate, and 0 is the studio look exactly. Environment strength
0.65 (the default) shows the shot at its own brightness. **Use studio** disconnects
it. Area lights still add their highlights. This is image-based 2.5D shading, not
ray tracing.

A **Light rig** node holds lights as a shared object: the studio environment, its
rotation, ambient light and up to eight area lights. It produces no image; its output
only connects to a **Lights** input (port kinds are checked, so a rig cannot feed an
image input and cannot be the composition output, and viewing it explains that).
A Text surface's optional **Lights** input replaces the surface's own rig with the
connected one, so several titles share one set of lights: moving a light, in the
inspector or by dragging its guide in the viewer, relights every connected surface
and the light-following shadows and condensation coatings that read them. In the
material inspector, **Share these lights** moves the surface's lights into a new
Light rig and connects it (one undo step); **Use own lights** disconnects the rig and
keeps its current lights on the surface, so the look does not jump.

A Light rig's optional **Track** input takes an enabled Planar track. Lights with
**Follow the track** then ride on the tracked point (the centre of the track's
reference quad carried by its motion, in the same scene units as the viewer guides)
plus their own X/Y offset, which is set to zero when following is turned on, and
they turn every frame to keep aiming at the subject. Dragging such a light in the
viewer edits its offset. The rig reads the track as data only, so footage under the
track is not decoded to light a title. Track a lamp, a window or the sun through a
shot and its light moves with it.

**Keyed colours and lights.** A Text surface's pattern colours and every light's
colour, intensity, position and rotation can be keyed. A colour or a position is
keyed as a whole: one key holds all three channels (a *track*), blended linearly by
default; a constant stays a plain `[x, y, z]` array in the project, and lights saved
before tracks existed (plain arrays and a plain intensity number) load unchanged.
In the inspector each colour, position and rotation row has the usual previous key,
key diamond and next key buttons; editing an animated value at the playhead sets a
key there, and dragging an animated light's guide in the viewer keys its position.
Keying a family's own colours first copies them, and **Reset colours** removes the
colour keys. Track keys show on the timeline with other keys and move, duplicate
and delete with them; removing a track's last key keeps its value. Following lights
add their keyed offset to the tracked point. **Match the shot** keys the key light
at the playhead when its properties are animated and replaces them otherwise.

Commands address these by path: `set_track_key` with `track` = `colours.0`..`colours.2`
(linear RGB 0–1) or `studio.lights.N.position`, `.rotation` (degrees) or `.colour`
and a `[x, y, z]` value; `set_key` with `parameter` = `studio.lights.N.intensity`;
`remove_key` with any of these paths. Every key is validated against the same bounds
as the constant values.

**Match the shot** (Light rig, or a surface's own lights) renders the shot behind
the surface at the playhead in the background: the surface's Environment input, else
an Environment of any surface the rig lights, else the composition's backdrop. It
analyses that frame on a coarse grid (at most 96 cells wide): the brightest 5% of
cells, weighted by how far they exceed that level, give the light's position and
colour, and their luminance over the frame's mean gives its contrast. The key light
(the rig's second card, as in the default rig) moves there (an eighth of the shorter
side per scene unit around the frame centre, 2.5 units in front), turns to face the
subject, takes the light's colour (normalised to its strongest channel) and an
intensity that grows with the contrast (1.2–12). The environment scales to the
shot's brightness (0.65 at a mean of 0.18). Soft, even light (contrast below 1.3)
keeps a soft key above instead of guessing a direction. The result is ordinary
editable values in one undo step; a black frame is reported, not applied.

Some node inputs are **optional**: they may stay unconnected and the node then
behaves exactly as before the port existed (the Material's Environment is the
first). The node catalog lists them under `optional`. In the graph an unconnected
optional socket is drawn hollow; drag an output onto it to connect and drag its link
off the socket to disconnect; the inspector's port list offers **None**. Bypass
passes the single required input through.

With a text layer selected, **Show on my text** (on by default) previews every card in
the Materials tab on that text's own first line and font, frozen and centred, instead
of a sphere or tile; glass is shown over a checkerboard it bends. The previews render
on the GPU two at a time in the background and stay cached until the words, font or
material change.

**Save as my material…** (material inspector, or **Save…** under text Appearance)
keeps the whole look — surface, colours, finish, optics and lighting rig — under a
name in **Library → Materials → My materials**. Saved materials are `.veymat` files
in `$XDG_DATA_HOME/veylvik/materials` (normally `~/.local/share/veylvik/materials`),
at most 1 MiB each and 512 listed; unreadable files are reported, not hidden. Their
swatches render on the GPU in the background. Applying one to text that already has
a material replaces the surface, colours, finish, optics and lighting but keeps the
layer's texture scale, bevel and reflection motion; a built-in changes only the
surface family and resets custom colours. Saved materials also work as backgrounds
and foreground layers, can be renamed or deleted (projects keep their own copy), and
any material can be starred; **Favourites** lists starred built-in and saved
materials (`favourites.json` in the same folder).

**Look** is one slider from polished to matte, in the material inspector, the text
Style panel and text Appearance. It sets roughness along a curve that gives the
glossy-to-satin middle more room (0.04 at polished, 0.85 at matte) and, for unbrushed
metals, a grain that rises gently with it; Roughness and Grain stay available for
fine-tuning. It reads the current roughness back, and while roughness is animated it
says so and sets one fixed value when moved.

For gold, silver, bronze and aluminium, **Finish** offers **Polished**, **Satin**,
**Matte** and **Brushed**. Find it in the material node inspector, on a collapsed
single-material group, or under text **Style → Material**. A finish sets roughness,
grain and directional brushing; it preserves bevel, optical response and lighting.
It replaces any roughness/grain animation with constants and undoes as one edit.
Manual settings or animated roughness/grain show **Custom**. **Directional brushing**
can also be toggled separately on any metal. Tarnish and dirt remain separate effects.

**Studio lighting** exposes environment strength and rotation, ambient illumination,
and up to eight rectangular lights with position, rotation, size, colour and intensity.
The default uses the photographic HDR environment with additional cards disabled.
**Reset studio lighting** applies that default to an existing material. **Surface
response** exposes optional conductor reflection colour or dielectric refractive index.
The studio environment is prefiltered offline on Vulkan and sampled by GPU shaders
at runtime. This is 2.5D image-based shading, not scene ray tracing. The separate Shadow node provides a flat receiving-plane approximation.

Texture scale, bevel, roughness, grain and reflection motion remain editable. Wood
combines warped growth rings and fine fibres; phosphor emits textured green light,
and its preset adds adjustable bloom.

Oak has elongated pores and growth rings; marble has warped mineral veins;
bricks have staggered joints and recessed mortar; concrete has pits and aggregate;
paper has fibres (plus stains and creases in its weathered variant); leather has
irregular pebbled grain. Their height fields drive directional surface shading.
These procedural materials are available through the node registry and MCP without
loading an example or preset. User-imported material definitions are not yet supported.

**Surface Reflection** accepts the material image and a separate reflection scene,
including animated clouds or any other image branch. Curvature, mapping, rotation,
roughness and strength are editable. This is image-based 2.5D reflection, not scene
ray tracing. **Clear Glass** and **Frosted Glass Material** expose separate shape,
background-to-refract and reflection inputs. Composite the glass result over that
same background. Frosting blurs that background with a smooth two-pass gaussian
whose reach is the glass Roughness in pixels (up to 256), extending the frame's edge
pixels so a full-frame background stays opaque; refraction and dispersion then
sample the frosted image. **Sun Glints** adds deterministic,
animated star-like highlights at bright surface points; threshold, density, size,
angle and intensity control them. **Metal Patina** independently adds tarnish,
verdigris or rust, dirt, edge wear and scratches; set amounts to zero for clean metal.
All these operations remain usable independently through the node registry and MCP.

Place **Metallic Shine** after the material and before the background merge. It adds
a narrow warm-white reflection core with a softer shoulder and preserves alpha
exactly, including antialiased edges. Edit **Sweep position** keys to change direction
or speed; **Shine width**, **Shine angle** and **Brightness** adjust its appearance.
The default pass travels left to right over four seconds, resetting off-canvas.
**Legacy** is its dedicated template; **Inferno** also includes a separate
editable Metallic Shine group on the lettering.

Atmosphere presets composite over their selected input; select a transparent source
for a standalone overlay. Their **Smoke, fog and clouds** generator has editable
position, size, density, flow, detail, illumination and seed. Pale smoke and dense
soot use rising plumes; fog offers a low layer and a drifting bank; clouds use
billowing density with directional interior shading. These are deterministic
procedural volume approximations, not combustion/weather simulations or scanned
materials. Surface and atmosphere presets include native-HD editable examples and work
with the existing host-resolution sizing policies.

Particle starters are deterministic overlays made from editable ellipse, animation,
color and blend nodes. Each has 18 particles with staggered four-second lifetimes;
public controls adjust color, glow and amount. Open the group to edit individual
paths, sizes and fades or duplicate particles. They render on transparent inputs
and seek reproducibly, without simulation state. These are authored particle
compositions, not yet a general emitter with forces, collisions or a density control.
Starter presets are authored at 960 × 540. Insertion defaults to **Fit composition**:
geometry, animated positions, blur and displacement scale to the target canvas,
including native 3840 × 2160 UHD. **Fill composition** preserves proportions and
crops to cover a different aspect ratio; **Authored pixels** retains absolute units.

Starter cards play short rendered examples. Select a card for **Before / After**,
pause and frame scrubbing. **Try example** opens a complete, editable eight-second
template for every starter, and the library's **Templates** tab lists the same
templates by name. Each is designed on its own: its words (a headline such as
**Hyperion**, **Afterglow** or **Legacy**, and a small spaced-out line above it
between two rules that grow out and back), its type, its palette, its backdrop (a dark
room with a slowly moving pool of light, a lighter showroom wall for dark materials,
drifting out-of-focus lights, a lined screen, grained paper, a glowing horizon or a
landscape) and the way the headline arrives and leaves: rising letter by letter out of
a blur, coming into focus as its spacing closes, springing up in a random order,
dropping in, sliding in word by word, opening from the middle, being typed, being
revealed by a sweeping bright edge, swinging in from both ends, or drifting sideways
for the motion effects that need movement. Each template arrives, holds and leaves
within its eight seconds (twice the four-second loops of the library's effects, which keep moving throughout), so it loops without a seam. Change the words in its **Headline** node; the
small line is a node of its own. Unsaved work uses the normal save/discard/cancel
prompt. Playing an untouched example does not mark it modified; Save As creates
your own project. Everything is editable, with no external fonts or media required:
the templates use the bundled fonts.

The particle and liquid templates keep their own scenes: **Inferno** pairs
Embers with extruded reflective gold type, layered procedural GPU fire and a floor
reflection; **Toxic** pairs Fireflies with glossy green dripping letters;
**Eroded** places Dust Motes over sandstone type and a dune; **Whiteout**
combines Snowfall with crystalline lettering and mountains; **Supernova**
places Starfield over a turbulent plasma corona. **Melt** demonstrates Liquid
Shimmer on viscous pink lettering with falling droplets.
These detailed examples and all material/atmosphere/shine examples render at
1920 × 1080; gallery thumbnails remain
320 × 180. The viewer renders the full composition and displays dimensions and
zoom. Use **100%** to inspect pixels without Fit enlargement; integer zoom aligns
the image to physical pixels. Fire uses deterministic turbulent emission and
absorption layers, not fluid simulation.
Search also matches scene titles and descriptions (for example, “gold” or “drip”).
Use **Try example** for these complete compositions. **Before / After** compares
only the selected library effect; **Apply to my composition** inserts that effect,
while the scene's additional flame, material, text and drip nodes stay in the example.

Choose **Apply to my composition**, select the image for each named input, then
**Add effect**. Saved custom effects open directly at input selection.
Insertion creates independent nodes and one undo step, selects its preview, and
leaves the composition output unchanged. Use **Set as output** when ready.
Sizing preserves exact animation times and does not stretch to the composition length.
Live and headless MCP `insert_preset` accept `sizing: "fit" | "fill" | "original"`.
The Klipp adapter must supply its project dimensions and frame rate; this does not
yet implement that adapter.
Shimmer has matching endpoints at zero and four seconds; loop a four-second
composition to repeat it, or edit its keys for another duration.

**Save to library** in a group's inspector captures its current values, animation,
control defaults and wiring as a new copy. The library lives in
`$XDG_DATA_HOME/veylvik/effects` (normally `~/.local/share/veylvik/effects`).
**Export preset…** writes a portable `.veyfx` file from the library's effect
configuration view; **Import preset…** validates and copies one into your library.
Existing export files are preserved; choose a new filename to export another copy.
Preset files are limited to 16 MiB; library scans show up to 256 files within a
64 MiB read budget and report invalid entries without hiding healthy effects.

Portable presets include procedural nodes and vector text outlines. File-based
Image nodes must be outside the group and connected as named inputs; presets do
not bundle or silently depend on external image files. The versioned format and
instantiation API live in `veylvik-document`, separate from the UI. Klipp needs a
host adapter before it can use these presets; compatibility is not implemented yet.
Headless and live MCP expose **get_preset** and **insert_preset**, with explicit
input bindings, revision guards and dry-run support. `get_preset` accepts either
a group UUID or a starter ID (`prismatic_glow`, `neon_outline`, `liquid_shimmer`).
Neither tool accesses files.

Headless and live MCP also expose the material library. **materials** lists every
material an agent can apply, with `id`, `label`, `category`, `description` (not for
saved ones), `source` and `favourite`: the family surfaces (`source: family`, such
as `gold_text` or `marble`), the catalogue's whole looks (`catalogue`, such as
`chrome` or `glass_frosted`) and the user's saved materials (`saved`, id
`saved:<file name>`, read from `$XDG_DATA_HOME/veylvik/materials`; unreadable files
come back as `warnings`). **apply_material** takes `revision` (and `session` live),
a `target` and a `material` id. A Text node gets a Text surface, or its existing one
restyled, exactly as when the library is used on text (neon looks bring their glow,
glass connects its backdrop); a Text surface node is restyled in place. A family
changes only the surface kind and keeps the target's finish and lighting; a
catalogue look or a saved material brings its whole look. It is one undo step, keeps
the output and wiring, supports `dry_run`, and live selects and previews the target.

Groups add no rendering passes. Exposed controls directly reference registered
node parameters; there is no second evaluator or duplicate value storage.
MCP **apply** accepts **put_group**, **ungroup**, **set_control** and
**connect_group** through the shared command schema. **inspect** includes group
metadata, and summary inspection reports the group count. `set_control` accepts
the parameter's existing schema, including complete animated scalar curves.
Group boundary violations and invalid controls reject the entire transaction.

Scrub the timeline or play it to evaluate animation. Scalar controls can add a
key at the playhead. For animated parameters, **At playhead** edits an existing
key or inserts one at the current frame while preserving interpolation. Equivalent
rational times update the existing key without changing its stored timestamp.
These edits pause playback and remain drafts until Apply. Expanded key lists edit exact rational times and values or
remove keys. **Remove key at playhead** deletes an exact-time key; removing the
last key keeps its value as a constant. Choose Linear, Hold, Ease in/out, or Auto smooth for each animated parameter.
**Make constant here** replaces a curve with its evaluated playhead value; Apply
and undo work as for other inspector edits.
When the selected ellipse is the displayed preview, orange viewer handles edit
its center and horizontal/vertical radii. The outline follows the draft; the
rendered image updates on **Apply**. **Revert** discards the gesture, and an Apply
is one undo step. Constants remain constant; animated parameters insert or update
keys at the playhead. Handles follow viewer zoom and pan, are hidden during
playback or stale previews, and never appear in exported images.

**Affine transform** has a center handle for translation, two circular axis
handles for independent X/Y scaling, and a square handle for clockwise rotation.
Scaling along a rotated axis preserves the other axis; dragging through zero
allows flipping. The pivot stays unchanged and remains editable in the inspector.
The outline shows the transformed composition bounds, not detected image content.
**Transform** has a translation handle at the translated composition center.
These gestures use image coordinates at any viewer zoom, preserve animation
modes, and remain drafts until Apply. Pan by dragging away from a handle.

Saving uses the same atomic persistence and source-image protection as MCP.
Open, import, save-as, and export use the desktop file portal. File selection and
image loading run on a bounded background worker. Save-as preserves the original
asset resolution; frame export uses the preview root and time captured when invoked.
Saving an opened project detects changed or deleted external content before
replacement and requires reopening or saving elsewhere. This check is not an
atomic filesystem transaction against unrelated simultaneous writers.
Closing asks about unsaved document or inspector changes.

**File → Export image sequence…** opens animation export settings. Choose inclusive first/last frames,
a new folder name, and an existing parent folder through the desktop portal.
Export captures the current preview root, composition, and loaded source pixels;
it runs in the background with a progress bar and **Cancel export** between
frames. Completed frames remain in the export folder if cancelled. Cancel the
folder picker itself if it is still open. Other project edits wait until export
finishes.

| Shortcut | Action |
|---|---|
| Space | Play / pause |
| Alt+Left / Alt+Right | Previous / next keyed frame on the selected node |
| Tab | Search and add a node |
| Ctrl+F | Find and preview an existing node |
| Ctrl+O / Ctrl+I | Open composition / import PNG or OpenEXR |
| Ctrl+E | Export current preview to PNG or OpenEXR |
| Ctrl+Shift+E | Export PNG or OpenEXR sequence |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save as |
| Ctrl+Z / Ctrl+Shift+Z | Undo / redo |
| Ctrl+D | Duplicate selected node |
| Ctrl+Shift+D | Duplicate selected node and its upstream branch |
| Ctrl+Enter | Apply inspector draft |
| Ctrl+R | Reload source images |
| Q | Close |
| ? | Show shortcuts |

With **Follow system** enabled, the editor automatically detects the active Omarchy
palette or the desktop light/dark preference. Node positions are saved with the project; each drag is one undo step.
**Duplicate node** (Ctrl+D) copies the selected node with its animation and input
connections, selects the copy, and creates one undo step. The composition output
stays unchanged. Apply or revert inspector drafts before duplicating.
**Duplicate branch** (`Ctrl+Shift+D`) copies the selected node and all upstream
nodes as one undo step. Connections are remapped entirely within the copy, and
shared ancestors are copied once. Complete groups and their controls, animation, node versions, and image asset
keys are preserved; source files and loaded image pixels are shared. The copied
branch keeps relative node positions and is placed outside existing graph bounds.
The copied root becomes the preview; the composition output stays unchanged.
Copying is rejected atomically if document size, node count, or graph coordinate
limits would be exceeded.

Right-click a node for preview, rename, bypass (single-input nodes), duplication,
group controls, upstream arrangement, placement pinning, output selection and
safe deletion. Actions target the clicked node. Referenced nodes and the output
cannot be deleted from this menu; disconnect consumers first. Right-click empty
canvas for **Add node**, arrangement and fit controls. **Add node**, the toolbar
button and **Tab** share the focused searchable picker; Up/Down selects, Enter
adds and Escape cancels. The canvas menu captures its opening position before
the pointer moves into the menu.

**Copy selected nodes** in the node context menu (or Ctrl+C over the canvas) writes
a versioned selection to the system clipboard. **Paste nodes** on empty canvas
(or Ctrl+V) inserts independent copies at that location, avoiding existing nodes.
Internal wiring, keyframes, text/fonts and complete groups are preserved. Same-project
external links reconnect to surviving source nodes; unavailable or cross-project
inputs become shared transparent nodes labelled **Input: ...** for reconnection.
Clipboard data is bounded and validated before one atomic, undoable paste; the
composition output is unchanged. Copied image references retain their original
base across projects; files are not read by paste. Use Reload images or Replace
source for unloaded images. Authored resolution and animation times are preserved,
not automatically scaled. Text fields and the animation editor keep their own
clipboard handling. Cut is not yet supported.

Shift-click adds or removes nodes from the selection. Shift-drag empty canvas
box-selects nodes without panning; Ctrl+A selects all visible nodes while the
pointer is over the graph. Drag any selected node to move the selection together,
including hidden members of collapsed groups, as one undoable layout edit.
The active inspector node has a stronger outline. A plain click selects one node;
clicking empty canvas clears the selection. Manual group movement also disables
Auto arrange. Node actions target the node you right-clicked; **Copy selected nodes** explicitly
uses the whole highlighted selection.

Drag the graph background to pan, Ctrl+scroll to zoom, and use **Fit** to see
the whole graph. **Arrange** lays out connected branches as one undoable edit, treating
collapsed effects as a single stage and placing unused branches separately. It never
deletes nodes. **Layout** offers arrangement of the selected upstream branch and
session-only placement pins. Optional node strips and wires share a role-colour
legend; wires follow their source node, and selected connections appear brighter.
Unused nodes are also labelled in text. **Auto arrange** adapts spacing and fits the
view when nodes or pane dimensions change. It is a session-only view mode and
resizing creates no document edits. Dragging a node turns it off and saves the
visible arrangement together with that move as one undo step. Manual placements
remain available while Auto arrange is off. Source images load when the
project opens or an image is imported. The host budget is 1/16 of physical RAM,
clamped to 256 MiB–2 GiB. Still images count against it in full. Video and image
sequences reserve nothing when they open: their decoded frames share one
least-recently-used host cache with that limit, at most two frames per clip, so
a project can hold any number of clips. A clip's frames are released when it closes.
**Reload images** (Ctrl+R) reads all current sources in the background and refreshes
preview after every file succeeds. A failed reload retains all previous inputs;
fix the source and retry. Reload pauses playback and requires a clean inspector
draft, but does not edit the composition or history. Each replacement snapshot
has the same bound; the old snapshot remains resident while it loads.
Loaded sources retained for undo/redo also count toward that bound and survive
reloads. Reopening the project releases sources from discarded editor history.
An Image node's **Replace source…** button chooses a new PNG or OpenEXR file in
the portal. It preserves the node's identity, connections and position as one
undoable edit. Canceling or failing to decode the file leaves the node unchanged.
Selecting the same asset path refreshes its pixels without adding a document edit.
Studio opens valid compositions even if image files are missing, unreadable or
unsupported. Available images load normally; unavailable sources are marked in
the menu bar and Image inspector, so their paths can be replaced or repaired and
reloaded. Outputs depending on unavailable images report a render error; the graph
and its saved structure remain editable. This also applies to recovery copies.
Headless rendering continues to reject unavailable required inputs.
The initial UI uses English labels. A working `org.freedesktop.portal.FileChooser`
service is required for interactive file selection; failures are shown in the
window. Headless file commands remain available without a desktop service.
The viewer filters scaled images bilinearly in linear premultiplied color,
clamps sampling to the requested crop, composites transparency over a checkerboard,
and applies an SDR display transform. A previous preview stays visible while rendering, explicitly marked
when it no longer matches the requested frame.

### The Gold title's shadow

The Gold title's letters cast a shadow on the wall behind them. It is made of two nodes of
its own in the title's scene: **Shadow on the wall**, a plane that shows only the shadows
falling on it, and **Shadow light**, the light that throws them down and to the right. To
do without the shadow, select Shadow on the wall and untick **In the scene** (or set its
**Shadow strength** to 0); through MCP, `gold_title` takes `shadow: false`. Move or turn
Shadow light to send the shadow elsewhere. A shadow only shows where the wall has light to
lose, so on the darkest parts of the wall it is invisible.

A shadow catcher's **Shadow strength** now runs from 0 to 8. Values above 1 deepen a
shadow that the scene's other lights wash out: a catcher darkens by the share of light
that is blocked, and with many lights one light's share is small.

### Seeing where light lands

**Reflections** in the 3D toolbar shows the scene as a map of its lights' reflections
instead of the picture. Every surface is treated as a neutral mirror (its own colour,
texture and material look are left out), and what each light adds is painted in a colour
of its own; the light's guide and name in the viewer take the same colour, and a row of
strips counts as one light. A face with no colour on it reflects no light, which is why
it looks dark in the picture. The surroundings (the studio or a panorama) show only as a
faint grey so the form still reads. Anything composited after the scene, such as glow,
still lies over it. It is a view for working: it is never part of an export, a saved
frame or a render through the CLI or MCP. Use it with **Shine here**: find the dark
face, select a light, and click the face.

### Formats, hand-off and what is skipped

Stills may be PNG, OpenEXR, JPEG, TIFF or WebP. JPEG, TIFF and WebP are read as sRGB
(8 or 16 bit, with alpha where the file has it; an embedded profile is not applied). A
PNG that declares its coding with a cICP chunk, as frames written from video by ffmpeg
do, is read with the curve it names when that is Rec.709, Rec.601 or sRGB at full range
with Rec.709 primaries; other codings are refused.

`render_video` (and `veylvik render-video --codec`) can write **ProRes 422 HQ** in a
`.mov` (`codec: "prores"`): ten-bit 4:2:2, every frame a key frame, encoded in software,
for handing a shot to an editor that will cut and grade it further. Its file must end in
`.mov`; H.264 and HEVC stay `.mp4`. Sound is carried the same way. Values outside the
legal video range are not kept.

`codec: "prores4444"` writes **ProRes 4444 with alpha** in a `.mov`: a title, lower third
or cut-out that an editor lays over other footage. The alpha is **straight** (colour is
not multiplied by coverage), which is what editors expect from this codec; the matte
colour is not used. Every finished frame is read back from the graphics card and handed
to the encoder whole, with full colour detail, so it is slower than the other codecs
(about 13 frames a second at HD on an RTX 4080) and best kept for short overlay shots.

`codec: "dnxhr_hq"` writes **DNxHR HQ** (eight-bit 4:2:2) and `codec: "dnxhr_hqx"`
**DNxHR HQX** (ten-bit 4:2:2) in a `.mov`, encoded in software, for an Avid or broadcast
hand-off. Like ProRes they take their colour from the ten-bit 4:2:0 planes the graphics
card makes, so chroma is no finer than 4:2:0.

### HDR

Veylvik keeps one scale for all light: **1.0 is reference white**, where SDR white and
HDR's reference white (203 nits, BT.2408) both sit. Above 1.0 is brighter light:
highlights, glints, emission, the sun. HDR footage comes in on that scale: a PQ clip's
203 nits and an HLG clip's 75% signal are 1.0, so a title's white and the footage's white
match, and the SDR viewer shows HDR footage at its normal brightness with its highlights
above white. A **LUT** whose Input or Output is PQ or HLG uses the same scale.

Footage and LUTs saved by Veylvik 0.1 took HDR light with 1.0 at 100 nits (reference
white at 2.03). Opened now they keep that, so old projects look as they did; their
inspector shows **HDR white: 2.03, as before 0.2**, and one click moves them to the
standard (which makes their HDR light about half as bright). In project files it is
`colour.hdr_white: "nits_100"` (and on a LUT's `input` or `output`).

`render_video` (in Studio, Export settings under **Light**; on the command line `--hdr
pq|hlg` and `--peak-nits N`) can write HDR as well as SDR: `hdr: "pq"` for **HDR10** and `hdr: "hlg"` for **HLG**, on HEVC 10-bit, ProRes
422 HQ or DNxHR HQX (other codecs are refused with a message naming these). On the
graphics card the light is turned from Rec.709 primaries to Rec.2020 (BT.2087) and
written with Rec.2020's colour weights:

- **HDR10 (PQ)**: 1.0 at 203 nits on the PQ curve (SMPTE ST 2084), light held under the
  mastering peak (`peak_nits`, 400 to 10000; Studio offers 1000, 2000 and 4000) by
  scaling the whole pixel, so an over-bright colour keeps its colour instead of turning
  white. The file carries the mastering display (Rec.2020, D65, 0.0001 nits to the
  peak) and its **light levels measured from the frames as written** (MaxCLL, the
  brightest pixel, and MaxFALL, the brightest frame average, in nits), which screens use
  to fit the highlights to their own peak. HEVC carries the mastering display in the
  stream as well. Hardware encoders (NVENC, VA-API) write it with ffmpeg 8 or later;
  with an older ffmpeg only the software encoder (x265) does, and the measured light
  levels are not written.
- **HLG**: 1.0 at 75% signal on the HLG curve (BT.2100), scene light without the
  display's system gamma, as Veylvik reads HLG, so an HLG clip goes back out as it came
  in. Light is held under the curve's top (about 1000 nits on HLG's reference display)
  keeping its colour. HLG carries no mastering metadata; SDR screens show it sensibly.

HDR footage exported as HDR is the same picture: an HDR10 clip brought in and written
out again differs by at most two ten-bit codes. The SDR display transform (Filmic) does
not apply to HDR, and the matte is laid under as in SDR. The in-process GPU encoder is
not used for HDR.

A project saved beside its media names that media relative to itself, so the folder can
be moved or copied as a whole. When a media file cannot be found the error says it is
missing and names it; a damaged project file says whether it is cut short, not a project,
or saved by a newer version.

Nodes that cannot reach the picture at the frame being rendered are not run: everything
upstream of a Fade that is fully out, for example, including its text and shape rasters
and its footage decoding. A long timeline of layers that take turns costs what is on
screen, not what is in the project.

**Rectangle** (Add > Masks and shapes) is a filled rectangle centred on x, y with a
width, a height, a corner radius (up to half the shorter side: a pill or a circle), a
feather and a fill colour (white for plain coverage to use as a mask); the numbers are
animatable. **Repeat** (Add > Transform and distort) lays copies of its image, later ones
over earlier ones, with a fade from copy to copy. Its **Layout** is a grid (columns and rows,
up to 32 each and 256 copies in all, a step in pixels across and down), **Steps** or **Along
a path**. Steps places **Count** copies (up to 256), each one step on from the last: turned
**Turn** degrees further and sized **Grow** times again about the image's **Anchor** point,
then moved by the step, so a turn of 360 / count makes a ring, a step added makes a spiral,
and a grow below 1 makes each copy smaller. Along a path spreads Count copies over **Spread**
of the Path or Shapes node (its first shape) on the optional path input, slid along it by
**Slide** (key it and they march), each with its anchor point on the path and, with
**Orient**, turned to the path's direction; round a closed outline the last copy stops a step
short of the first. Steps and Path place every copy from a small table the node makes for
the frame; a grid renders as it always has.

A text can show a number that changes: give its typography a `number` (any animatable
value) and write `{n}` where it should appear, as in `{n}%`; `decimals` (0 to 6) sets
the digits after the point. The words are laid out afresh on every frame, so a centred
label stays centred as it counts. This is set in the project file or through MCP; the
inspector has no control for it yet.

A video is encoded in parts of 240 frames, each a file of its own in a hidden folder beside
the output (`.NAME.veylvik-parts`), with a record of the parts finished; the parts are
joined at the end without encoding again, then labelled, given their sound and published
as one file, and the folder is removed. If Veylvik or the machine stops during an export,
the folder stays: exporting again to the same file with the same composition, settings and
build keeps the finished parts and goes on from the first one missing, so a crash costs at
most one part. Parts made for another export (a changed composition or setting, another
encoder, another build) are thrown away rather than joined in. Cancelling removes them.
`render_video` takes `timecode` (`HH:MM:SS:FF`), written into the file as its start so
an editor can place the shot; with it the export uses the staged encoder. A video whose
frames are unevenly spaced says so when imported: each frame is shown at its own time,
and only the composition's rate is the average. The headless server's `render`,
`preview_image` and `measure` take either `ticks` and `rate` or a `frame` number, as the
live server does. **Shadow**'s Lighting input is optional: without it the manual offset is
used.

### Working directly in Studio

New things join the picture when they are added, so the viewer can stay on the
composition. A node with one input (a key, a blur, a grade) goes in line after the
selected node: whatever read the selection now reads the new node, and if the
selection was the composition's output the new node becomes the output. Imported or
pasted media takes the place of the empty starting background when the composition
still has one, under everything made so far; otherwise it is laid over the present
output with a Merge. Nodes with several inputs, and anything added inside an effect
group, are placed beside the graph and shown on their own, as before. Each is one
undo step.

A text moves by dragging anywhere on it, not only by its border or centre cross;
a double-click on it still edits the words, and dragging outside it pans the view.
One click on a material in the library puts it on the selected text or shape (a
second click on the same card does not apply it again). **Reset view** restores
exposure, channel and filtering and also re-fits the picture. While the viewer shows
the selected node it goes on showing whichever node is selected; its label reads
Composition output, Selected node, or Viewing with the node's name when it is held on
another one. Slider rows and animation tracks name settings in words (Clip black,
Shrink (px)) and keep a unit only where it says something. An empty composition says
where to begin on the picture itself.

## Composition and rendering

**Display transform.** A composition's `display` setting decides how scene-linear light
becomes SDR values in the viewer, in PNG frames and sequences, in MCP preview images and
in exported video. **Standard** (the default) clips at white, which is exact for graphics
made in display terms. **Filmic** applies an ACES-style tone curve (the ACES 1.0 reference
rendering with the sRGB output transform, in Stephen Hill's fitted form): highlights roll
off smoothly instead of clipping, which suits HDR and camera log footage. It also maps mid
grey 0.18 to about 0.11 on screen, as ACES does, so footage usually wants a little
exposure. The graph itself and EXR output always stay scene-linear; the transform is
applied only at those SDR boundaries. Change it in **File → Composition settings…**, with
**View → Filmic display (ACES-style)**, or with the `display` command over MCP; each change
is one undo step, and projects without the setting are Standard.

Projects are versioned JSON containing nodes with stable UUIDs, named input
ports, and an output node. Validation, editing, and saving share a 16 MiB limit
measured as canonical pretty-printed JSON, preventing edits from exceeding the
format’s load limit. Undo/redo retains at most 64 snapshots and 128 MiB of serialized
snapshot data across both directions, dropping distant history first. Hosts may
request a smaller history budget. This accounting excludes allocator overhead
and the current document; it is not a whole-process RAM limit. MCP inspection
includes retained history statistics. Supported operations:

| Operation | Inputs | Parameters |
|---|---|---|
| Solid | none | Straight linear RGB plus alpha; converted to premultiplied pixels |
| Noise | none | Seed and cell size, 1–8192 pixels |
| Gradient | none | Animated start/end coordinates, linear or radial grayscale ramp |
| Metallic shine | image | Alpha-preserving specular streak; animated position, width, angle and brightness |
| Shadow | image, lighting | Shadow-only premultiplied output; manual offset or enabled material area lights; merge behind the source |
| Text surface | image | Nineteen procedural materials; bevel, grain, texture scale, roughness and lighting |
| Smoke, fog and clouds | none | Five transparent atmospheric volume styles with editable density and motion |
| Procedural fire | none | Layered turbulent flame emission; seed, position, size, evolution, intensity and turbulence |
| Fractal noise | none | Smooth grayscale noise; seed, scale, octaves, roughness, evolution |
| Exposure | image | −32 to +32 stops |
| Transform | image | X/Y translation in pixels, bilinear sampling |
| Displace | image, map | Animated X/Y strength in pixels; red/green map channels, alpha-weighted |
| Blur | image | Box radius, 0–256 pixels, rounded to an integer |
| Grow/shrink mask | image | Signed alpha radius, −256 to +256 pixels; square neighborhood |
| Combine masks | mask, other | Union, intersect, subtract, or exclude soft alpha coverage |
| Colorize | image | Straight HDR low/high colors mapped through luminance and source alpha |
| Merge | background, foreground | Premultiplied foreground-over-background |
| Image | none | Asset key; native image size, top-left anchor, transparent padding |
| Affine | image, path (optional), parent (optional) | Translation, signed X/Y scale, clockwise rotation, pixel-space pivot; travel along a path, move with a parent transform |
| Ellipse | none | Center, X/Y radii, and radial feather in pixels; fill, stroke (own colour), dashes and trim |
| Channel mask | image | Convert luminance, red, green, blue, or alpha into white mask coverage |
| Mask | image, mask | Multiply premultiplied image by mask alpha; ignore mask RGB |
| Path | none | Vector contours (closed outlines or open lines), fill rule, fill, stroke, dashes and trim |
| Shapes | none | Up to 64 shapes in one node, each with fill and stroke colours (HDR), trim and opacity, laid first to last |
| Growth | none | Branching lines that grow over time: generations, branches, spread, jitter, bend, taper, a keyable Growth |
| Blend | background, foreground | Blend mode and animated opacity |

Scalar parameters accept constants or `linear`, `step`, `smooth`, and `monotone` keyframes.
Auto smooth (`monotone`) uses cubic Hermite interpolation with shared weighted
harmonic interior slopes and adjacent secant slopes at the ends. It carries
velocity through intermediate keys, flattens at reversals and plateaus, and stays
between neighboring key values. Two keys produce a linear segment; values hold
outside the authored range. Time differences are computed exactly before float
conversion, including near the timestamp limits.
Step holds each value until the next exact key time. Smooth applies cubic
smoothstep (`3t² − 2t³`) within each interval, easing in and out without
overshooting the endpoint values. Curves contain 1–4096 keys. A project file writes
eight or more plain keys an equal number of ticks apart (a sampled camera path, a
solved camera) compactly, as `{"from": time, "every": ticks, "values": [...]}`, a
fifth of the size of the list; both forms are read and mean the same keys. Outside
the key range they hold the nearest endpoint.

A scalar can instead follow an **expression** (`{"kind": "expression",
"expression": "..."}`, at most 1000 characters and 256 steps): numbers (`1.5`,
`2e3`), `time` (seconds), `frame` (time × the frame rate), `pi`, `tau`,
`+ - * / %`, `^` (power, right-associative; unary minus binds looser, so `-2^2`
is −4), parentheses, and the functions `sin cos tan asin acos atan atan2 sqrt abs
floor ceil round fract sign exp ln log10 pow min max clamp mix step smoothstep mod
noise random radians degrees wiggle`. `noise(x)` is smooth gradient noise in −1..1, zero at
whole numbers; `random(x)` is a repeatable value in 0..1 that changes at whole
numbers (`random(frame)` flickers per frame). `wiggle(frequency, amount, seed)` is a smooth
wandering shake over time, about `frequency` turns a second and never more than `amount`
either way, another wander for another seed: `100 + wiggle(2, 30, 1)` on a position drifts
it round 100, and different seeds on x and y keep them from moving together. A link `[Node].parameter` reads
another node's animatable parameter at the same time, after its own keys or
expression; it may name the node by a unique label, and is stored by node id, so
renaming keeps it. Up to 16 links per expression and chains up to 16 deep;
loops, unknown nodes or parameters, and removing a node an expression reads are
refused with the reason. Links follow the nodes they read when nodes are copied:
a library effect placed in a project, or nodes pasted, read each other's copies.
The result is kept within the parameter's range; a
result that is not a number (such as `1/0`) is an error for that frame. An
expression has no keys: setting a key is refused until it is removed. Render
plans include the nodes that expressions read, so changing them re-renders, even
when they are not connected. In Studio, a parameter's `...` menu offers **Use an
expression**, **Link to a parameter** (or **Add a link**) and **Remove expression**
(keeping the value at the playhead); the row then shows the formula with node
names and its current value. Input boundaries are transparent
black. Image dimensions are 1–8192 per axis, subject to GPU limits and budget.
Affine transforms scale around the pivot, rotate clockwise, then translate;
integer coordinates address pixel centers. Negative scales flip the image and
scale magnitudes below 0.000001 produce transparent output. Ellipse feather is
the width in pixels of the soft edge, centred on the outline (half inside, half
outside) and at least 1 pixel. It is measured along the smaller radius, so it is
not an exact signed-distance feather on noncircular ellipses.
Zero ellipse radius produces transparent output. All these scalar controls can
be animated, and their registry supplies both inspector bounds and MCP schemas.

Intermediate images use scene-linear Rec.709 premultiplied RGBA32F. Values above
one are preserved. PNG export unpremultiplies, clips to SDR, and applies sRGB
encoding; it is not an HDR delivery format or a tone mapper.

The compiler validates the entire graph, prunes unreachable nodes, and assigns
explicit compute passes and reusable image-buffer slots by last use. It visits
input branches in depth-first port order, keeping independent layers close to
their consumers instead of scheduling by UUID. Traversal is iterative for deep
graphs; this is a deterministic heuristic, not a minimum-memory optimizer. Blur
(box or gaussian filter; gaussian uses sigma = radius / 3 so the radius stays the
visible reach) lowers to horizontal and vertical passes, with transparent boundaries.
Lens blur boosts colour above its luminance threshold by 1 + highlights × (luminance −
threshold), then gathers over a disc on a golden-angle spiral of up to 400 samples;
when the disc is larger than the sample count, the image is first box-filtered to the
widest spiral gap, so even a single-pixel light spreads into a solid, evenly lit disc.
Discs up to about 11 px gather every pixel exactly. With a depth input (red channel),
each pixel's disc is radius × |1 − focus / depth|, capped at radius (depth ≤ 0 is
infinitely far); the box prefilter follows each pixel's own disc, and the gather
samples within it, counting a nearer sample only when that sample's own disc reaches
the pixel, so in-focus foreground keeps a sharp edge over blurred background (blurred
foreground does not spread past its silhouette). Material bevels are the gradient of
the coverage blurred with a gaussian (sigma = 0.35 × bevel) in two passes before
shading, so corners and acute vertices stay round. The
horizontal pass shares 64-pixel rows and their halo in 2 KiB of workgroup memory;
radii up to two pixels use direct sampling. Summation order stays unchanged.
Intermediate pixels stay on the GPU;
export reads back only the final image. `render_gpu` instead returns an immutable
GPU frame, reading only a four-byte finite-value status flag. Held frames count
against subsequent render budgets and are never recycled as intermediates.
`read_frame` explicitly downloads one, including its requested crop. A GPU
consumer must retain the frame until its submission finishes. One device and queue own all resources.
Completed source buffers retain immutable image identities while idle in the
existing pool, avoiding repeated uploads during animation. Aliased asset names
sharing one image also share one upload and budget allocation. Ordinary buffer
reuse clears source identity; trimming or memory pressure may evict it. Resource
statistics report source uploads, bytes uploaded, and source-content reuse.
The render budget covers declared GPU image buffers, readback,
uniforms, and each unique source image upload; it does not measure driver overhead
or bound total process RAM. `check` reports graph working bytes before source
uploads and also checks the reachable image inputs against the combined budget.

The renderer receives immutable `ImageInputs` from its host and never opens files.
Hosts can also insert a completed `GpuFrame` with `insert_gpu`. The image node
reads its buffer directly, using the frame's crop as a top-left source view;
there is no pixel download, repacking, or reupload. GPU sources must come from
that same renderer and remain retained by the input snapshot. Their allocations
already count as held GPU memory and are not charged again as uploads. Cache
keys include immutable frame identity. `ImageInputs::byte_size` continues to
count CPU pixels only; `contains_key` covers both CPU and GPU sources. This is a
render-library boundary, not yet a Klipp connection.

External GPU producers can render into a `TextureTarget` allocated by
`Renderer::create_texture_target` on the shared device, then call `import_texture`
to capture an immutable frame. RGBA8/BGRA8 unorm, RGBA16F and RGBA32F targets are
supported. The caller specifies linear or sRGB RGB and straight or premultiplied
alpha; the GPU converts to linear premultiplied Rec.709 without clipping HDR.
Only a four-byte validation flag is read back. Foreign-renderer targets are
rejected before GPU use; later producer writes do not change imported frames.
Producer texture memory remains caller-owned, outside the buffer pool budget;
each target allocation is capped, but the host must bound aggregate producer
allocations. Submit producer writes on the shared queue before importing, and
retain the target without modifying or destroying it until import returns.
`veylvik_document::vector::PathMask` stores contours with line, quadratic,
and cubic Bézier segments and nonzero/even-odd filling. A contour ended by Close is an
outline with an inside; one left open (the next Move, or the end of the commands, ends it)
is a line, which a fill closes with a straight edge. Shape warp needs closed outlines.

A Path node draws its contours filled (**Fill**), stroked, or both. **Stroke width**
(pixels, 0 for none) draws a line centred on the outline; **Caps** end an open line flat,
round or square (reaching half the width beyond its end), and **Corners** are sharp
(mitred up to four times the width, then cut), round or cut. **Dash** and **Gap** (pixels)
break the stroke into dashes, slid along it by **Dash offset**; a dash or a gap of 0 draws
it whole. **Trim start** and **Trim end** draw only that share of each contour's length,
measured from its first point, and **Trim offset** slides that span along it: round and
round on a closed outline, stopping at the ends of an open line. Trim, width and dashes can
be keyed, so a keyed Trim end from 0 to 1 draws a logo or a line on at an even speed. The
whole drawing, stroke and trim included, names the shape in the frame and vector caches, so
each change is drawn anew.

**Rectangle**, **Ellipse** and **Text** have the same outline settings, with a **Stroke
colour** of their own (straight scene-linear RGB and opacity; a Path's mask has none). The
stroke is drawn apart and laid over the node's own fill, so **Fill** off leaves the outline
alone, and trim cuts only the stroke: the fill stays whole. A rectangle's outline starts at
its top left corner and an ellipse's at its top, both going clockwise, so a keyed Trim end
draws them on from there; a text trims each letter's outlines. A node that never strokes (a
constant Stroke width of 0) renders as it did before strokes; strokes are drawn in frames up
to 4096 pixels a side.

A **Shapes** node holds up to 64 shapes, laid over one another first to last in
scene-linear light, so colours may be brighter than white. Each shape has an outline, a
**Fill colour** and the outline settings above with a **Stroke colour**, and an **Opacity**
for the whole shape: its fill and stroke are laid together first, then the shape at its
opacity. Trim on a shape cuts its fill and stroke alike, as on a Path. Each shape's
coverage is drawn over its own box and one pass lays them all together. A shape's
animatable settings are named `shapes.N.stroke_width`, `shapes.N.trim_end` and so on (N
from 0); they are keyed in the inspector and do not yet show on the timeline. **Edit its points in
the viewer** on a shape gives that shape's points handles, as a Path's have. An imported
SVG drawing of plain colours becomes one Shapes node; one with gradients or clip paths is
still imported as a node graph. 3D text extrudes a Shapes node's outlines together.

A **Growth** node draws lines that branch as they grow: a root from x, y heading **Angle**
degrees, **Length** pixels long, forking at its tip into **Branches** children **Spread**
degrees apart (each turned up to **Jitter** degrees at random by the **Seed**), each
**Shrink** times as long and **Taper** times as thin as its parent, for **Generations**
generations (at most 2000 tips); **Bend** bows each branch. **Growth**, 0 to 1, is how much
has grown: the generations grow one after another, each branch out from its fork, so keyed
from 0 to 1 it grows a tree, lightning, veins or circuitry. It is drawn as round-capped lines
in its colour (brighter than white allowed), one part for each generation, the way a Shapes
node's shapes are.

An **Affine transform** can follow a drawn path and move with another transform. With a Path
or Shapes node (its first shape) on its **path** input, the pivot rides the path: **Along** is
the share of the path's length from its first point (key it from 0 to 1 to travel the whole
way at an even speed; a path whose contours are all closed goes round and round, an open one
stops at its ends), X and Y offset it from there, and **Turn with path** adds the path's
direction to the rotation. With another Affine transform on its **parent** input it moves with
that one: its own transform first, then the parent's, and that one's parent's (up to 32 deep),
so moving one parent carries every layer under it. Paths and parents are read as motion only;
their pictures are not made, and a transform that follows either is never shared with a twin
of the same settings. The Affine kernel samples at pixel corners while shapes are drawn about
pixel centres, so a turned layer can sit up to a pixel from where the arithmetic puts it.
`render_path_mask`
produces a GPU frame suitable for `insert_gpu` and the Apply mask node. Geometry
preparation uses Vello Hybrid on CPU; coverage rasterization uses Vulkan. The
coverage target is 8-bit, while the masked image retains scene-linear HDR color.
Paths are limited to 4096 commands, coordinates within ±32768, and dimensions up
to 4096 per axis. The Path mask node persists this geometry in the composition and exposes its
strict schema through MCP. Studio edits points and Bézier control handles directly in the selected-node
viewer, with live GPU preview, Apply/Revert and shared undo. Precision coordinates,
fill rules, segments and contours remain available in the inspector. The viewer pen draws corners with clicks and curves with drags. Close at the first
point to commit one undoable replacement or additional contour; Escape cancels and
Backspace/Ctrl+Z removes the latest unfinished point. The original mask remains
intact until the contour is closed. Right-click a viewer anchor to insert a point
after it, make it smooth or a corner, or delete it. Insertion splits the next
segment at its midpoint without changing the curve; deletion keeps at least three
anchors. These edits use live GPU draft preview and Apply/Revert with shared undo.
The viewer also offers a separate Transform mask mode: drag inside its bounding
box to move all contours, corners to scale, side handles to stretch, and the round
handle to rotate about the centre. Keep proportions controls corner scaling; Shift
snaps rotation to 15 degrees. These geometry edits retain the same Apply/Revert
workflow, and coordinate-limit violations leave the last valid shape intact.
Animate the result with an Affine node;
enable **Animate shape** in the mask inspector to keyframe its points directly.
Point and whole-mask edits author the current shape key. Matching point coordinates
interpolate linearly between keys, holding the first/last shape outside the keyed
range. The key diamond adds/removes a key, previous/next controls navigate keys,
and the selected-node timeline shows their frames. Optional neighbouring key
outlines show the previous shape in blue and next in violet. Disabling animation
freezes the current shape; Undo restores the track. Point-count/segment-type
changes and pen redraw are disabled while shape animation is enabled. Shape tracks
persist in `geometry.keys` and are available through the existing MCP geometry
schema. Tracks are bounded to 256 keys and 65,536 keyed path commands.

**Masks on a track (roto).** Connect a **Planar track** to a Path mask's **Track**
input and the mask follows the tracked surface: it moves, turns, scales and leans
with it. The shape (and its keys) is drawn against one moment, `tracked_at`
(`{ticks, rate}`; unset, the track's reference frame), and at any other moment it is
carried by the surface's motion from there. Keys still shape it on top of that
motion, so where the track drifts a key at that frame corrects it. In Studio the
viewer's point handles, Transform mask and the pen all work where the mask is seen
on the current frame and send each edit back through the track, so a mask can be
drawn and corrected on any frame; the inspector says when a mask follows a track.
The track is read as motion only: the footage under it is not decoded for the mask.
Control points are carried as points, which is exact for moves that keep straight
lines parallel and close for the gentle perspective of a tracked surface. A track
input that is not an enabled Planar track is refused, naming the mask; a frame
where the surface turns past the horizon is refused too.

**Paint** (Add > Masks and shapes) lays strokes on its image in order, for clean-up and
touch-ups. A **paint** stroke lays a colour; a **clone** stroke copies the picture from
beside it (its `offset`, in pixels), to hide a wire, a rig or a blemish with what is next
to it; a **reveal** stroke brings back the image as it came in, under earlier strokes.
Clones copy from the image itself, or from the optional **source** input when it is
wired: wire a Time remap there to copy from another frame (a clean plate). Each stroke
has points, a size (diameter in pixels), softness and opacity, and builds up to its
opacity however its dabs overlap. A stroke shows from `from` until `until` (not
included); unset, from the start or to the end. With a Planar track on the **track**
input the strokes follow the tracked surface, as a tracked mask does: they grow and
shrink with it, and a clone's source point follows too. Mixing is on premultiplied
pixels, alpha included.

In Studio, select a Paint node and paint in the viewer. The inspector holds the brush
(kind, size, softness, opacity, colour) and how long a new stroke shows: **This
frame**, **From here on** or **All frames**. For a clone, Ctrl-click where it copies
from first; the next stroke takes the offset from there, and later strokes keep it
until another Ctrl-click. A second circle shows where the brush copies from. Each
stroke is one undo step; the inspector lists the strokes, newest first, each
removable. On a tracked Paint node a stroke is drawn where it is seen and kept against
the moment the strokes are drawn against, its size too.

Strokes are spaced into round dabs a quarter of the brush apart and sorted into 64-pixel
bins of the frame on the CPU, so the GPU reads only the dabs that can reach each pixel.
A node holds up to 1024 strokes and 65,536 points; a frame may make up to a million dabs
(a very long stroke with a tiny brush is refused with words saying so).

For text already connected to the composition, **Place behind object** in its
inspector guides foreground occlusion: choose a source layer without the selected
text, outline the object over that source in the viewer, and close the contour.
The action adds a path, grow/shrink, blur, masked foreground and final merge in one
undoable transaction. Existing text, effects and scene nodes are preserved.
The outline inspector exposes edge expansion and softness in composition pixels,
View result, and Redraw over source. Redrawing reuses the setup; Escape cancels
without adding nodes. The setup uses ordinary serialized graph nodes, so it stays
editable after reopening and through MCP. The foreground overlays the whole
composition; it does not perform automatic object detection or tracking.

Vello scratch memory is separate from the
compositor buffer budget; image atlases cannot grow and intermediate layers are
disabled. `release_vector_resources` frees its persistent pipelines and scratch
resources without invalidating retained output frames. Graph renders retain up
to 16 completed vector masks within a separate 32 MiB cache limit, keyed by exact
geometry, fill rule and canvas size. These buffers count against the same GPU
buffer budget as other held frames. Animation of downstream nodes reuses coverage;
changed geometry misses the cache. Memory pressure evicts retained masks even for
non-vector renders. `vector_cache_stats` reports reuse and `clear_frame_cache`
clears both final-output and vector-coverage caches.

`veylvik-text` shapes a single horizontal directional/script run from immutable
host-supplied font bytes, using HarfRust and vector font outlines. It returns
visual-order glyph IDs, UTF-8 clusters, advances, positions, missing-glyph flags,
and an optional `PathMask`. Ligatures, kerning and combining marks remain the
shaper's responsibility. Empty and whitespace-only runs have no outline. Font
files are capped at 32 MiB, text at 4096 UTF-8 bytes, positioned runs at 512 glyphs,
and combined outlines at the path limit. It performs no font discovery, fallback,
paragraph bidi layout or bitmap/color-glyph rendering. The editable Text node
adds bounded word wrapping on top of this shaping layer.

`shape_lines` adds explicit LF/CRLF line breaks, up to 64 lines, with left,
center or right alignment around the requested baseline x coordinate. Blank lines
retain their spacing. Each line must still be one directional/script run; this
is not automatic mixed-direction paragraph layout. The 4096-byte, 512-glyph and
4096-command limits apply to the entire block. Returned `advance` contains the
maximum line advance and the first-to-last baseline distance, not ink bounds.

Use **Add → Text** for editable titles. **Edit scene text…** in the inspector
finds titles even underneath material/effect groups. Wording, font, alignment,
colour, underline, wrapping, tracking and line spacing remain editable; size,
position, rotation and horizontal/vertical scale support timeline keyframes.
Mirror and flip buttons preserve animation keys. Viewer handles manipulate the
text's source coordinates. Downstream transforms can change where that source
appears; preview the text node itself for direct source placement in that case.
The inspector keeps the wording and **Text / Layout / Transform / Style / Animation** tabs
above the scrolling controls. Sliders have precise numeric entry and individual
**Reset** buttons. Reset uses the registered default at the current frame while
preserving other animation keys; **Keys** opens detailed animation controls.
**Add material or effect…** opens Style, where choosing a material applies it
directly. Changing the material reuses its node and preserves its animation;
**Plain colour** bypasses it. **Browse effects…** opens the full effect library
after the current surface. Choosing an image fill replaces the surface and
reuses an existing fill node, keeping other effects connected.
Typing previews the draft and commits when editing finishes; drags commit after release.
**Apply** explicitly commits a draft and **Revert** discards one. Undo restores a
completed editing session. Changing text keeps connected materials and effects intact.
Double-click the selected title or choose **Edit text** for a readable editor overlay
in the viewer, with caret, selection, clipboard and typing undo. Escape or Done
leaves editing mode. The overlay is upright even when effects distort the result;
it is not a perspective-deformed caret on the final processed image.

**Layout** supports box width/height, padding, top/middle/bottom alignment and
shrink-to-fit. **Layout box** in the viewer enables a resizable box; the inspector
reports overflow. **Transform** includes a nine-point anchor, linked scales and
centre-in-frame. Viewer safe-area guides and centre snapping are optional.
**Style** separates Colour, Gradient, Material and Image/animation fills. Browsing
these tabs preserves the applied fill; explicit **Use colour fill** / **Use gradient fill**
actions replace it. Material
parameters stay in the text inspector. Attached single-source effects, including
compound groups, can be disabled, reordered, removed and adjusted inline. Shared
branches remain explicit in the node graph. Outline, shadow, glow, shine and bevel
relief have quick actions. **Saved text styles** stores typography and procedural
fills/effects in `$XDG_DATA_HOME/veylvik/title-styles`; applying one preserves wording
and position. Styles containing external image assets are rejected.

**Animation** provides typewriter, rise, scale and spin, grouped by shaped character
cluster, word, line or whole title. Entrance/exit timing, stagger and easing are
stored in the document and work in headless rendering too. Parameter diamonds
show keyed state; reset-at-frame and remove-animation are separate actions.
**Letters** (`typography.letters`) takes the place of those motions: each piece (character,
word, line or the whole text) starts at its own **Opacity**, **Moved** offset in pixels,
**Size**, **Turned** angle about its middle and **Blurred** softness in pixels (up to 256), and comes to rest over the duration, the
pieces one after another by the stagger in the **Order** chosen (first to last, last to
first, middle out, ends in, or random by a seed), with a **Movement** of even, settle,
smooth or overshoot. With an exit they leave the same way. A fading piece is drawn at its
own opacity, and a stroked text's outlines fade with their letters.
A blurring text is drawn at four blur levels, each half the one before, and a piece between
two is shared between them, so it comes into focus without a step; this costs 16 more passes
over the frame, only for a text whose letters start blurred. Its stroke fades but does not
blur.
Selected character ranges support relative size and optional font overrides;
the inspector offers bundled Sans styles for selections. Ranges follow text edits.
The text source remains one mask, so a material/effect applies across the whole title.

The searchable font picker lists **Bundled**, **System**, and **Added** fonts by
family, with a separate style selector, selected-font preview, favourites and recent
fonts. Liberation Sans regular/bold/italic/bold-italic, Hack regular, Inter
Light/SemiBold/Black, Bebas Neue and DM Serif Display regular/italic are bundled
(in a project: `{"source": "light"}`, `"medium"`, `"heavy"`, `"condensed"`,
`"serif"`, `"serif_italic"`). System fonts are discovered through Fontconfig in the background;
**Refresh fonts** picks up newly installed OS fonts without restarting Studio.
**Add font…** validates and copies a TTF/OTF/TTC font into Veylvik's own library
under `$XDG_DATA_HOME/veylvik/fonts` (normally `~/.local/share/veylvik/fonts`).
It is available to all Veylvik projects, without changing system fonts. Added
collections expose individual faces. **Use file once…** embeds a font only in the
current project. Selecting a system or added font embeds its bytes (up to 8 MiB),
so rendering does not depend on it staying installed. A project (or a script, through
MCP) may instead name an installed font, `{"source": "installed", "family": "Noto Sans",
"style": "Light"}`: the project stays small, the font is found through fontconfig when the
text is drawn and confirmed by its own family and style names (never a stand-in), and a
render on a computer without it fails naming the font and the nearest one there is. Font discovery and loading
run off the UI thread. Bitmap-only fonts are rejected on selection; named variable-font instances
are excluded from the list. The bundled fonts' licences are beside them in
`crates/veylvik-text/assets/fonts/` (Liberation: `LICENSE`; Inter, Bebas Neue and DM
Serif Display: the SIL Open Font License, `*-OFL.txt`).
OpenType feature tags are in **Font options**; language and explicit
right-to-left direction are in **Layout**. Mixed-direction paragraphs, automatic font fallback, variable
font axes and independently coloured character runs are not implemented yet.
Missing characters and excessive outline complexity produce explicit errors.

The library's **Connect into selected layer** option preserves the existing
consumers and composition output when inserting an effect; disable it to create
a separate branch. **Fill text with an image or effect** clips another independent
branch to the text alpha. That branch can be a still, animated procedural image,
or material surface. Cyclic connections are excluded. Background and foreground
placement uses the same ordinary graph, with no preset-specific text renderer.

In Studio, choose **Add → Text outlines…**, enter text with line breaks, and
choose a TTF/OTF/TTC font through the desktop picker. Conversion runs in the
background and inserts one undoable Path mask at the graph's insertion position.
Cancellation or an invalid font leaves the document unchanged and reopens the
text settings. The original font is read only.

Convert one text run into a portable composition with an explicit font:

```sh
cargo run -p veylvik-cli -- outline-text /path/to/font.ttf "Veylvik ffi Å" title.veylvik --size 64 --origin 40 100 --canvas 960 240
```

Use `--align left|center|right` and `--line-height N` for explicit line layout.
The default baseline spacing is 1.25 times font size; the native dialog provides
an editable pixel spacing. Newlines are actual characters in the text argument.

The output file must be new. `--rtl`, `--language TAG` and `--font-index N`
select run direction, language and a face within a font collection. Missing glyphs
and text without visible outlines are rejected. The resulting Path mask can be
edited or animated in Studio without keeping the source font installed. It is a
conversion to geometry, so changing the wording requires a new conversion.
Headless MCP exposes `outline_text` with the same inputs and a revision
precondition; it returns a Path operation for an explicit `apply` transaction and
does not change the document itself. Font paths resolve against the opened
composition directory.

The CLI/MCP adapter resolves image asset keys as PNG or OpenEXR paths relative to the opened
composition's directory (absolute paths also work). Save-as rebases relative paths
without mutating the live session. Save/export refuse to replace an input image.

PNG input supports 8/16-bit RGB, RGBA, grayscale, and expanded palettes. Untagged
images are interpreted as sRGB; standard sRGB tags are accepted. Unsupported ICC,
cICP, non-sRGB gamma/primaries, and animated PNG are rejected. Samples are converted
to linear light before premultiplication, preserving 16-bit precision. Input files
are limited to 64 MiB and each decoded float image to 128 MiB, also subject to the
remaining render budget. Images are reloaded for each request; there is no stale
image cache. Input orientation metadata is not applied.

## 3D scenes

3D scenes travel through the same node graph on **Scene** ports (sockets named
`scene` or `scene_N`; validation rejects images there and scenes on image ports).
The frame is the composition's: x right and y down in pixels, z towards the viewer.
Every position is an offset from where a node naturally sits, the frame centre at
depth 0 or a title's own place, so a fresh 3D object lines up with its 2D layer.
Placement (position, rotation in degrees applied about X, then Y, then Z, and
scale) and colours are tracks, keyable as whole vectors through the inspector or
`set_track_key` with `placement.position`, `placement.rotation`, `placement.scale`
and `colour`.

- **Placement** also carries **In the scene** (`placement.shown`, 0 or 1,
  keyable; use step keys): below 0.5 the thing is left out of the scene at that
  time, so an object appears or vanishes on a frame. On a 3D transform it leaves
  out everything the transform holds. It is written to the file only when used.
- **3D shape**: cube, sphere, plane, cylinder, cone, torus or **ring** (a flat
  ring facing the viewer: size x and y are its outer diameters, size z its width
  inwards, a disc when that reaches the middle), sized in pixels, with an
  optional **Texture** input (an image wrapped once round the shape and
  multiplied by its colour: round a sphere or cylinder it reads left to right
  from outside with its middle facing the viewer, for a sphere a map of the whole
  globe; where it is less than half opaque the surface is cut away, though the
  cut-away parts still cast shadows; a look takes its place), with
  detail (segments, 3–256), colour, roughness and metallic. Shapes and 3D text
  also take a finish, each setting separate and 0 by default: **Brushed** (0–1)
  makes the surface scatter light across its grain, so reflections and
  highlights stretch that way; **Brush angle** (degrees from the object's
  horizontal) sets the grain's direction; **Grain** (0–1) shows the grain as
  fine streaks of brighter and duller polish, in the environment's and the area
  lights' reflections; **Ridges** (0–1) undulate the surface in long shallow
  ridges along the grain, which is what breaks a reflection into bands on a real
  plate; **Imperfections** (0–1) add wear: the polish varies in soft blotches
  and faint scratches catch or dull the light. They stay on the surface as it
  moves and apply to the plain surface, not to a library look. The finish's
  patterns and the softening of sharply curved edges are sized for a
  1920-pixel-wide frame and scale with the frame's width, so the same scene
  looks the same at 1080p and at 4K.
- **Emission** (3D shape and 3D text, 0 to 64): the surface's colour added as its
  own light, unlit, times this value: glowing wires, lamps, and labels that read
  with no light on them. With a library Look the material shades the surface and
  Emission is not used. For words that sit in a 3D scene (names on objects), 3D
  text with a little Emission is usually better than a 2D Text on an Image card:
  it is geometry, sharp at any distance, and costs no frame-sized picture (each
  card of a whole-frame picture holds one at the frame's size, 127 MiB at 4K).
- **3D text**: extrudes the Text or Path node on its Outline input Depth pixels
  deep, front face where the 2D layer sits, turning about its own centre.
  **Bevel** (pixels, at most half the depth) rounds the front and back edges in four
  steps, or chamfers them at 45 degrees with **Round bevel** off: each outline is
  inset along its corner miters (stretched up to four times at sharp corners), the
  caps are triangulated from the innermost ring so faces, bevels and walls meet
  without gaps, and bevel normals stay smooth across gentle curves and crisp at
  corners, so metal titles catch highlights on their edges. New 3D text starts
  with a 6-pixel round bevel; projects saved before bevels keep square edges.
  Very thin strokes can fold under a bevel wider than half their width.
  **Letters** (`letters`) brings a text in piece by piece in 3D: each character,
  word or line (`unit`) is its own solid and arrives `stagger` seconds after the
  one before, taking `duration` seconds from `start` (seconds on the timeline, as
  in a Text's own animation), eased unless `ease` is off. `motion` is `fly` (from
  `distance` pixels towards the viewer; negative for away), `drop` (from that far
  above), `turn` (about its own upright axis from edge-on) or `grow`; `none`
  (the default) keeps the text one solid. A piece that has not started is not
  there; `exit` sends the pieces away again the same way. Spaces are no piece.
  It needs a Text node on Outline (a Path stays whole), and the Text's flat
  animation still applies inside each piece. Cameras and lights that aim or
  focus at such a text use its resting place, not a moving letter.
- **Image card**: any image on a flat card that covers the frame at depth 0.
  **Tint** (`colour`, linear RGB, keyable) multiplies the picture: white leaves
  it as it is, values up to 64 brighten it. **Opacity** (0–1) fades it.
- **Face** (`aim_at`, on 3D shapes, 3D text, image cards and models) names a
  camera, a light or another object the thing keeps its front turned towards,
  upright, wherever both move; the placement's rotation is then not used. A card
  that faces the camera never shows its edge. A 3D text turns as a whole. If the
  named thing is not in the scene, the rotation stays in charge.
- **Own size** (`own_size`, input image): renders everything connected to it at
  its own **width** and **height** (1–16384 pixels each, at most 96 million
  pixels together, for example a 12288 × 6144 sky) instead of the
  composition's, so a small picture costs a small picture's memory and time: a
  1024 × 1024 picture is a sixteenth of a 4K frame. Inside the branch the frame
  is the node's size, so pixel settings there are in its pixels. An Image card
  (which takes the picture's shape), a 3D shape's Texture and a scene
  Environment's Image use the picture as it is, at its own size. Anywhere else
  (any other input, the viewer, the composition's output) it is placed in the
  frame as **Fit** says: actual size (pixel for pixel, centred), fit inside,
  fill (covering the frame, the overflow cut off) or stretch; scaling down
  averages the pixels each output pixel covers, up to 8 × 8 samples, and what
  lies beyond the picture is transparent. From there on it is a frame-sized
  image and costs one. A particle sprite always takes the whole picture. Footage
  in the branch is placed for the branch's size. A branch in which nothing moves is
  rendered once and reused from the frame cache, and Own size branches do not
  count against the 256 evaluations a request may make.
- **3D transform**: moves, turns and scales a whole scene (cameras and lights too)
  about the frame centre. Bypassed, it passes its scene through.
- **Merge scenes**: combines up to sixteen scenes (nest them for more).
- **Camera**: untouched, it frames the composition exactly at depth 0, at the
  distance its focal length and sensor width imply (1920 × 50 / 36 = 2667 pixels for
  the defaults at 1080p); placement moves and turns it from there. So its
  **position counts from that home**, not from the frame: position z 0 puts the
  camera 2667 pixels in front of the frame plane, z −2667 on it, and z 700 at
  3367 pixels. The inspector shows the distance for the camera's lens and frame.
  (Every other 3D thing is placed from the frame's middle at depth 0.) **Aim at**
  names a 3D object (shape, 3D text, image card, model or figure), a 3D transform
  (the middle of what it moves) or another camera or light, that the camera keeps
  looking at, upright, from wherever it is placed and as both move; the
  placement's rotation is then not used. An object broken into pieces is looked
  at as the middle of all its pieces, so the camera follows them as they scatter;
  aim at a Marker for a steady shot. A missing object hands the rotation
  back. Lights have the same setting, and Focus on finds the same middle.
- **Particle instances**: a copy of the 3D objects on its scene input at every
  particle of the Particles node on its particles input: real geometry, lit,
  shadowed and reflecting like the scene's other solids (thin metal flakes make
  glitter that flashes as it tumbles). Each copy is Scale times the object's size,
  grows and tints with the particle's life, and with Tumble starts turned at random
  and turns at the particle's Spin. The particles may be born on a 3D object (Emit
  from: the object must be in the particles' own scene input, and shown), on an
  emitter picture, fly to a target picture and be steered by a field or obstacle
  picture, as for their own picture; those pictures are made for the scene render
  at the frame's size, and copies are born on the emitter as it is at the frame.
  At most 100,000 copies a node (on an emitter, its cells are made large enough
  that the whole picture fits).
- **Marker**: an empty point in the scene. It draws nothing and casts nothing;
  cameras and lights aim at it, a camera focuses on it and objects face it. Key its
  position to steer where a camera looks along a path; under a 3D transform it
  moves with what the transform moves. Studio shows it as a small cross in a
  circle (Guides > Points), which a click selects.
- **Volume**: smoke, mist, haze or dust filling a shape: a see-through medium the
  scene's lights shine into and through. **Shape** box fills a box **size_x** by
  **size_y** by **size_z** pixels, sphere the ellipsoid within it, ground mist lies
  on the box's bottom and thins upwards over its height. **Density** is how thick it
  is (light going 100 pixels through it is dimmed to e^-density); **Colour** is the
  colour of the light it scatters and **Absorption** the share it swallows instead
  (0 white smoke, 1 black soot); **Forward** leans its scattering the way light was
  going (up to 0.95: it glows looking towards a light, as haze in a sunbeam), 0
  evenly, below 0 back. **Noise** breaks it into wisps and clumps, **Noise size**
  pixels across at the largest, with **Detail** layers of finer noise drifting at
  **drift_x/y/z** pixels a second; **Softness** fades it in from its edges, where the
  noise eats into it (wisps at the edges, clumps inside, as clouds are shaped); **Seed**
  picks the noise. **Wisps** (0 to 1) draws the noise out into stretched filaments and
  sheets instead of puffs, as glowing gas and torn smoke are: the noise is pushed
  through itself by two coarser ones (domain warping) and folded into ridges, and the
  filaments thin out towards the shape's edge so no outline shows; it costs about
  twice the noise. **Glow** makes it give off light itself, as a nebula's gas does. With
  **Glow by thickness** (on for every new Volume) Glow is how bright the gas looks
  where it is thick: opaque gas shows Glow times its colour at any Density, thin wisps
  in proportion to how much gas the eye looks through (a slab of optical depth 0.5
  glows about 0.4 of that), so 0.3 to 1 reads well and Density changes how see-through
  it is, not how bright. Off (projects made before it) Glow is the light it gives off
  per 100 pixels whatever its density, so in thick gas the brightness comes to about
  Glow divided by Density and useful values are tiny. **Lit glow** makes the gas
  glow its own colours where the scene's lights reach it, as gas round hot young
  stars does: it rises with the light falling on it (through the gas between, so a
  cloud shades itself) and levels off at Lit glow where fully lit, so the side of a
  cloud facing its stars shines along its rims and the far side stays dark, which is
  what gives telescope pictures of nebulae their depth. It is the same in the
  viewer and path traced. For an emission nebula keep Absorption high (0.8 to 0.9) so
  the starlight it scatters, which is the light's own colour, does not grey its
  colours. **Hue spread** (0 to 1) turns the glow's hues from place to place by a
  slow noise three times the noise's size, for gas of many colours; small values
  (0.05 to 0.1) keep the colours believable, more reaches colours nebulae do not show. It glows **Glow colour** in its outskirts, **Core colour**
  further in and **Heart colour** at its very middle (by default hydrogen's red,
  oxygen's teal and a white-hot heart above 1 that blooms). The glow needs no scene light, is dimmed by the medium in front of
  it, lights nothing else, and is the same in the preview and path traced (there an
  unbiased estimate at every tentative step of the delta tracking). For a nebula:
  a large sphere with low Density, Absorption about 0.4, Noise 1, Wisps 1, Softness
  1, Coverage about 0.35 and Glow about 0.5, and a second, thick, absorbing Volume
  with Wisps in front of it as a dark dust lane. **Coverage** (0 to 1) is the share of
  its room its noise leaves gas in: 1 fills it as before, lower keeps only the densest
  clumps with clear space between them. That is what gives a flight through gas its
  depth: clouds near and far, rather than an even haze that averages out over the
  long way through. **Fine detail** (0 to 1, on for every new Volume) adds finer
  layers of its noise where the camera comes near enough to see them, each fading in
  once it is a few pixels across, so up close the gas breaks into ever smaller wisps
  (empty where thin, up to twice as dense where thick) while from afar it is
  unchanged; it is the same in the viewer, in output renders and path traced, and not
  for a volume read from a file. In space put the scene in the dark: without an
  Environment the scene stands in a studio, whose light fills any gas, so choose
  **Dark surroundings** on the Render scene (it adds an Environment that gives no
  light). A galaxy or anything glowing behind a thin nebula shines through it, as it
  would: hide it behind thicker gas or a dust lane, or fade it in. **Swirl**
  turns the noise about the volume's own y axis by that many degrees at its middle,
  less towards its rim by **Swirl falloff** (1 evenly, more only near the middle):
  the noise is drawn round into spiral arms, as a galaxy's or a swirling disk's (a
  flat sphere, its y size small, turned towards the camera; 300 to 500 degrees reads
  as a galaxy, more as a storm). Key Swirl to set the arms turning. **Ragged** (0 to 1)
  tears the volume's outline inwards (never past its shape, where its box would cut it
  off straight) with slow noise about twice the noise's largest clumps across, so a sphere or box of gas never shows as one: dense gas with little
  Softness otherwise shows its shape's smooth surface as hard, geometric edges. **Hollow**
  (0 to 0.95) empties that share of the shape from the middle out, its walls coming in
  over the last part of the way: a cavity, as young stars blow out of a nebula's heart and
  light its walls from inside, which a camera can fly into. **Arms** (1 to 8;
  0, the default, none) gathers the gas into a galaxy's spiral arms in the volume's own
  x-z plane: logarithmic spirals as tightly wound as **Arm pitch** (degrees between an
  arm and a circle round the middle, default 18: 10 to 15 wraps them round like a
  grand-design spiral, 30 and more opens them out), each **Arm width** of the room
  between arms wide (default 0.35), with **Between arms** of the gas left between them
  (default 0.15). The noise bends the arms, so they branch and fray instead of
  running as perfect curves, and they fade in from the middle, where arms cannot be
  told apart. Particles born in the volume (**Emit from**) follow the arms. A galaxy
  is a flat sphere with arms and glow (unresolved starlight), a second, thinner one
  with the same arms but narrower, turned a little about its own y axis (inside a
  Transform with the galaxy's placement) and absorbing only, for the dust lanes along
  the arms' inner edges, and particles born on the arms for their stars, clusters and
  pink star-forming knots (a third arm volume of density 0 with low Coverage gives
  their clumps). **Preview steps**
  (default 64) and **Final steps** (default 128) are the steps along each pixel's ray
  through the volumes in the viewer and in output renders, 8 to 512; the most any
  volume in the scene asks for is used. Each volume is stepped on its own stretch of
  the ray: gas that only dims light is stepped more coarsely the thinner it is (at
  least 16 steps), glowing gas gets all its steps however thin it is (it is seen all
  along the ray), dense gas is stepped finely enough that no step dims the light by
  more than about a third, and a step stops at a volume's edge. The steps grow with
  their distance from the camera, as what they cover shrinks on screen: fine right in
  front of the lens when flying inside a large volume, about even through one seen
  from afar. A light's way through the gas (shadows inside it, Lit glow, and how much
  gas dims particles) reads a coarse baked copy of each noisy volume, made again when its
  shape, noise or drift changes: shadows in gas are soft, so it shades as the full
  detail would at a fraction of the cost; what the camera sees is the full detail.
  How much gas lies between each part of a volume and the sky and the first three
  lights is worked out once a frame into a coarse light grid (about two million cells
  shared by the volumes), which the camera's steps read; further lights are traced. The
  noise's random values come from a repeating table the card blends itself. Render
  scene's **Volumes at half resolution** steps the volumes at half the resolution and
  brings them back up along objects' edges (about four times faster; stars, particles and
  objects stay sharp). Every pixel samples the middle of its steps, so a moving camera shows no
  grain sparkling through the gas. Rays are walked in stretches of 128 steps, one
  dispatch each, keeping where each ray is: the graphics card turns to other programs
  (the desktop) only between groups of its threads, and a whole ray walked in one go held
  it for tens of milliseconds, so the desktop stuttered while volumes rendered. Fine
  detail layers shorter than a few steps are
  left out where the steps are that long, for the same reason. Path tracing does not
  step. Particles filmed in a scene (its **Scene** input wired, With the
  camera off) are dimmed by the scene's volumes in front of them, each by how much of
  the gas lies between it and the camera: behind a slab they show as much light as
  comes through it, inside it part of that, in front of it all of it. The gas is
  measured at half resolution along each camera ray (where it begins, its middle and
  its end, and how thick it is), so a particle in front of a sharp gas edge may take a
  little of it. Particles do not light the gas. The inspector's **Start from a look** sets every setting for
  Ground mist, Sun-shaft haze, a Smoke puff or Dust, scaled to the frame and keeping
  where the volume is. Lights shine through it and objects shade it, so light shafts
  show through haze. In the preview each pixel's ray steps through the volumes up to
  the nearest solid (64 steps), lit by every light through its shadow map and dimmed
  on the way to it, with light scattered many times approximated (as real-time
  cloud renderers do) so its brightness agrees with the path tracer's; there the
  volume does not shade solid objects or show in reflections. Path traced it is
  exact: rays are scattered and absorbed where the medium is (delta tracking), light
  scatters many times, and the volume shades objects behind it from the lights and
  is seen in reflections and through glass. At most 64 volumes a scene; a keyed
  drift speed applies to the whole time so far, not from the key on.
  In Studio's viewer (and the playback it prepares) a volume with Noise is drawn the
  quick way: its density is baked into a grid of voxels shaped like its box, about as
  fine every way and no finer than half its finest noise layer (all volumes' grids
  together at most 32 million voxels, 128 MiB, counted in the GPU budget and let go
  when memory is short), baked again only when its shape, noise or drift changes, and
  each step of a ray reads the grid instead of working out layers of noise. That is
  several times faster (a wispy nebula: about 13 ms a 1080p frame against 75), and the
  finest wisps are a little softer. Output renders (export, render queue, command
  line, MCP, a host's clips) and path tracing always work the noise out in full, so
  what is exported is exactly what it was. While something is being dragged in the
  editor (the playhead, a slider, the 3D view) the viewer also steps through the
  volumes at only one pixel of each 2 x 2 block and brings that back up to every
  pixel, keeping to the edges of the solids by how far away they are: about twice as
  fast again, a little softer, and the full picture comes back when you let go.
  Frames that play or are prepared for playback are never drawn that way.
  **File** fills the box with a density grid from a NanoVDB file (.nvdb), made in
  Blender, Houdini, EmberGen or with OpenVDB's tools (`nanovdb_convert` turns a .vdb
  into one), in place of the volume's Shape and Noise: the grid named `density`, else
  the first grid of plain 32-bit floats, one frame. Files saved with Zip or Blosc
  compression, or with quantised values (Fp4 to FpN, Half), are refused with a
  message: save them uncompressed as floats. The grid is stretched over the box, so
  give the box the file's proportions (choosing a file in Studio does that, keeping
  the box's width; **Fit the box** does it again). Grids larger than 256 voxels a side
  are averaged down by whole voxels to fit, and the file may be at most 2 GiB. Its
  densities multiply **Density**; the glow's colours (Glow colour, Core colour, Heart
  colour) follow how dense it is rather than how far in. It is drawn the same way in
  the viewer, in output renders and when path traced, and particles in the scene are
  dimmed by it as by any volume. Like any file a project reads, it is checked against
  the project's folder when the project is not trusted.
- **Flutter**: waves through everything on its Scene input, as a banner or a
  sheet of cloth moves in wind. Waves travel along each shape's own x, left to
  right, swinging its surface out of its plane by **Amplitude** pixels, a crest
  every **Wavelength** pixels, moving at **Speed** pixels a second, with a
  smaller ripple crossing them. **Pinned** 1 holds the shape's left edge still
  (a flag on its pole) and lets the swing grow to the free end; 0 moves it all
  alike. Shapes are bent where they are built, so the render, shadows and
  particles born on them (Emit from) or gathering onto them all follow the folds,
  and normals are worked out from the bent surface, so the light runs along the
  folds. A plane or image card that flutters is cut into a fine grid to bend
  (a plane by its Detail, at least 24); other shapes bend at their own vertices.
  A Flutter inside another keeps its own waves.
- **Fracture**: breaks every shape, 3D text, figure and earlier piece on its Scene
  input into closed pieces, shaded like what they were cut from, the cut faces
  too. **Split** *pieces* cuts each solid into about **Pieces** (2 to 512)
  irregular shards: Voronoi cells round points scattered inside it by **Seed**,
  each clipped out of the solid plane by plane and its cuts capped. *Letters*
  breaks a 3D text into its letters: every outline that stands alone with the
  holes inside it (the dot of an i is a letter of its own). *Letters then
  pieces* does both. **Impact** x, y, z (pixels from the solid's middle, in its
  own frame) and **Focus** (0 to 1) gather the cracks: small shards near the
  impact, large ones away from it. The pieces stay where they were, so the
  solid looks whole until a Rigid bodies node moves them; the same solid cut the
  same way is cut once and kept. Image cards, models, splats and shadow catchers
  pass through whole. A solid that is not closed stays whole. **Inside look** gives
  the cut faces a look of their own: **Inside colour**, **Inside roughness** and
  **Inside glow** (their colour added as light: glowing or molten cracks); each
  piece is then drawn as its outside and its cut faces, and moved as one. A piece
  broken again keeps its earlier cuts as cut faces.
- **Rigid bodies**: from **Start** seconds on, the shapes, 3D texts, figures and
  pieces on its Scene input move as solid bodies: they fall under **Gravity**
  (pixels a second, every second, downwards), collide with each other, slide,
  bounce and come to rest in piles. Before Start they move as their scene says
  (key a title flying in); at Start each sets off with the speed and turn it had
  just before. **Bounce** is about the share of its speed a body keeps when it
  hits something, **Friction** how hard bodies grip what they slide over (0 is
  ice), **Drag** the share of their speed the air takes each second. **Floor**
  adds an endless floor **Floor offset** pixels below the frame's bottom edge.
  The scene on the optional **Colliders** input is drawn as part of the scene and
  hit but never moved: planes, image cards and boxes are met exactly, an even
  sphere as a ball, a model as its box, anything else as balls inside it; keyed
  colliders move and push bodies as they go. **Burst** throws bodies away from
  burst x, y, z (pixels from the frame's middle at depth 0) at up to that many
  pixels a second at Start, half of it **Burst reach** pixels away; **Spin** sets
  each turning at up to that many degrees a second (**Seed** picks the
  directions). Each body touches things through up to **Detail** balls (4 to
  256) filling it, with one at each outer end its inner balls fall short of (its
  corners and tips); more follow its shape
  more closely and cost more. The settings are read once, at Start; keys on them
  are not followed. The simulation is worked out on the CPU in fixed steps
  (position-based rigid bodies: at least 960 small steps a second, more when
  things move fast), recorded 60 times a second and read back between records,
  so the same setup always moves the same way, at any frame and in any order;
  it is worked out once and kept (eight setups at a time), and any change to a
  node that feeds it starts it again. The first look at a late moment takes the
  longest: about 200 pieces cost roughly one second of work for each second
  simulated, shared over the processor's cores (the result is the same whatever
  the number of cores). Bodies that stay still a moment while touching something rest
  until something moving reaches them. At most 2048 bodies and 300 seconds of
  simulation. Image cards, models and splats are left where their scene puts
  them. **Bake** (in the inspector; the project must be saved) works the motion out
  over the whole composition and writes it beside the project as
  `PROJECT.NODE.veyrigid` (the motion of every piece sixty times a second, with where
  each piece set off); the node then reads it instead of simulating, so an approved
  break stays exactly as it is in later versions of Veylvik. The bake is used only
  while it fits: as many pieces, each setting off where it did. Change what is
  broken or how, and it is set aside (the inspector says so) and the pieces are
  simulated until baked again; a bake that cannot be read is simulated too.
  **Simulate again** stops reading it and leaves the file where it is.
- **Cloth**: from **Start** seconds on, the planes and image cards on its Scene
  input are sheets of cloth (a card keeps its picture, a plane its colour, look
  and texture). Before Start they are as their scene says; at Start each point
  sets off with the speed it had just before. **Pin** holds points still: none
  (the sheet falls), the top edge (a curtain), the top corners (a sheet on a
  line), the left edge (a flag), the four corners, or every edge (a drum skin).
  Pinned points follow the sheet's own keys, so a moving pole carries its flag.
  **Gravity** pulls down (pixels a second, every second). **Stretch** (0 to 1) is
  how much the threads give, **Bend** (0 silk to 1 card) how stiffly the sheet
  resists folding. **Air** is how strongly the air pushes on the sheet's faces: a
  face meeting the air straight on at 1000 pixels a second (in a 1920-wide frame)
  loses that share of its speed a second, and the push grows with the square of
  the speed, as real air's does, with three tenths of it along the faces (what
  makes a flag stream out). Air slows a falling sheet and lets the **Wind**
  (x, y and z, pixels a second) blow it; **Gusts** (0 to 1) make the wind come
  and go in patches that drift across the sheet (**Seed** picks them). With
  Gravity 3000 a wind of about 1400 leaves a flag drooping and about 2800
  streams it out. **Drag** takes a share of its speed each second whatever its
  shape. The sheets drape over and slide on every other solid in the Scene
  input and the scene on the optional **Colliders** input (which is drawn too):
  an even sphere as a ball, a model as its box, everything else by its surface,
  moving as their keys or a Rigid bodies node before it say. **Friction** is how
  hard the cloth grips; **Thickness** (pixels) how far it keeps off surfaces and,
  with **Keep off itself**, off its own folds. **Floor** adds an endless floor
  **Floor offset** pixels below the frame's bottom edge. **Detail** (8 to 160) is
  the points across a sheet's longer side (in proportion across the shorter):
  more fold finer and cost more. Put a ground plane on Colliders, not on the
  Scene input, or it becomes cloth too; use two Cloth nodes for sheets that need
  different settings. The settings are read once, at Start. The simulation is
  worked out on the CPU (position-based steps, at least 1200 a second, more when
  the cloth moves fast), recorded 60 times a second and read back between
  records, so the same setup always moves the same way; it is worked out once
  and kept (eight setups at a time), and any change to a node that feeds it
  starts it again. A 48 by 48 sheet costs about half a second of work for
  each second simulated. At most 65,536 points in all, 300 seconds, and 1 GiB of
  records. Particles pass through cloth. **Bake** writes the motion beside the
  project as `PROJECT.NODE.veycloth` and reads it from then on, while it fits
  (as many sheets, as finely cut, each setting off where it did); otherwise the
  sheets are simulated again until baked again.
- **Fluid**: from **Start** seconds on, the closed solids on its Scene input
  (shapes other than planes and rings, 3D texts, pieces) are liquid, drawn as a
  smooth surface in the solid's own colour, material or look (a gold look gives
  molten gold; a glass look, path traced, clear liquid). **Source** *fill*: each
  solid turns into its own volume of liquid at Start and sets off with the speed it
  had; *pour*: each solid pours liquid out of itself at **Rate** droplets a second
  for **Pour for** seconds, leaving at **Pour x, y, z** pixels a second, and moves as
  its keys say (a moving spout), its own shape left out of the picture. The liquid
  is droplets **Droplet** pixels apart (2 to 200): smaller is finer and costs far
  more (half the size, eight times the droplets). **Gravity** pulls down (pixels a
  second, every second). **Viscosity** (0 water to 1 honey) is how much each droplet
  takes its neighbours' speed; **Cohesion** (0 to 1) how strongly the surface holds
  together (high values bead like molten metal); **Friction** how hard the liquid
  clings to what it flows over, which is what keeps a pool from spreading as thin
  as a film. It flows over and round every other solid in the Scene input and the
  shapes on the optional **Colliders** input (an even sphere as a ball, a model as
  its box, everything else by its surface, moving as their keys or a Rigid bodies
  node before it say; a solid on Colliders is an obstacle, never liquid). **Floor**
  adds an endless floor **Floor offset** pixels below the frame's bottom edge.
  **Smooth** (0 to 8) is the rounds of smoothing on the surface. The simulation is
  position-based fluids on the CPU (each droplet's crowding measured over its
  neighbours and corrected three rounds a step, at least 120 steps a second, more
  when it moves fast), recorded 60 times a second and read back between records,
  so the same setup always moves the same way; it is worked out once and kept
  (eight setups at a time), and any change to a node that feeds it starts it again.
  About 27,000 droplets cost one to two seconds of work for each second simulated;
  each moment's surface is built once and kept. At most 262,144 droplets, 300
  seconds and 1 GiB of records (each droplet kept to a quarter pixel). Particles
  pass through liquid. **Bake** writes the motion beside the project as
  `PROJECT.NODE.veyfluid` and reads it from then on, while it fits (as many
  sources, each where it was when the liquid let go, the same Droplet); otherwise
  it is simulated again until baked again.
- **Light**: point, spot (cone and softness), sun or **area**, pointing along −z
  before rotation (a sun is parallel light: where it stands changes nothing, only its
  rotation or its Aim at, so an unturned sun lights everything from the camera's side), or at its **Aim at** object, marker or 3D transform from wherever it is placed (a row
  of strips turns as one, about the row's middle; aiming is worked out after the
  whole scene is put together, so it holds under 3D transforms). An area light is a glowing panel of Width by Height pixels
  (a soft box or strip light): near a surface it lights it unevenly, and glossy
  surfaces show its reflection as a soft-edged shape. Its intensity is the
  panel's brightness. Both its light on matte surfaces and its reflection are the
  panel's true share of the surface's lobe, worked out exactly for a rectangle
  (linearly transformed cosines, as the 2D materials light their studio strips),
  so a small panel on a rough or sharply curved surface is a faint sheen and the
  preview agrees with the path tracer. On a brushed surface the reflection is
  bent across the grain. With **Strips** above 1 (up to 32) the panel is split along its
  width into that many strip lights, a row of studio strips from one node;
  **Variation** (0–1) makes them uneven (lengths 0.5–1.5 times the even share,
  gaps up to half a share, heights and brightness up to ±40%, tilt up to ±4
  degrees) and **Seed** picks the arrangement, the same every time. With no
  variation the strips tile the panel exactly. **Feather** (0–1) fades the panel towards its
  edges over that share of its half size, as a softbox's diffuser does: its
  reflections then have soft edges instead of the hard rectangle of a bare panel
  (at grazing angles a glossy floor keeps a reflection sharp from side to side, so
  an even panel shows there as a block). It changes the reflection, not the light
  the panel spreads. **Reflections** (0–1, 1 by default, any light) is how
  strongly the light shows in shiny surfaces, without changing how it lights
  matte ones: a sun lighting a scene can show only faintly as a line along a
  round bevel, a strip can light a face and barely gleam in it. The preview and
  the path tracer both honour it. **Star** (pixels at 1920 wide; 0, the
  default, off) shows a point, spot or area light itself as a star where it
  is: a sharp core in its colour, a halo about that size and six faint
  spikes, **Star brightness** times as bright (1: a core six times white; more
  for it to outshine glowing gas, as the stars at a nebula's heart do), dimmed by the gas between it and the camera and hidden behind
  solids, so the stars that light a nebula are seen in it (suns have no place
  to be drawn; drawn by the volumes pass, not path traced). An area light with Shadows on
  casts a soft shadow from the middle of its panel (a row of strips casts as
  one light, from the middle of the row), through a shadow map with a wide
  view; sun, spot and point lights take the four shadow maps first. Surfaces
  with a library look reflect and scatter area lights as plain ones do,
  without the finish settings. In Studio each panel is outlined in the viewer,
  every strip of a row, with a line showing which way it faces.
- **Environment**: what surrounds the scene. The image on its optional Image input
  is a panorama (equirectangular; an HDR or EXR sky, any image or footage) that
  lights and reflects in everything; without one the built-in studio is used.
  **Intensity** scales it (a panorama at 1 is used as is; the studio at 1 is the
  default rig's strength), **Rotation** turns it about the vertical, and
  **Background** also fills the sky behind the objects, softened by **Blur**. The
  first Environment in a scene is used. The panorama is converted on the GPU into
  the studio environment's own layout (a 1024 × 512 level and eight halvings, each
  a 2 × 2 average, plus the 64 × 32 diffuse layer), so plain surfaces and every
  library look light and reflect from it unchanged; the image wraps around
  horizontally and its alpha is divided out. An Image node placed with Fit
  letterboxes a non-16:9 panorama, so stretch it to the frame for a full sky.
  With Background on and Blur at 0 the backdrop is the panorama itself at its own
  sharpness, not that 1024 × 512 copy, so a sky of stars stays sharp: give it a
  large picture, for example an Own size node of 8192 × 4096. A sky belongs here
  when the camera turns: a layer composited outside the scene does not turn with
  it.
  With **A frame of the shot** (`frame`) the image is ordinary footage, not a
  panorama: every direction looks at the picture as the camera did, its middle
  straight ahead, its top from above, its bottom from below and its sides a
  right angle off, the same again behind. It is a stand-in, not a measurement
  of the real surroundings, but 3D put into footage takes the shot's own light
  and reflects a believable world. The picture pinches together straight up
  and straight down.
- **Shadows**: every sun, spot and point light with **Shadows** on (the default)
  casts shadows, up to four lights per scene. Each renders a 2048 × 2048 depth map
  of the solids from where it shines: a sun an orthographic view fitted to the
  scene's bounds, a spot a perspective view down its cone, a point light a
  perspective view aimed at the scene. Surfaces test it with a 3 × 3 filter whose
  width follows the light's **Softness**, offset along their normal (and with a
  slope-scaled depth bias) so nothing shadows itself. Image cards and shadow
  catchers cast none. The maps are fitted to the casters alone, so a huge shadow-catching
  ground does not cost them detail; a point beyond a map's far end counts as
  behind every caster. Only scene lights shadow; the environment's light is not
  shadowed directly; **Occlusion** handles it.
- **Occlusion** (on Render scene, 0–1, default 1): contact shading of the
  environment's light, so objects sit on the floor and gaps and creases darken.
  The solids are rendered as 1024 × 1024 depth maps from 16 directions spread
  over the sphere (orthographic, fitted to the scene). For each of those
  facing it, a surface counts blockers within a tenth of the scene's size, fading
  with distance, weighted towards its normal; distant blockers do not count, so a
  large floor does not dim everything above it (full within half that reach, then fading out). It scales the environment's
  diffuse and reflected light and the look materials' colour, and adds to a
  shadow catcher's darkening. 0 skips the depth maps altogether.
- **Shadow catcher** (on a 3D shape): invisible except for the shadows falling on
  it; **Shadow strength** (0–1) sets how dark they are, and the Ground a camera
  solve adds starts at 0.65, because real ground is lit from all round. It renders black with the share of the direct light that is blocked as its
  alpha, weighed against the environment's ambient light, and draws after solid
  objects without hiding anything, so a plane laid on the ground of the footage
  darkens the real floor when the render goes over the clip.
- **Depth of field** (on a Camera): **F-stop** above 0 blurs what is out of
  focus like a real lens, treating one scene unit as a millimetre (so at home a
  1920-pixel-wide frame at depth 0 is about 1.9 m across). A point at distance d
  with the lens focused at s blurs by a radius of f² / N / (s − f) · |1 − s / d|
  on the sensor, scaled to pixels and capped at 64 pixels per 1920 of width.
  **Focus on** names a 3D object (shape, 3D text or image card) kept in focus:
  the distance is its bounding box centre along the camera's view, re-measured
  every frame, so it stays sharp as it and the camera move; a missing object
  falls back to **Focus distance**, in scene units from the camera, where 0
  focuses on whatever is at the frame centre. In Studio, the Camera inspector
  lists the objects, and **Focus** in the viewer's 3D toolbar (or **Pick in
  viewer**) outlines the object under the pointer (the smallest box wins, so a
  cube beats the floor under it) and sets it with a click on the scene camera,
  adding a camera if there is none and turning depth of field on at f/2.8 if it
  was off, as one undo step. Esc stops picking. The blur is a depth-aware gather after the resolve:
  out-of-focus neighbours spill onto a pixel as far as their own blur reaches,
  and a sharp object in front is not smeared by the background behind it. The
  free view in Studio always shows everything sharp.
- **Motion blur** (on Render scene): **Motion blur** is the shutter angle in
  whole degrees (0 off, 180 the film look, 360 the whole frame). The scene,
  cameras, lights, shadows and animated looks are evaluated and rendered at
  **Blur samples** (2–32, default 10) exact moments spread evenly across the
  shutter, centred on the frame, and averaged; render time grows with the
  samples.
- **Depth output** (on Render scene): with **Depth** on, the node outputs the
  scene's depth instead of its picture: each pixel's distance from the camera
  in scene units (red, green and blue alike), opaque where an object is and
  empty elsewhere, with no lighting and no lens blur. An image card counts as
  an object where it is more than half opaque, so particles behind a picture
  are hidden by it. It feeds the Depth input
  of **Particles** and the depth input of **Lens blur**. Use a second Render
  scene on the same scene and camera for it.
  It also puts a custom shader's fog, dust or haze in front of 3D objects:
  connect the depth to the shader's **Second** input and march the fog from the
  camera only as far as `second(at).r` (where `second(at).a` is 0 nothing is
  there: march to a far limit), returning the fog's light with alpha = 1 − the
  light it lets through. Merge the 3D picture over the background, then that
  fog over both: near objects are veiled a little, far ones are lost in it, and
  billows drift in front of them. The fog's ray must match the 3D camera (at
  its home place it is `normalize(vec3(at - size * 0.5, -size.x * focal / 36))`
  for a focal length in millimetres), and its distances are the depth's scene
  units.
- **Camera solve** (`veylvik solve-camera`, MCP `solve_camera`): recovers the
  real camera of a filmed shot so 3D sits in it. Features are detected over the
  whole frame (a 16 × 16 grid, up to 220 alive at once, replenished as they
  leave) and followed frame to frame on the GPU: a coarse-to-fine match gives
  each frame's overall motion, every point is matched on its own within ±16
  pixels (so parallax is kept), refined against the frame where the track was
  anchored within ±3 pixels (so matching errors do not add up into drift; a
  track re-anchors when its look has changed too much), and kept only when it
  correlates above 0.85 and comes back to within 0.6 pixels when matched
  backwards. Positions keep their sub-pixel part. The `veylvik-solve` crate then
  solves the camera (CPU, deterministic): keyframes, the pair with the most
  parallax (essential matrix by RANSAC), cameras added outward by resection,
  points triangulated (at least 1.5 degrees of parallax), and robust bundle
  adjustment (Levenberg-Marquardt with the Schur complement and Huber weights;
  sightings over 3 pixels are outliers). An unknown lens is searched over 0.5 to
  3.6 times the frame width and refined; a shot without parallax solves as a
  tripod pan (rotation only), and a tripod shot that turns under 3 degrees
  assumes a 36 mm-equivalent lens and reports `lens_measured: false`. The report also carries `lens_range`, the shortest
and longest lens (millimetres) among 0.7, 0.85, 1.15 and 1.3 times the answer
that fit the keyframes nearly as well (within a quarter more error), and
`lens_sure`, true only when the lens was measured and that range is narrow
(under 1.2 to 1). A wide range means the shot does not pin its lens down, as a
short or gentle move often does not; Studio's Solve camera window then says so
and suggests giving the lens. It is a check, not a guarantee: a solve that
settles on the wrong kind of motion can still look sure. The
  lens's radial distortion (k1, k2, as in **Lens distortion**) is measured in the
  final bundle adjustment and kept when it lowers the keyframe error by at least
  3%; when the straight-lens search finds only a pan, misses keyframes or leaves
  over 3 pixels of error, it searches again through lenses with k1 of −0.08,
  −0.16, −0.24 and 0.08, and a guess must at least halve the median error
  to be kept (a free moving camera can fit a pan's noise slightly better through a
  wrong lens). With distortion, every track is undistorted and the camera
  is placed in the ideal (straight) frame. The result
  is added as one undo step, leaving the output alone: **Solved camera** keyed on
  every frame (focal length in millimetres for the given sensor width, 36 mm by
  default), **Ground (shadow catcher)** when a plane facing up under the first
  camera holds at least 10% of the points (the world is levelled with it and
  faces the first camera's way), **Solved scene** (merge 3D objects into it),
  **Render solved scene**, **Footage lens** (a Lens distortion node putting the
  measured distortion on the render, only when there is some), **Footage
  grain** and **3D over footage** (that merged over the source). The median depth seen from the first frame lands at the home
  distance, so units match 2D pixels there. The report gives frames solved,
  tracks, points, rms and worst-frame error in pixels (under 0.5 is a good
  solve), the focal length, `lens_distortion` ({k1, k2} or null) and the new
  nodes.
- **Point cloud**: points in 3D (offsets from the frame centre at depth 0, at most
  20000) that draw nothing in renders; a camera solve adds its points as
  **Solved points**. In Studio the viewer shows them as dots (Guides > Points).
  Hovering a dot with a 3D shape, 3D text, image card or 3D model selected offers
  **Put … here**: a click moves its centre there (an upright object rests its
  bottom on the point), as one undo step. **Surface** in the 3D toolbar switches clicks to choosing points;
  with three or more, **Ground here** moves the scene's shadow catcher onto the
  least-squares plane through them (facing the camera) and **New surface** adds
  another shadow catcher there, merged next to the point cloud, so tables and
  walls catch shadows too. **Put … on it** turns the selected 3D text, shape, card or
  model to face that plane (its front towards the side the camera is on) and
  sets it there with its back resting on the surface: a title on a floor, a
  table or a wall, as one undo step.
- **Solve camera window** (Layer tools > Solve camera…): solves the selected
  footage in the background over a chosen frame range, with the lens found
  automatically or given (focal length and sensor width in millimetres), showing
  progress (following features, then solving) and Cancel. When it finishes the
  nodes are added as one undo step (if the project did not change meanwhile),
  the viewer shows 3D over footage, and the window gives a verdict on the average
  error (Excellent under 0.3 pixels, Good under 0.6, Usable under 1, otherwise
  Rough), the frames, tracks, points and lens, with notes for tripod shots, an
  unmeasured lens and a missing ground. **Add a test cube** stands a cube on the
  ground with a sun so it casts a shadow, to check that 3D stays put.
- **Match the shot (3D)** (3D toolbar): renders the footage behind the viewed 3D
  render at the playhead (the background of a Merge over it, else the scene's
  Environment image, else the composition's backdrop) off the UI thread and aims
  a sun from it, as one undo step. A light source seen in the frame (the
  brightest 0.5% of a coarse grid within 2% of the peak, in the upper half) is a
  sun beyond the subject along the camera's ray through it, at least 25 degrees
  up; otherwise the light comes from the bright side of the frame (the brightest
  5%), a little in front of the subject, at least 15 degrees up; flat light
  (contrast under 1.3) gives a soft sun from above. The sun takes the shot's
  light colour, an intensity from its contrast (2.5–6 for a seen source,
  1.5–6 otherwise, 1 for flat light) and shadows on; the scene's Environment
  takes 0.65 × mean / 0.18 (0.05–4). It sets the selected light, else the
  scene's first light, else adds a Shot light to the scene's Merge scenes.
  **Pick light** instead takes a click on the light in the frame (a sun, lamp
  or window) as that source.
- **Shine here** (3D toolbar, with a light selected): click a surface in the
  viewer and the light moves to where its reflection shows at that spot from
  the current view, and turns to face it: the view ray is mirrored about the
  surface's normal at the point clicked (the nearest solid surface under the
  pointer, found by a ray against the scene's meshes; cards and shadow
  catchers are passed through) and the light is put along it at its present
  distance from the point. A row of strips moves by its middle. Each click is
  one undo step and the tool stays on until Escape. The move is made in the
  world, so it is exact for a light that is not inside a turned or scaled 3D
  transform.
- **Gold title scene** (Studio's Library > Templates, the first card, added with a double-click; `veylvik demo FILE
  --gold-title`): adds, as one undo step, a 3D title in brushed gold (Brushed
  0.6, Brush angle 65, Grain 0.37, Ridges and Imperfections 0.12, roughness 0.15,
  a 6-pixel round bevel) in a dim even room, lit by three rows of strip lights
  (4 strips each, Variation 0.8), seven small bright panels, five point lights
  close to the sign for stars on its corners and two glancing suns from above
  and from the left that light the bevels facing them; a near-black wall with
  streaked haze, a tilted warm beam and a vignette; an optional subtitle; and
  Bloom with a short streak. It becomes the output and sets the display to
  Filmic, which the look relies on. Every measure scales with the composition's
  width. The title uses the built-in bold font; a heavier font from the font
  browser suits it better. The scene comes from the `veylvik-presets` crate,
  which builds scenes from document nodes only.
- **Grid warp** (`grid_warp`, input image): a mesh of `columns` by `rows`
  points (2 to 17 a side) spread evenly over the frame. `points` holds each
  point's offset in pixels from its rest position, row by row (at most 8192);
  the image under a point moves with it, and the offsets between points follow
  a Catmull-Rom surface across the mesh. **Amount** (0–1, keyable) scales every
  offset. Each output pixel finds its source q by solving q + offset(q) = pixel
  with eight fixed-point steps, which is exact while neighbouring points do not
  cross; sampling is bilinear and premultiplied, transparent beyond the frame.
  An untouched mesh, or Amount 0, passes the image through. The mesh reaches the
  kernel as a small data image bound after the node's inputs. In Studio, with
  the node viewed, the mesh is drawn over the picture and its points are
  dragged; the inspector changes the number of points (resampling the warp so
  far) and resets the mesh. Points are not keyable yet, and there are no tangent
  handles.
- **Particles** (`particles`, optional inputs emitter, target, field, obstacle,
  sprite, scene and depth): soft dots or pictures on a transparent frame.
  - *In depth.* **Z** places the box in front of the frame (positive) or behind
    it, **Towards** launches particles at the viewer (away when negative), and
    **Reach** is how far from the camera they are drawn, fading over its last
    quarter (0: any distance), so a volume of stars shows no far end. The box
    may be up to a million pixels wide, high and deep. **Points** keeps every
    particle the same size on screen at any distance, as a star is a point
    however near (otherwise particles grow as they come close), and **Always
    in focus** keeps the camera's depth of field from blurring them. **With the
    camera** places them in front of the scene camera and keeps them there wherever
    it moves or turns, as dust on the lens or grains drifting by it: X, Y and Z
    are where the box sits in the camera's home view (Z towards the lens), its lens
    still throws them out of focus, its move during an exposure does not streak
    them, and scene lights reach them as if the camera were at home. With Points
    on, no particle shrinks away with distance, so every one inside Reach shows
    at full size: a field looks about ten times denser than the same settings
    without it, and rates should come down to match. **Life**
    may be up to an hour, so a field can simply stand; rate times life is still
    at most 2,000,000 particles. **Shutter** is an exposure in
    seconds: with a scene connected, the camera's own move during it streaks
    each particle. Particles exist from **Start** on: set it to minus their
    life for a full cloud at the first frame. Large soft dots are round.
  - *In a 3D scene.* With a scene connected, its camera films the particles,
    and that camera's depth of field blurs them: a particle out of focus spreads
    over a larger disc and dims by as much (focused like the 3D render: on the
    camera's Focus on object, at its Focus distance, or at 0 on what the depth
    picture holds at the frame centre). Connect a Render scene with **Depth**
    on, of the same scene and camera, to the **Depth** input and 3D objects
    hide the particles behind them: a particle farther than the object at its
    pixel is not drawn. The head of a particle is tested, not each dot of its
    streak; with a sprite connected, about two pixel rows at the top of the
    frame hide nothing.
  - *Birth.* Without an emitter, **Rate** particles a second (at most 2000000
    alive) are born inside the box **Width** x **Height** centred on **X**,
    **Y** (0 x 0 is a point). With an emitter, they are born where that image
    has alpha, **Density** a second for every 100 x 100 pixels of it (the frame
    is divided into cells of 1 to 16 pixels with four particle threads each, as
    small as the density asks while the frame holds at most 8.4 million threads,
    so density saturates at about four a pixel up to a 1080p frame and one a
    pixel at 4K, where pixels are four times as dense; Density is at most
    100000). Emission
    begins at **Start** and lasts **Duration** seconds (0 is endless; a short
    duration is a burst). Density is per area so the same setting looks the same
    on a small or a large shape; for about N particles from a shape over a burst,
    set Density to N / (its alpha area in 100 x 100 pixel squares x Duration):
    a figure covering 170,000 pixels gives about 40,000 in a quarter of a second
    at 10000.
  - *Motion.* Each lives **Life** seconds, launched at **Speed** along
    **Direction** (degrees, 0 right, 90 up) within **Spread** degrees, then
    accelerated by **Gravity** (down) and **Wind** (right) and carried by
    **Turbulence**, the curl of a noise field with swirls about **Turbulence
    scale** pixels across (so it never gathers or thins the cloud).
    **Variation** makes lives, speeds and sizes differ.
  - *Forces.* The field input pushes particles by the slope of its brightness
    (measured over 6 pixels): **Field push** from bright towards dark (negative
    the other way) and **Field flow** along the edges, so they stream round a
    shape. **Pull** draws them to the point **Pull X**, **Pull Y** (negative
    drives them away) and **Vortex** swings them round it, both easing to
    nothing at the point itself. The obstacle input is a matte: a particle
    about to enter it (alpha above 0.5) is turned back, reflected about the
    way out of the matte and keeping **Bounce** of its speed; each move is
    checked about every two pixels, so thin mattes hold.
  - *Depth.* Particles live in the 3D scenes' space: the frame at depth 0, in
    pixels, z towards the viewer. **Depth** spreads births that many pixels in
    front of and behind the frame, makes the launch spread a cone and lets the
    turbulence carry particles through depth; fields, the pull point, the
    obstacle and the target act on their position across the frame. They are
    filmed by camera number **Camera** of the scene connected to the scene
    input, counted as a Render scene node counts them (0, or no scene, is the
    view that sees the frame exactly), so they follow a 3D or solved camera
    with parallax. Near particles are drawn larger (growing to a radius of at most
    48 pixels at 1920 wide, in proportion in a larger frame: 96 at 3840; a particle
    whose own Size is larger, up to 1024 pixels, is always drawn at least that size);
    those behind the camera are not drawn. They are not hidden by the scene's
    objects.
  - *Target.* With a target connected each particle is given a place on it,
    drawn exactly in proportion to the target's alpha (a cumulative table over
    tiles of 16 pixels, 32 in frames above 2.5 megapixels, then a walk through
    the tile), so none goes without one however small the target. It is steered
    there over the last **Homing** share of its life, arriving as it dies.
    **Hold** keeps it there that many seconds after it arrives (its life is then
    Life plus Hold), so a word or a logo made of particles stands formed while new
    ones keep arriving; it goes on turning as it holds, so metal copies glint.
    **Release at** (a moment in the composition, 0: none) holds every particle
    that has arrived until that moment, however early it arrived (in place of
    Hold), and then lets them all go together: each leaves its place and is
    carried off by the wind, gravity and turbulence for **Release life** seconds,
    fading out, so a word formed of particles blows away by itself. Particles
    still on their way at the release fly off as they arrive.
    **Gather on** does the same onto a 3D object of the connected scene, in
    depth: each particle is given a place on the object's surface (by area,
    where the object is at the frame), flies there over its Homing share and
    holds for Hold, so dust or glitter becomes the object and stays it as the
    object moves or turns; with Shading, landed grains are lit as that surface.
    Emit from one object and Gather on another, and one form dissolves into the
    next. It is not used with a target picture, nor by a flock.
    To gather particles into 3D letters (dust that becomes a 3D title), give
    them a target filmed like the letters: a **Merge scenes** of the scene's
    camera and the 3D text alone, into its own **Render scene**, has alpha
    exactly where the letters show, from the same view, so the particles land
    on the real letters. The MCP `gold_title` tool returns the ids of its
    letters and camera for this.
  - *Look.* **Size** (0.25 to 96 pixels) is the dot's radius (a gaussian of half that as sigma) and
    **Grow** its size at the end of the life as a factor of that. **Colour**
    runs to **End colour** over the life (linear RGBA; values above 1 are HDR
    and glow under Bloom), with a short fade-in and a fade-out over the last
    **Fade** share. **Inherit** tints a particle with the unpremultiplied
    colour of the emitter where it was born, turning to the target's as it
    lands. **Streak** draws it as up to 48 dots back along where it was that
    many seconds earlier (at most 96 pixels). With a sprite connected, that
    input's whole frame (averaged to 64 x 64) is drawn as each particle, Size
    wide either side and in the frame's proportions, tinted by the colours and
    turning at **Spin** degrees a second either way; Streak leaves five fading
    copies back along the path. **Colour variation** turns each particle's hue
    by its own random amount (1 is anywhere round the colour wheel).
    **Glow** 1 adds the particles' light (alpha clamped to 1); 0 lets them
    cover one another (alpha 1 - exp(-sum)). **Light limit** (with glow) is the
    most light a pixel gathers: above half of it, the added light bends
    smoothly towards the limit (slope 1 at the bend, the same factor for all
    three channels, so the colour stays), so tens of thousands of overlapping
    sparks or a dense assembled word stay their colour instead of adding up to
    white; pixels under half the limit are untouched. 0 is no limit. It keeps
    a colour, not a mix: where particles of many different hues (Colour
    variation) pile up, their light adds to white as light does, and the limit
    then holds that white. Keep such crowds sparser or darker, or let them
    cover one another (Glow 0), to keep the colours apart.
    **Sparkle** (lit particles in a scene with lights) makes them glitter: each
    has a tiny mirror facet of its own, facing its own way and turning at
    **Sparkle turn** degrees a second, and flashes Sparkle times as bright, in
    its own colour, while that facet mirrors a light into the camera. The flash
    is narrow, so only a few grains of a crowd catch the light at once, and the
    flashes move on as the grains, the lights or the camera move: glitter, sand
    in sunlight, metal dust. A back light behind the grains, near the line of
    view, makes the most of it.
    **Sparkle spread** widens each flash: the degrees from a perfect mirror
    angle at which a facet still gives half its flash (0 is the narrowest, about
    2.4 degrees, mirror-like). Wider flashes are dimmer in proportion, so the
    grains' light overall stays about the same while many more of them shimmer
    at once, as glitter under large soft lights does; 6 to 15 degrees reads as
    dense, living glitter.
    **Ribbon shading** (0 to 1) lights particles born in a box as the sheet
    they flow in rather than as loose specks: the box's longest side, carried
    along by the flow, sweeps a surface that twists and folds as the turbulence
    bends it, and each grain is lit as that surface is where it is (facing the
    camera): bright where it faces a light, dark where it turns away. A stream
    born on a thin line then reads as a silk ribbon with a lit crest and a
    shaded fold, and several such streams stack in depth. It works out each
    particle's path twice more (beside it and a moment earlier), so it costs
    about three times the movement. **Emit from** can also name a Volume of the
    scene: particles are then born through it, as thickly as its gas lies (the same
    shape, noise, swirl and coverage the renderers draw, or its file's grid), and
    move with it: the stars of a galaxy's arms, or a cluster inside a nebula. They
    have no surface to be lit as, so Shading does not apply to them. Particles born on a 3D object (Emit from)
    are lit as its surface near it and, once they have drifted off, as the sheet
    they flow in, peeling off that surface: it spans their flow and the surface's
    direction across it.
    **Coolest** and **Hottest** (kelvin) make particles stars: each takes a
    temperature between them, cool ones far more often than hot as in the sky,
    and is coloured by the light a body of that temperature gives (its place on
    the Planckian locus, 1667 to 25000 K, at a luminance of one): 3000 K
    orange-red, 6500 K white, 20000 K blue-white, times the particle's own
    colour (leave it white for true star colours). Set one alone and every
    particle takes that temperature. **Brightness spread** (0 to 1) spreads
    their brightness by a power law: most faint, a few many times brighter,
    the average unchanged. Each star is drawn as a sharp core and a soft halo,
    and brighter stars spread more of their light into a wider halo (up to a
    third of it, several times the star's size), as a lens does in a
    photograph: once the core is white, the halo shows how bright a star is
    and keeps its colour. With Glow the bright few bloom into large stars.
    **Star distance** (pixels; 0, the default, off) is the distance at which a
    star shows its own brightness: nearer stars are brighter and farther ones
    dimmer by the square of the distance (at most 64 times brighter), as
    starlight is. Use it for stars drawn as Points, which keep their size at any
    distance, so near stars stand out and a far crowd does not glare.
    **Glint white** (0 to 1) gives the flashes the light's colour instead of the
    grain's: a metal flake's flash is nearly white even when the flake is
    crimson. With it up, lower Sparkle, or the white flashes swamp the grains'
    colour.
    **Self shadow** makes lit particles shade one another: the light reaching
    each grain is dimmed by the grains between it and the light, as though each
    blocked its own size (1), or that many times as much. A dense body of grains
    then has dark depths and lit edges instead of being evenly lit through. The
    grains are counted in a grid over the camera's view (96 x 54 cells across,
    192 in depth spaced evenly in the log of the distance from a quarter to four
    times the distance the camera is focused at, or of the frame without a
    focus; fewer cells in a small frame), so grains outside the picture or that
    depth range cast nothing, and the shade is about a cell and a half coarse.
    It counts every grain of a clump. **Shaded by** names another particle
    system whose grains shade these too, as their own do (smoke shading the
    sparks inside it, a cloud of dust shading glitter behind it): the other
    system is counted into the same grid apart, each of its grains blocking its
    own size, at the cost of moving its particles once more each frame; it need
    not be in the picture. Both must be filmed the same way (the same scene
    connected, the same Camera, With the camera alike), or the grids would not
    lie over each other and the plan is refused; a flock cannot shade another
    system, and only one system can be named (its own Shaded by does not carry
    on). Light is darker overall with it on: raise the lights to make up for it.
    **Shading** (0 to 1) lights particles born on a 3D object (Emit from) as the
    surface is lit while they are on it: bright where it faces a light, dark
    where it faces away, so a body of grains reads as a solid, lit form instead
    of a flat glow; it fades as a grain drifts a few dozen pixels (at 1920 wide)
    from where it was born, so loose grains are lit as before. **Bokeh** (0 to
    1) draws grains the scene camera throws out of focus as a lens draws
    out-of-focus lights: flat discs with crisp edges and a slightly brighter
    rim, carrying the same light as the soft dot they replace.
    **Clump** (1 to 16) draws that many grains for each particle: the others
    lie round it within **Clump radius** pixels, in depth too, each filmed, lit
    and glinting with a facet of its own and moving with its particle. A body
    of ten or twenty million grains then costs the moving of a tenth as many;
    lower the rate as you raise the clump to keep the same light. Clumps are
    drawn for plain dots, not for sprites, trails or streaks.
  - *Time.* Nothing is simulated from frame to frame: a particle is a function
    of its thread, its generation and the frame's time, so frames render in any
    order and repeat exactly. Motion is integrated in 32 fixed steps of the
    life (96 with an obstacle, 128 when a force is keyed). Keyed settings are
    followed: the settings are read on a grid of 16 moments fixed in time, a
    fourteenth of the life apart, each holding the settings averaged over its
    slice, and a particle is launched with those in force at its birth, so it
    reads the same settings on every frame; a keyed change shorter than a slice
    (a burst of Rate) is spread over the slice, keeping its total. For a burst
    at an exact moment use Start and Duration. Forces act as keyed while
    it flies. Keyed forces (gravity, wind, turbulence and its scale, field push
    and flow, bounce, pull and its point, vortex) are sampled 64 times across the
    life and read at every step, so a force switched on in the middle of a long
    life acts from its key, not up to a quarter of the life later. Life itself
    is read at the frame, and the target, field, obstacle and sprite images
    are read as they are at the frame. So is the emitter, unless `history`
    (**Follow a moving emitter** in Studio: Off, 4, 9 or 16 moments) is set:
    then the emitter's branch is rendered at that many moments, evenly back
    over the last life and each on a whole frame, into an atlas of tiles at a
    half, a third or a quarter of the frame's size, and a particle is born on
    the emitter as it was at the moment nearest its birth. Moving text or
    footage then leaves its particles behind. It costs that many more renders
    of the emitter's branch for every frame (earlier frames come from the
    frame cache when they are there), and the emitter's colour and edge are
    read at the tile's lower resolution.
  - Light is accumulated in fixed point (steps of 1/4096) with atomic adds,
    then resolved. The frame must be at least 32 x 32 pixels. In Studio the
    inspector shows the settings that apply to the node's wiring, **Start from
    a look** sets every setting for a ready-made effect scaled to the frame
    (Sparks, Embers, Snow, Rain, Confetti, Magic dust, Whirlpool, Disintegrate,
    Assemble, Fireworks, Network, Murmuration),
    and the emitter box and the pull point are dragged in the viewer.
  - *Flocks.* **Flock radius** above 0 makes the particles a flock, simulated
    rather than worked out from the time: each bird steers towards the middle
    of the birds in the grid cells round it (cells as wide as the radius,
    **Cohesion**) and into their heading (**Alignment**), keeps clear of the
    birds themselves within a third of the radius (**Separation**, each pushing
    the harder the nearer; in a crowded spot an even share of them, picked by
    their own numbers and counted for the rest), and goes no faster than
    **Top speed**; every push is summed in fixed point, so a frame is the same
    however it is reached; Pull, Vortex, turbulence
    and Force nodes act on it too. With an **Emitter** connected, the birds are
    born on that picture as it is at the flock's **Start** (rendered once): each
    at a place in the box (anywhere in the frame when the box is 0 x 0) where the
    picture has alpha, the more often the more opaque, and with **Inherit** in
    its colour there (kept with each bird; a bake keeps their places, not those
    colours). So a shape (a person, a word, a logo) can break into a flock. A
    flock holds at most 65,536 birds. Born
    endlessly it holds Rate times Life of them; born in a burst shorter than
    its life (Duration under Life) every bird of the burst is born inside the
    burst, so a one-second burst of 50,000 birds that live an hour is 50,000
    birds. At Separation 0 birds fall into one line; much higher and the
    flock thins to a haze. A flock turns in a circle of about Top speed squared over Pull. The
    **Murmuration** look is a tuned starting point: 50,000 dark birds chasing a
    pull point keyed over a minute. A look given to a flock whose emitter is
    connected leaves its box empty, so the birds are born anywhere on the
    picture. A flock of 50,000 costs about 3.5 ms a
    simulation step on an RTX 4080 (two steps a frame while playing; a jump
    goes from the state kept each second before it).
  - *Grains.* **Grains** makes each particle a grain **Size** wide that lands
    on the others, the floor and the scene's solids (with **Collide**), slides
    off and piles up, like sand, salt or gravel. Grains are simulated as a flock
    is (same 65,536 limit, kept states, bake, and a frame the same however it is
    reached), at 240 steps a second so a falling grain meets the pile instead of
    passing into it. They are solved by their places (position-based dynamics):
    each step moves every grain under the forces as if alone, four passes then
    push touching grains out of one another and undo their sliding by
    **Friction** (all of it while it is small next to how hard they press, as
    static friction does; less beyond that, as sliding friction does), and each
    grain's speed is what it really moved. Of each touching pair the grain above
    takes the push (all of it straight above, half side by side), so a pile
    stands on what is under it. Overlap a grain already has (one born into
    others) is parted by four passes before the step by places alone, so it is
    never thrown. **Friction** (0–1, keyable) sets how steep they pile: about
    0.2 for dry sand's low cone, 0.5 steeper, near 1 they stack like wet sand.
    **Floor** is where they rest: pixels above the frame's bottom edge (negative
    below it). A spout pouring more grains than fit side by side in it fans them
    out: pour them slowly enough, or with some speed, to fall apart. The
    **Pouring sand** look is a starting point. Not yet: grains of different
    sizes in one system, grains pressing on 3D objects, and grains in a flock.
- **Shape warp** (`shape_warp`, input image): pulls the image so the start
  shape `from` lands on the end shape `to`. Both are closed paths in pixels
  (the Path mask's geometry format, keys allowed) with the same number of
  outlines, 1 to 8. Point counts may differ: each outline is resampled to 96
  points evenly along its length from its first point, both taken the same way
  round, and point k of the start goes to point k of the end. A mesh of offsets
  is built from those pairs (inverse-fourth-power weighting, so the outline is
  followed closely): everything inside the start shape follows fully, and
  outside it the pull fades smoothly to nothing **Reach** pixels (1–4096,
  default 200) from the outline. The mesh has a point about every 16 pixels
  (at least 33 a side in small frames, at most 129) and runs through the Grid
  warp's kernel, so detail finer than the mesh is smoothed, and a move longer
  than Reach folds the picture. **Amount** (0–1, keyable) scales the move.
  Matching shapes, or Amount 0, pass the image through. In Studio the inspector
  chooses which shape the viewer edits (Start shape or End shape); the other is
  drawn faintly with links between matching points, and **End shape like the
  start** resets the warp.
- **Custom shader** (`shader`, optional inputs image and second): runs the
  user's WGSL on every pixel. `code` defines `fn shade(at: vec2<f32>) ->
  vec4<f32>`, returning premultiplied scene-linear RGBA for the pixel centred at
  `at` (pixels, y down). `image(at)` and `second(at)` read the inputs with
  bilinear filtering and are transparent outside the frame or when
  unconnected; `size` is the frame's size and `time` the frame's time in
  seconds. Controls are declared in comments and read from `u`: `// slider NAME
  MIN MAX DEFAULT` gives `u.NAME` (f32) and `// colour NAME R G B` gives
  `u.NAME` (vec3, linear RGB, 0–64). Their values are the node's `p1` to `p16`
  in the order declared, a slider using one and a colour three (sixteen in all;
  the second eight read as 0 in files from before them);
  each can be keyed or follow an expression, and Studio shows them under the
  declared names and ranges. To make an effect stay on something in 3D, connect
  a scene to the optional **Scene** input and set **Follow** to one of its
  objects (a shape, text, card, model or light): the code then reads `follow`
  (vec2, where that object's middle is in the frame, in pixels, through the
  scene's first camera, or the home view when it has none) and `followed` (1
  when it is in front of the camera, also when outside the frame; -1 when it is
  behind the camera, not in that scene or no scene is connected; 0 when nothing
  is followed), and `follow_seen` (0 to 1: how much of it shows past the
  scene's other objects, falling as one slides in front of its middle; an image
  card hides by its whole rectangle, whatever its picture's transparent areas,
  unless its opacity is below one half; shadow catchers do not hide it). The scene is only read, not
  rendered. `follow`, `followed` and `follow_seen` are therefore names a shader
  cannot use for its own variables. To be safe on every pixel, the text may not use
  attributes (`@…`), global variables, `while`, `loop` or `continuing`, must be
  ASCII outside comments, have at most 16000 characters of code (comments,
  spaces and line breaks are not counted; the whole text is at most 64000
  characters, so code can be well commented), and may not redefine
  `image`, `second` or `custom`; `for` loops, in `shade` or in your own helper
  functions, are written `for (var i = 0; i < 16; i++)` (or `<=`, `+= N`) with
  whole-number bounds and a counter that is only read in the body. A loop runs
  at most 1024 times when nested, counting the loops round every place that
  calls the function it is in (a 6-step noise helper called inside a 64-step
  loop runs 384 times); a pixel runs at most 8192 loop iterations in all,
  every call counted; there are eight loops in all, and no function calls
  itself. These rules are checked when
  the node is stored; the full program (the node's bindings and helpers, the
  code, and an entry point that fills `u` and calls `shade`) is then parsed and
  validated with naga when the plan is compiled, so a mistake is an error
  naming the user's line and never reaches the GPU. Results are checked for
  non-finite values like every node's. Compiled shaders are cached by source
  (24 kept). In Studio the inspector has a code field that reports "Compiles"
  or the error as you type; **Use this code** runs it, starting newly declared
  controls at their defaults, and **Revert** returns to the running code.
  Some ordinary-looking names are reserved by the shading language and cannot
  name a variable or function: among them `move`, `from`, `patch`, `where`,
  `filter`, `sample`, `target`, `texture`, `box`, `loop`, `ref`, `self` and
  `type`. The compiler's message names the word; choose another.
- **Bloom** (`bloom`, input image): light brighter than **Threshold**
  (scene-linear luminance; **Knee** softens where it starts) spreads as glow in
  its own colour times **Tint**. The bright part is blurred with a wide gaussian
  of **Radius** pixels and a tight one of a fifth of it; 0.55 × wide + 0.45 ×
  tight, times **Intensity**, is added to the image, so lights keep a hot core
  with a long falloff. **Streak** adds a horizontal lens streak: the bright part
  blurred sideways by the radius and upwards by a twentieth of it, so it is a
  soft band and not a hard line along bright horizontal edges. Alpha is unchanged; put Bloom after the merge so a
  title lights its background. It works on HDR values, so it pairs with the
  Filmic display transform, which rolls highlights off to white.
  The wide glow and the streak's sideways blur are worked out on a grid of cells
  a twelfth of the radius wide (at most 8 pixels; radii under 24 use pixels).
  Each pixel is shared between the two nearest cells by its distance, so a light
  keeps its exact place, and the glow is read back between cell centres. The
  gaussian comes out under one percent wider than asked for. The tight glow and
  the streak's height stay pixel by pixel. At 3840 × 2160 with radius 80 this
  takes the node from about 14 ms to 6 ms. Against the earlier pixel-by-pixel
  glow, delivered 8-bit frames differ by at most 1 to 2 of 255 (PSNR 77–79 dB),
  up to 8 of 255 in the hottest point of a streak.
- **Zoom blur** (`zoom_blur`, input image): smears the picture along lines
  through a point, more the farther from it, as a fast move towards that point
  or a zoom during the exposure does. **Amount** (0–1) is the share of each
  pixel's distance from the point it is smeared over; **X** and **Y** place the
  point. Thirty-two premultiplied samples a pixel. It is a flat effect: it
  smears near and far alike. For blur that follows depth, use what knows the
  depth: a Render scene's **Motion blur** for 3D objects, and a Particles node's
  **Shutter**, which streaks each particle by the camera's own move. Far things
  then stay sharp while near ones streak.
- **Diffraction spikes** (`diffraction_spikes`, input image): rays from bright
  light, as the struts holding a telescope's mirror spread a star's light.
  **Points** (2–16) rays evenly round, turned by **Angle**; light above
  **Threshold** (scene-linear, 1 = white) spreads along each ray over **Length**
  pixels, fading out, scaled by **Intensity**. **Fringe** shifts each ray from
  bluish near the light to reddish far out; **Secondary** adds a fainter pair
  across the first ray. 4 points at 45° looks like Hubble, 6 at 30° with
  Secondary 0.5 like JWST. The light is added and alpha kept. Each bright 2 × 2
  block draws its own rays, so the cost follows how much of the frame is above
  Threshold: keep it above the ordinary picture (with Particles' Brightness
  spread, only the rare bright stars cross it).
- **Light wrap** (`light_wrap`, inputs image and background): lets the
  background's light spill onto a foreground's edges, so 3D or a cut-out
  subject sits in a shot instead of looking pasted on. The background is
  blurred by **Radius** pixels and added to the foreground just inside its
  edges, where the foreground's own blurred alpha falls below its alpha, times
  **Amount**. A bright sky behind an object softens and lifts its rim; a dark
  background does nothing. Alpha is unchanged and nothing is added outside the
  foreground, so merge the result over the same background afterwards. After a
  camera solve, put it between Footage grain and 3D over footage.
- **Lens distortion** (`lens_distortion`, input image): radial Brown-Conrady
  distortion about the frame centre, with radii normalised by half the frame
  diagonal: a point at ideal radius r is seen at r (1 + **k1** r² + **k2** r⁴),
  both −1 to 1. Negative k1 is barrel distortion (wide lenses), positive is
  pincushion. By default it removes the distortion (each output pixel samples the
  source where the lens saw it), straightening footage; **Redistort** puts it on
  (the ideal radius is found by Newton's method), so 3D or graphics made in the
  ideal frame bend like the footage. Bilinear premultiplied sampling; pixels with
  no source, or beyond where the lens folds over, are transparent, so barrel
  distortion put on leaves the corners of a frame-sized render empty. **Fill the
  frame** (`fill`) enlarges the picture about the centre by the least that
  leaves no empty rim, found from the frame's edge, for a lens look on a finished
  picture; it is off by default because it moves every pixel, which a render
  that must line up with solved footage cannot have. Studio offers Remove the
  lens / Put the lens on and the Fill the frame box.
- **Match grain** (`match_grain`, inputs image and optional plate): adds fresh
  grain every frame to a clean image so it matches footage. The GPU makes unit
  gaussian noise in four channels (red, green, blue and a shared part), blurs it
  with the gaussian blur at **Size** (radius in pixels, sigma = radius / 3),
  undoes the blur's loss of spread, mixes the shared part in by **Colour**, and
  adds it to the unpremultiplied colour times the strength at the pixel's
  luminance (**Shadows**, **Midtones**, **Highlights** at 0.02, 0.18 and 0.9,
  linear in log2 luminance between), with **Red** and **Blue** against green,
  times **Amount**, then premultiplies again, so grain follows alpha. The plate is
  never rendered by it. **Measure from plate** (Studio) renders the plate at the
  playhead and measures its grain: the residual after a gaussian blur of radius
  6 in the flattest 30% of 16-pixel blocks of each brightness band (under 0.06,
  0.06–0.45, above), its standard deviation per channel, how much the channels'
  residuals correlate, and its neighbour correlation. Running Veylvik's own
  generator through the same estimator at sizes 0–6 picks the size and scales
  the strengths, so measured settings reproduce the plate. A camera solve
  measures the middle frame and puts **Footage grain** between the render and the
  merge over the footage.
- **3D model** (`model_3d`): an imported glTF 2.0 model (.glb, or .gltf with its
  buffers and images), by absolute path (Collect project does not copy it yet).
  Every triangle part of the default scene is read with its node transforms
  (a mirroring transform keeps faces the right way out) and its
  metallic-roughness material: base colour factor and texture (8-bit images,
  decoded to linear and box-reduced to at most 1024 pixels a side), metallic and
  roughness factors. Normal, metallic-roughness, occlusion and emissive maps,
  transparency and morph targets are not read; skins are (below). glTF's y up becomes y down,
  and the model is centred on its box and scaled so its largest side is 1,
  then **Size** pixels; **Extent**, measured on import, gives the scene its box
  without reading the file. A library **Look** replaces every part's material.
  Limits: 4 million vertices in 1024 parts. Studio loads models with the
  project; Add > 3D > 3D model asks for the file, and **Choose model file…** in
  the inspector replaces it (one undo step). The CLI and MCP load a plan's
  models with its other inputs.
  A model plays its file's own **animations**: **Clip** chooses one (0 none, the
  model as it rests; n the file's nth, listed with their lengths in **Clips**,
  which import reads), and its parts move, turn and scale as the file keys their
  nodes, each with the nodes above it (a wheel turning on a car that drives),
  between keys as the file says (stepped, straight, or along its curves).
  **Clip start** is when it begins, in seconds of the composition (before then
  the model holds its first pose), **Clip speed** how fast it plays (negative
  plays it backwards), and **Clip loop** plays it round and round or holds its
  last pose once it ends. **Skinned characters** play too: a part with a skin
  bends with its joints, each vertex moved by up to four joints blended by its
  weights (linear blend skinning, as glTF defines it), its normals with it, in
  the preview and when path traced; at rest, and with no clip, it stands as its
  joints place it (glTF ignores a skinned mesh's own node transform). The mesh is
  bent on the CPU for each moment it is shown. Shape morphs are not played, and
  the scene's box for the model, particles born on it and collisions with it use
  the model as it rests.
  **USD scenes** (`.usd`, `.usda`, `.usdc`, `.usdz`) load the same way, read by the
  `veylvik-usd` crate on the pure-Rust `openusd` library (MIT; its generated core
  schemas carry Pixar's Tomorrow Open Source Technology License): every active,
  visible mesh of the composed stage (references, payloads and variants resolved;
  guide and proxy meshes left out), placed by its transform ops in the order
  `xformOpOrder` lists them (translate, scale, rotateX/Y/Z and the six rotate
  orders, orient, transform; `!invert!` and `!resetXformStack!` honoured) under its
  parents, polygons fanned into triangles (left-handed meshes turned round), its
  normals and `st` coordinates as the file interpolates them (smooth normals made
  where it has none), and the base colour, metallic and roughness of its bound
  UsdPreviewSurface (else its display colour). A Z-up stage is turned y up. Keyed
  transforms become the model's one clip (**Animation**, in the stage's time codes
  per second, starting at its start time code): each moving mesh is keyed at every
  moment any transform above it is, straight between. Keyed points become a point
  cache that bends the part, straight between its frames, with smooth normals made
  for each moment (as caches of simulations and deformed characters arrive; at most
  64 million values in all). USD cameras come with the model (below). Not read yet:
  textures, lights and UsdSkel skeletons. Limits as for glTF.
  **FBX files** (`.fbx`) load the same way, read by ufbx (a C library, MIT or
  Unlicense) in a helper process (`veylvik fbx-read FILE`, which answers with the
  model in a compact binary form), so a damaged or hostile file costs the helper,
  never Studio or the CLI; Veylvik's own crates stay free of unsafe code. The scene is
  turned right-handed y up; each mesh is split by material into parts (base colour,
  metallic and roughness; textures not read yet), polygons into triangles. The
  file's first take is sampled at its frame rate: meshes that move as one are keyed
  as they move, meshes with skins, blend shapes or caches have their bent points baked
  as a point cache (a skinned FBX character plays), and cameras are keyed with their
  focal length and film width. At most 20,000 frames.
  **Model cameras**: a USD or FBX file's cameras (up to 16, 200,000 keys in all) are
  read on import and kept on the 3D model node (`cameras`, in the model's normalised
  frame: position, turn as a quaternion, focal length and sensor width at seconds
  into its clip). The model brings them into the scene: Render scene films through
  them by number, counting cameras in node order, as the file framed it; they move
  with the node's placement and size, and play with its animation (the first key
  while no animation plays). The inspector lists them and can leave them out.
- **Figure** (`figure_3d`): a walking person in the scene, from the
  `veylvik-figure` crate. Movement: the legs follow the measured joint angles
  of normal adult walking (hip, knee and ankle every 5% of the stride, the
  thigh's angle taking off the pelvis's forward tilt), so the knee gives as the
  weight lands, nearly straightens over the foot and bends about 60 degrees in
  swing; while a foot carries weight its heel and then its ball stay where they
  landed (foot locking: a horizontal correction and the knee solved again).
  The body rides on its lowest foot point averaged over a little of the stride,
  so it glides through the change of feet (about 2.5% of the height up and
  down); the hips sag on the swinging side and turn a few degrees, the body
  sways over the standing foot, the trunk leans forward a little, each heel
  strike sends a small damped give up the chest and head, the arms swing as a
  double pendulum (the forearm a beat behind the upper arm), the shoulders turn
  against the pelvis and drop over the standing leg, and one arm swings a little
  more than the other. **Distance** is how far it has walked along its own +x,
  in pixels (key it; a stride is 0.79 of the height, a relaxed walk about 0.7 of
  the height a second); **Pace** 1 walks and 0 eases to standing; Placement
  moves it and turns it to walk any way. The body is a smooth blend of rounded
  shapes (pelvis, buttocks, waist, ribcage, shoulders, neck, head with jaw and
  nose, tapered limbs with thigh and calf muscle, feet with heel, instep and
  toes) turned into a mesh by surface nets at **Detail** cells to the height
  (110 by default: about 21,000 triangles in about 27 ms on a desktop processor,
  shared across its cores). The object's place travels with the pelvis, so
  Particles with **Emit from** set to it are born all over the moving body and
  left behind as it walks on (a short Life keeps the body crisp). It is not a
  solid for particles to bounce off. Running, turning along a path, hair and
  clothes are to come.
- **Render scene**: films a scene as an image with camera 1, 2, … in node order, or
  0 for the home view. **Quality** is Preview (the interactive renderer, below) or
  Path traced, for final pictures. **Output** is the picture, its depth, or a render
  pass for compositing (`pass`): **normals** (which way each surface faces in the
  scene's frame, -1 to 1), **position** (where each surface is, in scene units; the
  frame's top left is the origin at depth 0), **motion** (how far each surface moves
  on screen to the next frame in red and green and from the last in blue and alpha,
  in pixels, x right and y up, as Nuke reads motion vectors), **objects** and
  **objects_more** (Cryptomatte: each pixel's two, or third and fourth, most covering
  objects, as an id in red and blue with its share of the pixel in green and alpha;
  an object is named by its node's label, so renaming the node renames it). A pass is
  cast by the path tracer whatever the quality: 16 rays through each pixel on a 4 x 4
  grid meet the nearest solid surface (a card where its picture is at least half
  opaque; splats and volumes not), with no lighting, lens blur or motion blur, so
  shares come in sixteenths. Normals are the mean of the rays that met something;
  position and motion are those of the ray nearest the pixel's middle; motion follows
  each object's placing a frame before and after (copies at particles and shapes that
  bend count as still) and the camera's move. Write them beside the picture in a
  layered EXR (see **Layered EXR**).

**Path tracing.** With Quality path traced, `veylvik-trace` follows light along its
paths instead: surfaces reflect one another (a chrome sphere shows the objects
beside it, not only the environment), area lights cast soft shadows and are seen in
reflections, light bounces between surfaces (up to **Bounces** after the first, 0
to 16, 4 by default), and the lens's aperture and focus blur by depth. **Samples**
(1 to 16384, 64 by default) is how many paths go through each pixel: more is
cleaner and slower; motion blur shares them between its moments. Lights, surfaces,
the camera and the environment mean the same as in the preview, so a scene keeps
its framing and its balance of light, and the preview is the quick look at the
final picture. Each mesh's tree (a bounding volume hierarchy built once, about
0.4 s for half a million triangles) is kept between frames and shared by every
copy; only a small top tree over the placed objects is built each frame. It runs
in compute shaders on any Vulkan device, with no ray-tracing hardware needed, in
short passes sent to the GPU one at a time, each finished before the next, so Studio
keeps drawing while a long picture renders (the status line counts the seconds,
against how long the last render took). In Studio, the Render scene inspector has
Quality, and when path traced, Samples, Bounces and Denoise.
Light from the environment is also drawn where the environment is bright (a
sun in a panorama), weighed against reflected rays, so an environment-lit scene is
clean at a fraction of the samples (about 4.5 times less noise at the same count).
The noise of each frame is its own and repeatable. A bounce adds at most 16 to a
pixel, so rare paths to a small bright light do not show as specks. A light with Shadows off lights through
objects path traced too, as in the preview. A depth output
is never path traced. Image cards show their picture with its transparency,
shapes and model parts their textures, shadow catchers the share of light really
blocked, and finishes (brushing, grain, ridges, wear) shape the reflections as in
the preview. Library looks are read by the same surface code the 2D materials use
(pattern, relief, roughness, colours), then lit physically: metals reflect the
scene itself, glass refracts what is behind it (frosted glass by its roughness,
tinted as light enters), and neon glows and lights what is near it. Glass lets
light through to its shadow, tinted as it enters and dimmed by what its faces
reflect, so clear glass casts a faint shadow and coloured glass a coloured one; the
light goes straight on, without the bright spot a lens focuses (no caustics),
shadow catchers included. A recoloured neon tube is white-hot along its core,
where it faces the viewer (the 3D preview draws it the same way). A Camera
projection casts its picture as in the preview (as it is, or lit as the surface's
colour), and what its camera did not see keeps its own surface or is left out;
what hid a point from the camera is found by a ray to the camera, not a depth map,
so any number of projecting cameras see past nothing. Copies at particles are placed
once for each living particle, turned, sized and tinted as the preview draws them,
in their plain surface (a copy takes no look or projection there either); the mesh is
stored once however many copies there are, and up to the 100,000 copies a Particle
instances node makes are read back from the card each frame. Gaussian splats are
traced as the soft ellipsoids they are: a ray meets them in the order of where along it
each is densest, and each stops it as often as it is opaque there, which lays them over
one another front to back as the preview does (a field of overlapping splats renders
within about 1% of the preview on average), with the same colours, view-dependent
bands and Brightness, hidden by solids in front. They show in reflections and through
glass, cast no shadows and light nothing, as in the preview. Each file gets a tree over
its splats, built once (a few seconds for millions) and kept; a ray walks it for the next
16 splats at a time. Splats are far slower to trace than to draw: a million at
960 × 540 with 32 paths a pixel takes about 2.6 seconds a frame on an RTX 4080.

**Denoise** (on by default) smooths away the noise left after the paths, so far
fewer samples give a clean picture: on a row of library looks, 16 paths a pixel
denoised come out about three times closer to a 1024-path picture than 16 raw, and
64 denoised closer still, with a sixteenth of the paths. Each pixel's paths are
gathered with what guides the smoothing: the colour, facing and distance of the
first surface they meet (for glass, the glass's own surface). The light reaching
each pixel, its colour over its surface colour so textures and patterns are kept, is
smoothed in five passes of widening reach (an edge-avoiding à-trous filter), each
neighbour counting only as far as it faces the same way, lies at the same distance
and is as bright as the noise measured at the pixel allows; then it is multiplied
by the surface colour again. Edges, shadows and textures stay sharp; coverage
(transparency) is the paths' own. With motion blur the moments' paths are gathered
into one picture and smoothed once. Detail that is only in the lighting, such as a
car paint's sparkling flakes, is smoothed away with the noise: turn Denoise off and
raise Samples for such close-ups. It keeps 64 bytes a pixel on the GPU between
frames (about 530 MB at 4K).

`veylvik-mesh` builds the geometry (extruded outlines and primitives, watertight
and bounded); `veylvik-scene` evaluates a scene graph at a frame into objects,
cameras and lights with world matrices, and projects points through cameras.

**Rendering.** `veylvik-render3d` draws Render scene on the GPU: 4× multisampled,
depth-tested (reversed depth, infinite far plane) and two-sided, into a half-float
target copied to the frame as premultiplied scene-linear Rec.709. Surfaces use a
metallic-roughness model (GGX specular, Lambert diffuse): the same prefiltered
studio environment that lights 2D materials, at the default rig's strength (matte
surfaces take its diffuse layer, the light of everything above them weighed by
angle, as 2D materials and the path tracer do), plus
every point, spot and sun light in the scene (point and spot fall off with the
inverse square, normalised to 1000 pixels of a 1920-wide frame, so a scene is as
bright at 960 or 3840 wide as at 1920; lit particles use the same; spots blend from the inner to the outer
half-angle by softness). Where a surface curves faster than the pixel grid can
show, such as a tight bevel, its lobe is widened by the change of the normal
across the pixel, so a highlight thinner than a pixel becomes a soft glint
instead of a broken line. Image cards show their image's own premultiplied colour
unlit, sampled at its pixel centres, and draw after solid objects, far to near, so
an untouched card renders like the 2D image to half-float precision. Meshes stay
on the GPU between frames (up to 128). The frame cache keys a Render scene by what
its scene shows at that frame. The render crate holds no 3D code: it plans the
pass, keeps card images alive for it and calls the renderer the host registered
(`Renderer::set_scene_renderer`); Studio, the CLI and MCP register it. Without one,
Render scene reports that the 3D renderer is not loaded, and viewing a scene node
explains that it has no image of its own.

**Navigating a scene.** While the viewer shows a Render scene node, or an image
with one upstream (the nearest is used), a **3D** row
appears under the viewer toolbar and the mouse moves through the scene instead of
panning the 2D image (untick **Navigate** for 2D pan and zoom): drag to orbit
around the view's target, middle-drag or Shift-drag to pan, scroll to dolly, and
hold the right button to walk (W A S D to move along the view, Q and E down and up,
Shift faster, the mouse to look around, at half the view distance per second).
Double-click or **Home view** returns to the view that matches 2D. The first move
starts a **free view** from the scene's camera; it only films the preview (the
render request's `scene_view`, part of the frame cache key) and never changes the
project or exports. **Scene camera** looks through the scene's camera again.
**Camera from view** moves the scene's camera (the one Render scene films with, or
the scene's first) to the free view in one undo step, keyed at the playhead when
the camera is animated. **Record walk**, while playing, keeps the free view at every
played frame and, when stopped, writes them all as camera position and rotation
keys in one undo step. `veylvik_scene::FreeView` holds the view (target, yaw,
pitch, distance, lens) and its `placement` is exactly what a Camera node needs to
film the same picture.

**Scene guides and assisted camera work.** While navigating, the viewer draws
guides through the camera it looks through; they are overlays, never rendered.
**Guides** toggles each kind: cameras (a body, the cone to the frame it films and
that frame, where 2D layers sit; the camera Render scene uses in amber, others
grey, hidden while you look through it), lights in their own colour (a bulb with
rays; a spot's cone with its angle and aim line; a sun's parallel arrows), the 2D
frame as a dashed rectangle at depth 0 with a faint floor grid level with its bottom
edge and X/Y/Z axes at its centre, camera paths (an animated camera's route with a
dot at every key, cached per revision), and the selected object's box. Hovering a
guide names it; clicking selects its node. **View** jumps the free view to Front,
Top or Side around the same target, back to the scene **Camera**, or along the
selected **Light** (to aim a spot or sun).

**Frame (F)** brings the selected object, or everything, into view. **Keep aimed**
keeps looking at the selection while you walk. **Record walk** plays the range from
its start while you walk, draws the path live in red, and stops by itself when play
stops or wraps round; the walk is then smoothed (half a second, so hand shake goes;
the ends stay put; turns past 360 degrees stay continuous), thinned to a key every
four frames with smooth interpolation, and written in one undo step. **Moves**
writes a ready-made eased move over the play range from the current view, aimed at
the selection: **Orbit** (a quarter turn), **Push in**, **Pull out**, **Crane up**
and **Fly by** (keys every six frames). Recording, moves and **Camera from view**
add a Camera to the scene (merged in front of Render scene) when it has none.

**Moving things in the viewer.** The selected 3D shape, 3D text, image card, light
or camera gets handles; **Edit** (or W, E, R over the viewer) picks **Move**,
**Rotate** or **Scale**. Move shows red, green and blue arrows along X, Y (up on
screen) and Z, and a square that moves freely across the screen; Rotate shows a
ring per axis of the object's own frame, turning that rotation angle a degree per
two pixels across the ring; Scale shows axis handles that stretch and a square that
scales evenly (lights and cameras do not scale). A spot or sun also gets an amber
**aim** handle at the end of its beam: drag it and the light turns to point there.
Drags start only on a handle (anywhere else still orbits), work inside 3D
transforms (world motion is turned into the node's own frame), edit the inspector
draft with a live preview, key the placement at the playhead when it is animated,
and apply on release as one undo step.

**Library looks on 3D objects.** 3D text and 3D shapes take an optional **look**:
any library material, catalogue look or saved material (Library > Materials >
Apply to selection, or MCP `apply_material` with the 3D node as target). A look
replaces colour, roughness and metallic, whose sliders then hide; the inspector
shows the look's Look slider and keyable colours, and **Plain surface** removes it.
Applying a family to an object with a look keeps its finish, like a Text surface.
Looks are shaded by the material kernels' own `material_colour`, with the look's
parameters and studio lighting (`veylvik_render::material_uniforms` and
`MATERIAL_WGSL`), so they cannot drift from 2D: pattern coordinates come from the
mesh's pixel-sized uv (a title's caps use composition pixels, as the 2D title
does; primitives wrap theirs around their size), and each normal is turned into
camera space, where a face looking at the camera faces +z as a flat title does. A
face-on 3D title with a look therefore matches the 2D title with the same material
(no bevel) to within a few percent. Scene lights add GGX specular in the look's
reflectance and, for non-metals, diffuse in the colour the look shows. The 2D bevel
does not apply; flat metal faces mostly reflect their surroundings, as a flat 2D
title's face does. Not yet: geometric bevels, shadows, ambient occlusion, depth of
field and motion blur.

## MCP

Launch a session against a saved composition, or with no file for a new empty
one (1920 × 1080, 24 fps):

```sh
./target/release/veylvik mcp /absolute/path/example.veylvik
./target/release/veylvik mcp
```

The server uses newline-delimited JSON-RPC on stdio and MCP protocol version
2025-11-25. Initialize, then send `notifications/initialized` before using tools.
The tools are `inspect`, `graph`, `get_node`, `sample`, `nodes`, `diagnostics`, `outline_text`,
`apply`, `add_node`, `gold_title`, `particle_look`, `duplicate_branch`, `add_effect`, `undo`,
`redo`, `save`, `render`, `render_sequence`, `render_video`, `replace_sound`,
`preview_image`, `measure`, `compare_look`,
`new_project`, `open_project`, `new_from_media` and `import_media`.
`new_project`, `open_project` and `new_from_media` replace the session's project
(revision 0) and refuse to drop changes made since it was opened or saved unless
`discard_changes` is true; `import_media` adds a Footage node and can match the
composition to the media. `measure` reads numbers back from a rendered frame:
displayed brightness percentiles, the scene-linear mean and peak, the share of
pixels above 1.0, the coverage and the box round everything that is not
transparent, for the output, one node or a region.

`compare_look` measures a rendered frame's look against a reference, to copy a
style: the reference is a still or any media Veylvik imports (a video at
`reference_seconds`, a sequence). Both are measured at one size (the narrower's
width, at most 1920) and region by region: the whole picture and the cells of a
`grid` x `grid` (3 by default), or `pairs` naming a region in each, as shares of
the picture's width and height, when the two are composed differently (the
reference's near layer where it is, ours where ours is). Each region reports:

- distinct **grains** in each 100 x 100 pixels (points brighter than their
  surroundings), how many times brighter than its surroundings a grain is
  (**stand_out**) and how large it is across (**grain_size**: where its light is
  at least half its peak); counts and sizes are as in a frame 1920 wide;
- **fine_contrast**: how much the light varies from its surroundings' average,
  high in crisp glitter, low in a soft mass;
- **streaks**: how much that detail runs one way rather than every way (0 for
  loose specks or a haze, towards 1 for streaks, trails and ribbons; the
  coherence of the light's gradients, weighted by their strength), and
  **streak_angle**, the way most of them run in degrees on the screen (0 across,
  90 up and down, 45 rising to the right), meaningful when streaks is well
  above 0;
- **brightness** on the screen at the 10th, 50th, 90th and 99.5th percentiles,
  the **coverage** (the share lit, brighter than a dark background) and the
  **background**'s level;
- **hues**: the lit pixels' shares of eight hue bands (red, orange, yellow,
  green, teal, blue, violet, magenta) with each band's median saturation, and
  the **grey** share. Shares by band are the reliable way to compare colour:
  an average colour mixes the bands (crimson with some gold and teal averages to
  an orange-red no grain has);
- with moving media and a frame after ours, **shimmer**: the share bright on the
  screen in either of two frames in a row, and how much of that is less than
  half as bright in the other frame.

Each region also gets **advice** in plain words: what to change (more or fewer
grains, grain size, focus, sparkle, exposure, a band's share or saturation,
haze), with the numbers behind it. A video reference is read as a player shows
it (its code values on an sRGB-like curve), which is what a viewer of the
reference sees; `reference_colour: "scene"` reads it as Veylvik composites it
instead (decoded to scene light by its tags, where a Rec.709 video's mid-tones
read lighter). On the live server `compare_look` measures Studio's completed
preview (pause, seek and choose the node with `preview` first); being one frame,
it has no shimmer of ours. In Studio, **Tools > Compare look…** does the same for
the picture in the viewer: choose the reference and the moment in it, and each
region shows its main numbers beside the reference's, with the advice.

The live server (`mcp --studio`) has the same tools working on the open editor,
plus `preview`. There `save`, `render`, `render_sequence`, `render_video`,
`outline_text` and `solve_camera` run in the background: the call returns
`started`, renders go through the editor's render queue and start at once
(`inspect.render_queue`), and `inspect.job` reports the result of an outline or a
camera solve. When Veylvik is updated while a relay is running, its tool results
carry a note asking to restart the MCP server, because its tool list is from the
older build.
`nodes` provides defaults, parameter units/bounds, named ports, and operation JSON
schemas from the document registry. The same registry validates scalar parameters
and supplies input ports to the compiler. The tool list itself stays small (about
40 KB): `apply` and `insert_preset` name the operation types and point to `nodes`
for each type's settings, and every operation is still validated in full when
applied. `add_node` adds one node from a type's defaults with only the settings
you name written over them (a shader given its code starts each control you do
not set at the default its code declares), wires its inputs and returns its id; `gold_title`
adds the Gold title scene (with `as_output` false it is only added, leaving the
output and the display transform alone; it returns the ids of its 3D letters
and camera too) and `particle_look` gives a Particles node one of the
ready-made looks, exactly as Studio does. The commands also cover `markers`,
`annotate` (a node's tag and note), `backdrops` and `connect`, which connects
or disconnects one input of a node and leaves the rest of it alone.
`stand_on_ground` stands a 3D object on the ground of a shot at a point in the
picture: the ray from the filming camera through that point meets the nearest
shadow catcher, the object's base is moved there, and an optional height in
picture pixels scales it to stand that tall at that distance. `match_shot`
reads a frame of the footage for where its light comes from and sets a 3D sun
to match, as Studio's Match the shot does (the live tool runs that same button
on the open editor).

Long headless calls report progress the MCP way: a `tools/call` whose
`_meta.progressToken` is set receives `notifications/progress` messages
(progress, total and a short message) before its result, at most four a second
and always the last. `solve_camera`, `track_surface`, `segment_subject`,
`render_video` and `render_sequence` send them; a call without a token gets its
result only. `render_video` takes
`settings` naming only what differs from the composition's defaults, including
`audio` (`mute`, `music`, `music_gain_db`) and `replace`. `replace_sound` gives a
finished video the composition's sound as it is now without rendering the picture
again: the picture of `video` is copied as it stands into the new file at `path`
with the Sound nodes and footage sound mixed in, which takes about a second where
an export takes minutes. Every mutation, save, or render
requires the current revision from `inspect`. A batch is validated atomically
and becomes one undo step. `apply` with `dry_run: true` changes nothing.

Use focused commands when changing an existing effect. `set_parameter` replaces
one registered parameter with the value shape shown in the `nodes` catalog:

```json
{"command":"set_parameter","id":"UUID","parameter":"stops","value":{"kind":"constant","value":1}}
```

`set_key` inserts or updates a scalar key at an exact rational time:

```json
{"command":"set_key","id":"UUID","parameter":"stops","time":{"ticks":24,"rate":24},"value":2}
```

Key edits preserve existing interpolation and other keys; equivalent timestamps
update the existing key without rewriting its time. A constant becomes a
single-key linear curve. Static parameters such as color and seed use
`set_parameter`. These commands preserve node identity, label, position and wiring,
validate the resulting graph, and participate in the same atomic batch and undo
step. Unknown parameters, wrong value shapes and out-of-range values reject the
batch. Changing a scalar with `set_parameter` replaces its complete curve.

`remove_key` deletes the key at an exact rational time, preserving interpolation
and the remaining timestamps. Removing the last key makes the scalar constant
with that key's value. A missing key rejects the entire transaction.

```json
{"command":"remove_key","id":"UUID","parameter":"stops","time":{"ticks":1,"rate":1}}
```

For larger projects, `inspect` with `{"summary":true}` returns `summary` instead
of `composition`: format, output UUID, node count and operation counts. Both
headless and live sessions also support these read-only queries:

- `graph` with `{"offset":0,"limit":32}` returns node metadata in UUID order,
  without operation parameters. `limit` is 1–128; `next_offset: null` ends the
  list. Labels are capped at 256 Unicode characters with `label_truncated` set
  when needed. Compare returned revisions between pages and restart if changed.
- `get_node` with `{"id":"UUID"}` returns the complete authored `node`.
- `sample` with `{"id":"UUID","parameter":"x","frames":[0,12,24]}` (or
  `"seconds"`, at most 4096 moments) returns the `values` the setting really
  takes there, keys, curves and expressions evaluated; a path such as
  `placement.position` gives three values each. Use it to time sound or other
  work to an animation instead of copying its curves.
- `get_node` with `{"id":"UUID","parameter":"stops"}` returns that registered
  parameter's exact `value`, including its curve when animated, without the rest
  of the node. Parameter names come from the `nodes` catalog.

These queries return the current `revision` (and live `session`), preserve
selection/history, and do not evaluate frames or initialize a GPU. Default
`inspect` behavior still returns the complete composition.

The `render` tool optionally accepts `node` (a UUID) and `region` (an object with
`x`, `y`, `width`, `height`). It returns the rendered region, path, and document
revision. An invalid preview target or region is rejected before GPU creation.

The headless session owns an independent in-memory document. Edits persist only through `save`;
external file edits are not live-synchronized. Save and render can replace the
explicit destination path, except for a referenced input image. The MCP client should expose those actions for user
review. Output currently returns the image path, not inline image content.

To control the open native editor instead, point an MCP client's stdio command at
the relay. Studio listens by default, so no extra flags are needed:

```sh
./target/release/veylvik open example.veylvik
# MCP client command; it can start before or after the editor:
./target/release/veylvik mcp --studio
```

Studio listens on `$XDG_RUNTIME_DIR/veylvik/control.sock`, or on the path in
`VEYLVIK_CONTROL_SOCKET` when that is set. The directory is created with
permissions 0700 and the socket with 0600; an existing directory is accepted only
if you own it and nobody else can read it. A socket left behind by an editor that
did not shut down cleanly is detected (nothing answers on it) and replaced, but a
live one is never taken over: a second editor listens on `control-<PID>.sock` in
the same directory, and the menu bar's **MCP** tooltip shows the path. Pass that
path (or a directory containing `control.sock`) as `veylvik mcp --studio PATH`.
`--control-dir DIRECTORY` puts the socket in another directory, and `--no-control`
turns live control off for that session. Socket paths are limited to 107 bytes by
Unix; a longer path is refused with an explanation. If the default socket cannot
be opened, the editor still starts, without live control, and the struck-through
**MCP** label explains why.

The relay answers `initialize` and `tools/list` itself, so it can be registered
permanently with an MCP client. Each tool call opens a fresh connection to the
editor, which keeps the editor's single client slot free between calls and picks
up a restarted editor automatically. When no editor is running, a call returns a
tool error saying so; when another client holds the editor, the call gives up after
five seconds and says the editor is busy.

Live tools are `inspect`, `graph`, `get_node`, `sample`, `nodes`, `diagnostics`, `apply`,
`duplicate_branch`, `add_effect`, `get_preset`, `insert_preset`, `materials`,
`apply_material`, `undo`, `redo`,
`preview`, `preview_image`, `new_project`, `open_project`, `new_from_media`,
`import_media`, `track_surface` and `segment_subject`.

`track_surface` and `segment_subject` take the same arguments as the headless tools
(parsed by the same code), plus `session` and `revision`, and run in the open editor's
Track surface or Select subject window, so the user watches the progress. They return
`started`; `inspect` then reports `job` with the tool, `status` (`running` with
`progress.completed`/`total`, `done` with `result`, or `failed` with `error`, including
cancellation). A finished track is saved as a reusable Planar track node and a finished
segmentation adds Subject matte and Subject cutout, each one undo step. Live `back_to`
must be 0: the editor tracks backward to the first frame. One job runs at a time.

`new_project` replaces the open project with an empty composition (`width`, `height`,
optional `frame_rate` as `{ticks, rate}` and `frame_count`) and returns its session.
`open_project` and `new_from_media` take an absolute `path` and run on the editor's file
worker like the File menu: they return `started`, `inspect` reports `busy` until the job
finishes, and a new `session` once the project is open (`status` and `error` report
failures). All three refuse while the open project has unsaved changes unless
`discard_changes` is true; nothing is saved implicitly. `import_media` imports an
absolute `path` (video, PNG, OpenEXR, or a numbered sequence with `sequence: true`) into
the current session and revision, exactly like **Import media…**, and selects the new
Footage node when done. With `match_composition: true` an empty composition adopts the
media's size, frame rate and duration; the matching dialog is never shown for live
imports.
`inspect` returns a project `session` UUID and `revision`; both are required for
edits, undo/redo, and preview. Opening a project creates a new session identity,
so an old command cannot target a newly opened project with the same revision.
Edits run on the UI thread, appear in the editor, and share its undo history.
`apply` supports dry runs and uses the same command schema as headless editing.
Unapplied inspector drafts, active node drags, and file jobs block remote changes.
New media paths enter through `import_media` (or the editor). Existing asset references,
including unavailable sources, can remain in live edits; `inspect.unavailable_assets`
reports their load errors. `preview` accepts an
absolute `frame` in 0–1000000 and optional `node`, pauses playback, and requests
an asynchronous GPU preview. Live inspection reports `preview.displayed_time`
for the last successfully displayed frame, separately from the requested frame;
`preview.rendering` is false after either completion or failure.
Live tools do not save or export files; normal UI
file actions remain available. Both transports bound incoming messages to 4 MiB.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked -- --ignored --nocapture --test-threads=1
```

The final command is the mandatory Vulkan check. It fails if no adapter is
available. Default tests leave it explicitly ignored so document/control tests
can run on machines without graphics. Run these checks locally; the repository
does not run GitHub Actions CI. Vulkan tests support software and hardware adapters.

The workspace has seven crates:

- `veylvik-document`: serialization, exact time, curves, graph validation,
  transactional editing, undo/redo, and atomic persistence. No GPU dependencies.
- `veylvik-render`: immutable compiled plans, buffer lifetimes, compute kernels,
  headless rendering, and the SDR output transform. No UI dependencies.
- `veylvik-io`: PNG/OpenEXR decoding, source protection, and path-aware persistence.
- `veylvik-control`: shared MCP lifecycle/framing and bounded local transport.
- `veylvik-cli`: command-line and MCP adapters using those public APIs.
- `veylvik-studio`: native Rust UI, shared-device display, and document controls.

The executor is whole-frame. `PreviewScheduler` runs it on a dedicated worker,
keeps at most one active and one pending request, and replaces obsolete pending
work. Generation and document revision accompany every completion. Cancellation
suppresses old results; it does not interrupt submitted GPU work. A wake callback
can notify a UI without polling. Dropping the scheduler joins the worker.
`GpuPreviewScheduler` shares a host-owned Vulkan renderer. Its GPU completions
carry a `PreviewFrame`. `Rendered` includes the configured OCIO view, if any.
`DisplayReady` already includes exposure and the viewer or host display transform.
Use `rendered()` for measurements and captures. It returns `None` for display-ready
playback pictures. `Renderer::from_device` integrates with a window host on
the same device and queue. Direct `Renderer` calls remain synchronous. Plans, pipelines, and GPU
buffers can be reused. A bounded pool retains up to 128 MiB of idle buffers by
default, within the render budget. Buffers return to the pool only after GPU
completion and readback unmapping. `Renderer::resource_stats` reports allocations,
reuse, evictions, and declared resident bytes; `trim_resources` releases idle
buffers. `render_gpu_cached` additionally retains
completed output in a 64 MiB, at-most-16-frame LRU cache. Exact keys include
compiled dependencies, evaluated parameter bits, crop, and immutable source
identities. Label edits, unreachable nodes, and times evaluating to the same
values can reuse output. Changed sources and parameters invalidate it. Cache
retention counts toward the render budget and yields to memory pressure.
`cache_stats` reports hits/misses/evictions; `clear_frame_cache` releases cache
ownership. Direct CPU renders and intermediate node results are not cached. There is
no plug-in loader, simulation, or Klipp adapter in this version. Scope measurement and presentation conventions are aligned with Klipp; no Klipp crate is linked.

### Displacement maps

Displace samples its image at `pixel - strength * (2 * map.rg - map.a)`.
Here `map.rg` is premultiplied and clamped between zero and map alpha:
straight map red/green values of 0.5 are neutral, 0 and 1 give negative and
positive displacement, and alpha attenuates the effect. Transparent maps are
neutral even when they contain emissive RGB. Positive strength moves image
features right/down where the map is white. X/Y strengths animate independently
within ±8192 pixels. Image sampling is bilinear in linear premultiplied RGBA,
with transparent borders; image HDR and negative values are preserved. Map
values are interpreted in scene-linear space, including imported PNGs after
sRGB decoding. Blur a Noise output for a smooth procedural distortion map.

### Animated fractal noise

Fractal noise produces opaque grayscale values in [0,1] from deterministic
three-dimensional value noise. Quintic interpolation joins lattice cells
smoothly. `scale` sets the first octave cell size in pixels (1–8192), `octaves`
rounds to 1–8 layers, and `roughness` (0–1) multiplies each successive layer's
amplitude. Each octave doubles frequency and the weighted sum is normalized.
`evolution` (−8192 to +8192) travels through the third dimension; keyframe it for
continuous texture animation. Evolution is not a looping phase. All controls
except the integer seed accept animation curves. High frequencies can alias;
this generator does not yet apply footprint-aware filtering. The original
colored cell Noise retains its existing output for saved compositions.

Connect Fractal noise to Displace's map port for smooth diagonal distortion,
or transform and combine maps upstream for other patterns. Its RGB is grayscale
and alpha is one; it is a color texture, not an alpha mask.

### Channels as masks

Channel mask converts an image channel into white premultiplied mask coverage.
Select Red, Green, Blue, Alpha, or scene-linear Rec.709 Luminance
(`0.2126 R + 0.7152 G + 0.0722 B`). The selected premultiplied value is clamped
to `[0, source alpha]` and written to all four output channels. This preserves
transparent boundaries and avoids division by tiny alpha. Negative values
become zero and HDR values saturate at source alpha. Connect Fractal noise to
Channel mask, then connect that mask to Apply mask to reveal an image through
an animated procedural texture. Alpha extraction preserves coverage but replaces
image color with white.

Execution plans freeze scalar animation into immutable `CompiledScalar` snapshots.
Compilation validates keys and precomputes monotone segments; frame evaluation
uses exact rational comparisons and binary search without revalidating every key.
Authoring changes require a new compiled snapshot. The authored curves remain in
the document for editing and serialization; compiled curve storage is CPU memory
and is separate from the GPU resource budget.

Compiled preview plans are reused across node renames, layout changes, frame-rate
changes, and edits to disconnected branches when the preview root, dimensions,
reachable operations, and input wiring are unchanged. The candidate document is
still fully validated. Parameter, topology, resolution, and preview-root changes
recompile; animation continues to evaluate at the current exact time. Key
comparison retains timestamp representation to preserve identical floating-point
evaluation. This complements the GPU frame cache, which compares evaluated render
inputs and therefore also reuses equal pixels across different times.

### OpenEXR image inputs

CLI import, native import, saved image nodes, and MCP rendering accept `.exr`
assets: single-part version-2 scanline EXR (long channel names allowed) with half-
or full-float channels, no subsampling, matching origin-zero data/display windows,
and square pixels, in any compression the decoder reads (raw, RLE, ZIP, PIZ,
PXR24, B44, B44A, DWAA, DWAB). Chromaticities must be Rec.709/D65, or absent (the
EXR default).

Multi-layer files (such as Blender's) group channels into layers by everything
before the last dot: `ViewLayer.Depth.Z` is channel Z of layer
`ViewLayer.Depth`. Only the chosen layer's channels are decoded. The main image is
the top-level R, G, B (and A), else a layer whose last part is `Combined`; it is
scene-linear premultiplied RGBA (alpha 1 without an A channel). A Footage node's
**layer** (`null` for the main image) picks any other layer of a still or of every
frame of an OpenEXR sequence; passes become data with alpha 1: R, G, B layers give
their colour, X, Y, Z layers (normals, positions, motion) fill R, G, B, two-channel
layers fill R and G, and one channel (such as depth Z) fills R, G and B. Studio's
footage inspector shows a **Layer** menu for multi-layer files, listed from the
file header in the background. Values that are not numbers, alpha outside [0,1],
and nonzero RGB at zero alpha are rejected. Tiled, deep, multipart, other colour
spaces and cropped data windows are not imported.

Files are bounded to 256 MiB, headers to 4 MiB/4096 attributes, dimensions to
8192 per axis, and decoded RGBA32F to the smaller of the caller's budget and
128 MiB. Header checks precede pixel allocation; serial decoding uses the same
immutable file bytes that were checked. Original input files remain protected
from save/export overwrites, including EXR inputs. EXR export supports a wider
pixel contract, including emission at zero alpha, so not every exported frame
is currently accepted as an image input.

Expanding an animated parameter's key editor shows a read-only curve preview
with key markers and the current playhead. Linear, Hold, and Ease in/out draw
their actual interpolation shape; the horizontal span runs from first to last
key and the vertical range fits the key values. Invalid drafts omit the plot
until corrected. Editing still uses the exact time/value controls below the
plot, and Apply commits the complete inspector draft as one undo step.

### Renderer diagnostics

The native **View → Render statistics** window and MCP `diagnostics` tool report declared GPU
buffer residency, held frames, idle buffers, allocation/upload reuse, and frame
and vector cache hits, misses, sizes, and limits. Reading diagnostics never
waits for an active render: `snapshot` is null while the required renderer locks
are busy. The headless server reports `initialized: false` until its first render;
inspection alone does not initialize Vulkan. These counters exclude driver and
vector rasterizer scratch allocations and are not total process or VRAM usage.
Diagnostics are read-only and do not change the document revision or clear caches.

### Crash recovery

Studio writes a separate recovery copy of unsaved **applied** edits at most once
every ten seconds while its event loop runs. Copies live in
`$XDG_STATE_HOME/veylvik/recovery`, or `~/.local/state/veylvik/recovery` when the
state variable is unset. Each session has its own private file, published
atomically by a background worker with one active and one latest pending write.
No recovery copy replaces a project or an original image. Image paths become
absolute in the copy so recovery does not depend on the old project directory.

After an interrupted session, the recovery dialog offers available copies;
**File → Recover unsaved work…** reopens that list. **Discard** removes an unwanted
stale copy; **Discard all** asks for confirmation before clearing available stale
copies. Neither action deletes saved projects or active sessions. Running editor sessions are excluded using OS
file locks, which release automatically on a crash. A restored composition is
unsaved and uses Save As. Saving or explicitly discarding it removes its recovery
copies. Failed restores leave the copy intact. Other sessions' copies are
retained. Copies retain the 16 MiB document limit; up to 256 available records
are listed, with no automatic deletion of older unsaved work.

#### After a graphics card failure

When the renderer gives up after a GPU failure (an error in a render, or work on the
card that never finished) while the card itself still takes work, Studio makes a new
renderer on the same card, says so in the status line and goes on. If that keeps
happening (three times within a minute) it stops and asks you to save and start again.

When the card is really lost (the driver reset it), the window is lost with it, since
Studio draws with the same device. Studio then writes the unsaved work, unapplied
inspector draft included, as a recovery copy at once, starts a new Studio and ends.
The new one waits for the old one to close, opens the same project file with the
unsaved work already in it, at the same frame, and says so; saving writes to that
file and removes the copy. If the new Studio cannot start, the copy is listed under
**File → Recover unsaved work…** the next time. Inside a host program (the Klipp
page) the host's device is the host's to replace: the editor says what happened.

Recovery does not include an unapplied inspector draft, undo history, source
image bytes, or edits made since the last completed snapshot. It supplements
normal saving. A recovery storage error is shown; normal project saving remains
available. If storage is unavailable at startup, restart after fixing it to
re-enable background recovery.

### Preferences: what is kept and how it is applied

Preferences has sections for Playback, Audio, Appearance, Workspace,
Performance and Recovery, and three for settings that are also switched
elsewhere in the interface: **Editing** (automatic keyframes; applying
inspector changes to all selected nodes of the same kind), **Viewer and
timeline** (timecode or frame numbers, layer bars, which viewer aids are left
on, thumbnails on nodes) and **Keyboard and layouts** (how many shortcuts were
changed, with a button to the shortcut editor, and how many layouts are
saved). Flipping one of these switches in a menu or panel saves it at once;
the viewer aids, the layer bars and editing several nodes at once are
remembered between sessions (`aids`, `layer_bars`, `spread_edits`).

**New projects** holds what a new composition starts as: its size (1 to 8192
on each side, with HD, UHD, Vertical and Square as shortcuts), its frame rate
(23.976, 24, 25, 29.97, 30, 50, 59.94 or 60) and its length, kept as a number
of frames and shown in seconds; changing the rate keeps the duration. New
composition starts from these, and the start screen's size cards use the rate
and length. A composition made from media still takes the media's size and
rate. **When Veylvik starts without a project** it shows the start screen (the
default), opens the project used most recently (the start screen if there is
none), or starts with an empty composition of the default size. The
**Projects folder** is where Open, Save and Import begin while the project has
no folder of its own, and the **Exports folder** is where frame, video and
sequence exports begin; each is typed or picked with **Choose...** in the
system's file dialog, used only if it is an existing folder, and left empty means the folder Veylvik was started in. These are kept
as `new_width`, `new_height`, `new_rate`, `new_frames`, `launch`,
`projects_folder` and `exports_folder`.

**Editing** also holds how changes are applied and how much is kept for undo.
An inspector change is applied **after a short pause** (the default, 300
milliseconds, adjustable from 100 to 3000) or only **when Apply is pressed**
(or Ctrl+Enter); the viewer shows the change at once either way, and a
pending change is still applied on moving to another frame or node.
**Undo steps kept** (8 to 256, default 64) and **Memory for undo** (16 to 128
MiB, default 128) bound the history; lowering either forgets the oldest steps
at once, and whichever is reached first applies. Kept as `apply_after_pause`,
`apply_delay_ms`, `undo_steps` and `undo_memory_mib`.

**Viewer and timeline** also holds the **preview quality** a session and each
new project starts with (Full, Half or Quarter; the transport's choice changes
it for the session), what the viewer shows **behind transparent areas**
(the checkerboard, black, mid grey or white; never part of a render), whether
to **show video as a player does**, and the
**safe areas** as percentages of the frame (action 90 and title 80 by default,
each 50 to 100), used by the viewer's Safe areas and by the text guides. Guide
lines are drawn with a dark edge so they read on any picture. Kept as
`preview_quality`, `backdrop`, `video_curve`, `safe_action` and `safe_title`.

Veylvik decodes Rec.709 video to scene light by its camera curve, as compositing
needs, and the viewer encodes light for the screen as sRGB; the two curves differ,
so footage's mid-tones look lighter in the viewer than in a video player (a code
value of 0.5 shows at about 0.55). **Show video as a player does** encodes the viewer
with the Rec.709 video curve instead, so imported Rec.709 footage shows its own code
values, as a player shows it; pictures made in Veylvik then look a little darker in
the mid-tones. Only the viewer changes: renders and exports are the same either way.

**Editing** also sets the curve a setting's **first keyframe** makes: linear
(the default) or smooth (`smooth_keys`). It applies to keys added with the
key buttons; a curve's interpolation can still be changed afterwards.
**Viewer and timeline** sets the **timecode at the first frame**, a whole hour
from 00 to 23 (`timecode_hour`): position fields show and accept timecode
from that hour, a timecode typed without hours is taken to be within it, and a
plain number is still a frame. Lengths and the ruler's labels count from the
composition's start and do not move.

**System** holds: whether Studio **listens for live control** (MCP), which
takes effect at the next start and which `--control-dir` overrides
(`live_control`); the **cache folder** for the playback disk cache, typed or
picked with **Choose...**, used only if it is an existing folder (`cache_folder`), with a button
that clears the playback cache now; how many **recent projects** the start
screen lists, 1 to 30 (`recent_kept`), with a button that clears the list
(the projects are untouched); **Reset all preferences**, which sets every
section in the window back to its original values, changed shortcuts and
saved layouts included, and saves nothing until Apply; and **Open the
preferences folder**.

**Apply** saves only what was changed in the window since it opened. A
setting changed elsewhere while the window was open, such as a shortcut, a
saved layout or the timecode switch, keeps its new value; where both changed
the same setting, the window's value is used. Preferences files written by
earlier builds load, with the newer settings at their defaults.

### Layouts, a second viewer and interface scale

A **layout** is which of the library, the inspector and the node and
animation editor are open, and their sizes. **View > Layout** lists four that
come with Studio: **Standard** (all three; Alt+1), **Wide viewer** (no
library, a low editor; Alt+2), **Viewer only** (the viewer with the transport;
Alt+3) and **Graph** (no library, a tall editor; Alt+4), then the layouts
saved with **Save current layout as...**, each with **Remove**. Up to 16 are
kept in preferences as `layouts`, by name (up to 40 characters); saving under
an existing name replaces it, and a seventeenth pushes out the oldest. Sizes
are held within what each panel allows (library 230 to 420 points wide,
inspector at least 340, editor at least 130 and never taking the viewer's
220). A layout does not change the page, the project or what the viewer
shows.

**View > Viewer in its own window** (also a command) opens a second window
titled "Veylvik viewer" with the picture the viewer is showing, fitted to the
window on black, with the same exposure, channel and display transform. It
follows the main viewer frame by frame, including playback. It shows the
result only: no handles, guides or overlays, and no zoom or pan. Double-click
or F11 makes it full screen and Escape leaves that; closing the window
switches the option off. Where separate windows are not available it appears
as a floating panel inside the main window. It is not remembered between
sessions.

**Interface larger** (Ctrl+Plus) and **Interface smaller** (Ctrl+Minus) change
the interface scale in steps of 10% between 75% and 200%, the same setting as
Preferences > Interface scale, kept in preferences.

### Inspector tools

**Copy and paste settings.** Node actions > **Copy settings** (Alt+C) takes
the selected node's settings; **Paste settings** (Alt+V) puts them onto every
selected node in one undo step. Onto a node of the same kind every setting is
pasted. Onto another kind only the settings of the same name are, each tried
on its own and kept only if the node is still valid. Which file a node reads
(`asset`, `layer`) is never pasted, nor are a node's name, connections, tag or
note. The status line says how many settings went onto how many nodes, or why
nothing was pasted.

**Changing several nodes at once.** With several nodes selected in the graph,
a change made in the inspector is also applied to the other selected nodes of
the same kind as the one shown. Only the settings that the change touched are
carried over, with their new values (including keyframes), so the nodes keep
their other differences. The viewer previews all of them and the change is one
undo step. A line in the inspector says how many other nodes are reached and
has a checkbox to switch it off. Nodes of another kind in the selection are
left alone.

**Filter sliders.** The field at the top of the inspector hides the number
sliders whose names do not contain every word typed. Controls drawn by a node
type itself (colours, choices, buttons, text) are not filtered and stay.

Copy and paste shortcuts cannot use Ctrl+C or Ctrl+V in any combination:
those are taken for copying and pasting nodes and text before a command sees
them, and cannot be recorded in the shortcut editor either.

### Undo history and messages

Every undo step is named when it is made, from its commands and the
composition before them: "Add Glow", "Change softness of Shadow", "Key radius
of Blur", "Arrange 6 nodes", "Add a marker", "Change the length". A step of
several commands is named after the node it added, or its first change, with
"and N more"; names are cut at 80 characters. The names are for reading only
and are not saved with the project. **Edit > Undo history** (also a command)
lists the earliest kept state, the steps that can be undone in order, the
current state (marked) and the steps that can be redone (dimmed). Clicking a
row undoes or redoes as many steps as it takes to reach the composition as it
was after that step, stopping at the first step that cannot be done. Up to 64
steps are kept by default (Preferences > Editing sets the number and the
memory limit), and a new change forgets
the steps that could be redone, as before.

The status line shows the latest message only. The last 300 messages are kept
in **Help > Messages** (also opened by clicking the status line), each with how
long ago it appeared and errors in red; **Copy all** puts them on the
clipboard and **Clear** empties the list. Texts that only say work is under
way or finished ("Ready", "Rendering...") are not kept. While the window is
closed, the status line counts the errors that arrived since it was last open.
Messages are kept for the session and not written to disk.

### Automatic keyframes

A setting without keyframes is never animated by changing it: its value simply
changes. The first keyframe of a setting is always added by the artist, with
the key button beside it.

For a setting that already has keyframes, **Edit > Automatic keyframes**
(off by default, kept in preferences as `auto_key`, also a command without a
default shortcut) decides what a change means at a position where the setting
has no key:

- **Off**: the change is a try-out. The viewer shows it, and a bar at the top
  of the window says so and offers **Add keyframe**, **Discard** and **Always
  add keyframes** (which turns the option on and keeps this one). A try-out is
  not applied after the usual short pause. Going to another frame, playing,
  selecting another node, undoing or saving drops it and restores the
  animation as it was, with a note in the status line. **Add keyframe**, the
  inspector's **Apply** and Ctrl+Enter keep it as a keyframe in one undo step.
- **On**: the change adds a keyframe at the current position, and the status
  line says where.

In the inspector the name of an animated setting is drawn in the accent
colour, brighter at a position that has a key, and its hover text gives the
number of keyframes.

At a position that has a key the change edits that key, whichever way the
option is set. The key buttons (the diamond beside a setting, **Add key at
playhead**, **Reset to default** on an animated setting) always add or change
keys, because they are the artist's own request. The rule covers every slider,
number field and viewer handle of the selected node and of the effects
attached to a text, for numbers, colours, vectors and shapes alike: Studio
compares the keys in the pending edit with those of the saved nodes, and keys
that appeared without a key button are the try-out. Keys set in the curve
editor and on the timeline are direct edits and are not affected.

### Putting a layer's frame away

The frame and handles drawn in the viewer around the selected text or layer
are hidden by a click on the picture beside it, so the picture can be judged
clean, and shown again by a click on the text (for other layers, a click
anywhere on the picture) or by selecting the node in the graph. The click does
not change the selection or the project. Mask shapes keep their points, and
nothing is hidden while the pen, the eyedropper, a tracker or 3D navigation is
in use, where a click means something else.

### Commands and shortcuts

Studio's menu-level actions are one list of commands, each with a name, a
group (File, Edit, Add, Playback, View, Help) and a default key. **Find a
command** (Ctrl+K, or Help > Find a command) opens a search field: every word
typed must occur in a command's group or name, Up and Down choose, Enter runs
the chosen command and Escape closes. Commands without a key, such as the
viewer's channel views and overlays or showing and hiding panels, are reached
this way.

**Keyboard shortcuts** (Help menu, or the question mark) lists every command
with its key. Clicking a key and pressing a combination of Ctrl, Shift, Alt
and one key assigns it; Escape cancels. While a key is being recorded no
command runs. A combination that another command had is taken from it, and
the window says which command lost its shortcut. **Clear** leaves a command
without a key, **Reset** restores its default (taking it back from a command
that had been given it) and **Reset all** restores every default. Changes
apply at once and are kept in preferences as `shortcuts`, a map from command
id to key text such as `"save": "Ctrl+Shift+S"`, with an empty text for no
key; only changed commands are stored, and entries naming no command or no
valid key are ignored. Menus show the current keys. A command's key works
while no text is being typed and no dialog holds the keyboard; of two keys
that differ only in modifiers, the one with more modifiers is tried first.

Keys that belong to a tool while it is in use are fixed and not in the list:
Ctrl+Enter applies inspector changes, W, E and R move, rotate and scale in 3D,
F frames the selection, Ctrl+C and Ctrl+V copy and paste nodes, the pen and
text tools' keys, and the question mark.

### Graph tags, notes, backdrops and overview

These help read a graph and never change a render. A node may carry a colour
`tag` (`red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `grey`)
and a `note` of up to 400 characters of plain text over any number of lines;
the command `{"command":"annotate","id":..,"tag":..,"note":..}` sets both. A
composition may hold up to 64 `backdrops`, each `{id, label, tag, nodes}`: a
name of up to 80 characters, an optional colour and one or more existing
nodes; `{"command":"backdrops","backdrops":[...]}` replaces the list. Removing
a node takes it out of its backdrops, and a backdrop left without nodes is
removed. Projects without any of these save exactly as before; projects with
them cannot be opened by builds from before they existed.

In Studio a node's menu has **Colour tag**, **Add a note...**, **Backdrop
around N selected node(s)** and **Take out of the backdrop**. A tag colours
a band behind the node's name and a bar down its side, and the node's tile in
the overview. A note is written under the node (once the graph is zoomed to
40% or more), marked by a folded corner at any zoom, and added to the node's
hover text. A backdrop is not a box with a position of its own: it is drawn
around its member nodes wherever they are, so it survives Auto arrange. A node
belongs to at most one backdrop made this way (framing it again moves it).
Clicking a backdrop's name selects its nodes, which can then be moved
together; its menu renames, recolours or removes it (the nodes stay). When
part of the graph is outside the panel, an **overview map** appears in the
panel's lower right corner with every node, tagged ones in their colour, and
the visible part outlined; clicking or dragging in it moves the view there.

**Thumbnails on nodes** (Nodes > **More** > **Thumbnails on nodes**, off by
default, kept in preferences as `node_thumbnails`) draw a small picture of
each image node's own output in the lower right of its tile, once tiles are
drawn at 45% zoom or more. Pictures are made one node at a time on a worker,
only while Studio is idle (not playing, no unapplied edit, the viewer up to
date, nothing being dragged) and after the current frame has stood still for
0.35 seconds. Each is a full render of that node's branch at the current
frame, reduced on the GPU before it is read back, at most 112 pixels on its
longer edge. A picture is kept until that node, anything upstream of it, the
composition's size or the frame changes; renaming, tagging or annotating a
node does not remake it. Nodes that output a scene, lights or data have none,
and neither has a collapsed group's tile. A node whose branch cannot render
shows no picture and is not tried again until it changes.

### Timeline: markers, sound and layer bars

**Markers** are named points in time stored in the composition (`markers`: a
list of `{time, label}`; at most 256, in strictly rising time, one at each
time, labels up to 80 characters without control characters, times within
0..86400 seconds). They never change a render. A composition without markers
saves exactly as before; one with markers cannot be opened by builds from
before markers existed. The command `{"command":"markers","markers":[...]}`
replaces the whole list in one undo step, also over MCP. In Studio, **M** or
Edit > **Add a marker here** adds one at the current position, each shows as a flag
with its name on the ruler, clicking a flag goes there, its right-click menu
renames or deletes it, and comma and period go to the previous and next
marker. Markers beyond the composition's last frame are kept but not shown.

**Sound** is drawn as a strip under the ruler when the composition's footage
has any: mixed the same way as export, on a worker, at 8 kHz, reduced to 2048
peak levels (the louder channel), and remixed only when a footage node, its
timing, or the composition's length or rate changes. Quiet material is drawn
up to four times larger so its shape can be read; the strip is a picture of
the sound, not a level meter. Only the first ten minutes are drawn.

**Layer bars** show, under the ruler, when each footage clip and each Fade is
on screen (the first eight; **View > Layer bars on the timeline** hides them, and they
are not shown while the editor is hidden). Dragging a bar slides the layer in
time; dragging its start or end trims it. Moves are in whole frames, previewed
while dragging and committed on release as one undo step. For footage,
sliding changes `start`; trimming the start moves `start` and `source_in`
together, so the end stays where it was; trimming the end sets `source_out`
(a clip with no `source_out` first gets one where the composition ends). For
a Fade, sliding moves `start` and `end` together and the ends move `start`
or `end`. A layer never starts before time zero, never becomes shorter than
one frame, and a Fade keeps room for its fade-in and fade-out. While
dragging, an edge that comes within six points of the playhead, a marker,
another bar's edge or the composition's start or end lands on it; holding Alt
drags freely. Clicking a bar selects its node. A bar with a lighter end is open-ended: it runs as long
as the media or the composition does.

### Viewer aids

The viewer's toolbar has a choice of what to look at: **Colour**, **Red**,
**Green**, **Blue**, **Luminance** or **Alpha**. A single channel and the
luminance (Rec.709 weights) are shown as grey after the view exposure and the
display transform; Alpha shows coverage directly, independent of exposure.
The **Overlays** menu draws aids over the picture: **Safe areas** (action safe
at 90% and title safe at 80% of the frame), **Centre**, **Thirds**, a **Grid**
in composition pixels whose spacing stays round (1, 2, 5, 10, 20, 25, 50, 100
and so on) and at least 48 points apart at any zoom, **Rulers** along the top
and left in composition pixels, and **Colour under the pointer**: the
position in composition pixels and the straight (unpremultiplied) scene-linear
red, green and blue with the alpha of the rendered pixel there, unclamped, with
a swatch. The value is read back one pixel at a time away from the interface
thread, of the frame as previewed, so at a reduced preview quality it is the
nearest rendered pixel. The aids follow zoom and pan, are hidden while the
viewer is full screen, are kept for the session only, and never change the
composition, a render or an export.

The node and animation editor below the viewer opens 420 points tall and can
be dragged taller, but the viewer always keeps at least 220 points of height.

### Pasting and dropping files

Files reach Studio in two more ways than its menus. **Paste**: with files
copied in a file manager, Ctrl+V while no text field is being typed in takes
them. The clipboard's text is read as files only when every line is an absolute
path or a `file://` address (percent-escapes decoded, an optional host name
dropped, and a leading `copy` or `cut` line ignored) and the file exists;
any other text is pasted as usual, for instance as nodes. **Drop**: files
dropped on the window are taken the same way, with a hint over the window
while they are held there. A `.veylvik` project opens (asking about unsaved
changes, and discarding the rest of the batch). A video (`mp4`, `mov`, `m4v`,
`mkv`, `webm`, `avi`, `mpg`, `mpeg`), a `png` or `exr` image, a `.veyseq` or a
`sequence.json` is imported at the graph's insertion point: the first may
offer to match an empty composition to it, the rest are placed as they are.
On the start screen a media file starts a new composition matched to it.
Anything else is refused with a message. Up to 32 files wait and are taken one
at a time, each through the ordinary open or import path. Drops arrive only
where the windowing system delivers them: on X11, and not on Wayland with the
windowing library Studio uses now (winit 0.30), where pasting is the way.

### Timecode

Positions in time are shown as timecode by default: the transport's position
field, the composition's length beside it, the In and Out fields of the
playback range, and the ruler's labels. Timecode is HH:MM:SS:FF counted at the
composition's frame rate rounded to a whole number. At 30000/1001 and
60000/1001 it is drop-frame, written HH:MM:SS;FF: frame numbers ;00 and ;01
(;00 to ;03 at 59.94) are skipped at the start of every minute except each
tenth, so the reading follows elapsed time and one hour is exactly 01:00:00;00.
Other fractional rates (24000/1001) count at their nominal rate without
dropping, so their reading runs slightly slow against the clock. A position
field accepts a full timecode, the shorter forms MM:SS:FF and SS:FF, or a plain
frame number, and still scrubs when dragged. The ruler labels whole seconds
when there is room, leaving out leading zero hours and minutes. The
**Timecode** / **Frames** button in the transport switches every one of these
to frame numbers and back; the choice is kept in preferences (`time_display`).
The cache counter, key tooltips and the curve editor's ruler still count
frames.

### Start screen

Studio started without a file opens on the start screen, below the top bar;
**File → Start screen** shows it again, and **Go to the editor**, a page tab or
opening anything leaves it. **New composition** cards make an empty composition
at once (HD 1920 × 1080, 4K UHD, Vertical 1080 × 1920 or Square, at 24 frames a
second and ten seconds); **Custom** opens the New composition dialog and **From
a video or image** matches a composition to a chosen file. **Recent projects**
lists up to twelve projects opened or saved here, newest first, each with a
picture, its folder and how long ago; clicking one opens it, **Open a project**
asks for a file, and the context menu removes an entry. Projects whose file is
gone are dropped. **Templates** offers the Gold title in a new HD composition
and the library's Templates tab. Any choice that replaces the open project asks
about unsaved changes first. The list is `recent.json` in
`$XDG_STATE_HOME/veylvik` (`~/.local/state/veylvik`), and the pictures are PNGs
of at most 480 pixels in `$XDG_CACHE_HOME/veylvik/thumbnails`
(`~/.cache/veylvik/thumbnails`), named by a hash of the project's path. A
picture is the frame in the viewer, taken when the project is first shown and
again after each save, read back and scaled on a worker thread.

### Pages

The top bar switches the window between four arrangements of the same panels;
nothing in the project changes. **Compose** (`Ctrl+1`) is the full editor:
library, viewer, inspector and the node or animation editor. **Animate**
(`Ctrl+2`) shows the animation editor in a taller panel of its own size and
keeps the library on the left. **3D** (`Ctrl+3`) hides the editor (the
transport stays); its left panel has a **Scene** / **Library** switch: Scene
lists the document's 3D nodes as Objects, Cameras, Lights and Structure, and
clicking one selects it; Library is the same library as on Compose, so
materials and templates are in reach (collapsed to its rail it keeps a Scene
button). **Export**
(`Ctrl+4`) hides the editor and replaces the inspector with the list of exports
(the render queue: what is rendering with its progress, waiting and done, with
Start queue, Pause after current, Clear completed, and Cancel, Retry and Remove
on each job), an **Export** button and **This frame**. Entering the page, the
Export button, **File → Export video…** and **Export image sequence…** open the
**Export** dialog: Video or Image sequence, the delivery cards (or the two
image formats) with the current choice selected, and **More settings**, which
expands the dialog in place with format and quality, size, frame rate, range,
sound, background and software encoding for a video, or range and folder name
for a sequence (**Fewer settings** folds them again). A line shows what will be
made. **Export** asks where to save and then renders: a job queued from this
page is started at once. **Cancel**, Escape or closing the dialog exports
nothing. A video saved over an existing file replaces it when the save window's
overwrite question was answered yes: the render is written beside it and takes
its place only when it has finished, so a failed or cancelled render leaves the
old file. Image sequences and single frames still need a new name.
Leaving Compose remembers whether the editor was shown and
whether it showed nodes or curves, and returning restores that. **File → Export
video…**, **Export image sequence…** (`Ctrl+Shift+E`) and the **Render** button
open the Export page.

### New compositions and format settings

**File → New composition…** (`Ctrl+N`) creates a composition with one transparent Background node.
Choose a format card (HD 1920 × 1080, 4K UHD, Vertical 1080 × 1920, Square, HD 720,
2K cinema 2048 × 1080, 4K cinema 4096 × 2160, Vertical 4K), a frame rate (23.976,
24, 25, 29.97, 30, 50, 59.94 or 60, stored as exact fractions such as 24000/1001)
and a length (5, 10, 15 or 30 seconds, 1 or 2 minutes). **Custom** in each row
reveals the manual fields: width and height up to 8192 pixels (with Swap), frames
every so many seconds, and a length in seconds or frames. The length is kept in
seconds, so changing the frame rate changes the frame count, not the duration. A
summary line shows the result before creating it. The same dialog serves
Composition settings, opening on Custom wherever the current values are not a
preset. Dialogs open centred on the window and can be dragged. File dialogs come from
the desktop's file chooser; Studio passes its window as their parent, so they
open as dialogs over it at their own size even when Studio is fullscreen. Unsaved work is protected by the same Save/Discard/Keep editing
flow as opening another project. **File → Composition settings…** changes canvas, frame count, and
frame rate together as one undo step. Resizing changes the canvas bounds; it does
not scale node coordinates. Animation keys retain their times in seconds, while
frame indices use the new frame rate. Format dialogs isolate their drafts and
block live MCP mutations until applied or closed.

MCP `apply` accepts `{"command":"frame_rate","frame_rate":{"ticks":30000,"rate":1001}}`
and `{"command":"frame_count","frame_count":144}` alongside `resize`. These
commands can be placed in a single atomic batch. Numerator and denominator must be positive; invalid batches leave the
composition and history unchanged.

Saved `frame_count` is in 1–1000000 and defines playback frames 0 through count−1.
Older documents without the field default to 240 frames. Changing length preserves
keys outside that interval; explicit headless renders and live previews can still
request them. The first sequence-export dialog uses the composition range, then
retains any custom range for that editor session. The 10000-frame limit per export
still applies, so longer compositions require a smaller export range. The motion
example is 96 frames and the procedural example is 144 frames, both at 24 fps.

## Gradients

**Gradient** generates opaque grayscale values from black to white. Linear mode
projects each pixel onto the line from `(start_x, start_y)` to `(end_x, end_y)`;
radial mode uses the start as its center and the endpoint distance as its radius.
Coordinates refer to integer pixel centers, matching transforms and ellipse masks.
Values clamp to 0..1 outside the ramp. Coincident endpoints, or a span shorter
than one millionth of a pixel, produce opaque black. All four coordinates animate.

Connect **Colorize** to map the ramp to HDR or transparent colors. For a glow,
use a bright low color and a dark or transparent high color. Connect **Channel
mask** in Luminance mode to convert the ramp into white alpha coverage before
using it as a mask; the generator's own alpha is always one.

When directly previewing the selected gradient, drag its start/end handles in
the viewer. Radial mode also draws the radius. As with ellipse handles, these
are inspector drafts until Apply, preserve existing animation modes, and remain
separate from pan/zoom and exported pixels.

## Sound

A **Sound** node (`sound`) puts an audio file on the timeline: wav, mp3, flac,
ogg, opus, m4a, aac or aiff, or the sound of a video. `timing.start` places it,
`source_in` and `source_out` trim it, and **Gain** sets its level in decibels
(−60 to 12, read where the sound starts). It makes no picture and its output
connects to nothing; it cannot be viewed or be the composition's output. Every
Sound node that is not bypassed plays in Studio's preview, shows in the
timeline's waveform, has a layer bar that moves and trims it like footage, and
is mixed into video exports together with the footage's own sound (footage
keeps its recorded level). **Import media**, pasting or dropping an audio file,
and `import_media` over MCP add one, starting at the first frame; Add > Time
and motion > Sound adds an empty one. The export's extra music file still
exists for a track that is not part of the project. Collect project does not
copy sound files yet.

## SVG drawings

**Import media**, pasting or dropping a file, and the `import_media` tool of both
MCP servers accept an `.svg` drawing (up to 16 MiB) and add it as vector shapes,
fitted to 80% of the frame and centred. Every filled shape and every stroked
line becomes closed path geometry in composition pixels (a line is turned into
its outline), with groups' transforms applied. Each shape gets a **Path** (its
outline), its paint and a **Mask** joining them; the layers are merged back to
front, and the last merge is the drawing. The paint is a **Solid** of the
shape's colour, or for a gradient a **Gradient** through a **Colorize** from its
first stop's colour to its last, along the gradient's own line (or out from its
centre). A group's clip path becomes one more Path, and each shape in the group
takes its mask through a **Combine mask** (intersect) with it, so a tile rounded
by a clip stays rounded. A
shape's Path is ordinary editable geometry: connect it to the Outline input of
**3D text** to extrude it, so a logo becomes a 3D object, one piece per shape
with its own depth and material.

The headless `import_media` takes three options for drawings: `shapes` keeps
only the shapes with those numbers (1 is the first), `scale` (0.05–1) sets how
much of the frame the drawing fills, and `width` and `height` fit it to a frame
of another size, so it can stand inside an **Own size** branch of that size.

Limits, stated rather than guessed around: a gradient keeps only its first and
last colours, the innermost clip of nested ones is used, no text, embedded
pictures, patterns or masks (their count is reported as left out), at most 64
shapes, and the usual 4096 commands per path. Reading uses the `usvg` library.

## OpenFX plugins

The **OpenFX effect** node runs an OpenFX image-effect plugin (`.ofx.bundle`). Plugins are
looked for in `OFX_PLUGIN_PATH` (folders separated by `:`), `/usr/OFX/Plugins` and
`/usr/local/OFX/Plugins`; `veylvik ofx list [FOLDER...]` lists what is found and
`veylvik ofx describe BUNDLE INDEX` prints a plugin's inputs and settings.

Plugins run in a helper process, `veylvik ofx-worker`, never in Studio or the renderer itself: a
plugin that crashes or hangs (two minutes a frame) fails that node's render with a message and
the next render starts a new helper. Frames go to the helper and back in shared memory (a memory
file only the two processes share), falling back to pipes if it cannot be made.

What a plugin sees:

- premultiplied, scene-linear Rec.709 RGBA float frames of the composition's size, at full
  resolution (render scale 1), whatever the working space (inputs are converted to Rec.709);
- time in frames of the composition (frame 0 is its start);
- its settings as stored on the node (`settings`, by the plugin's own names): numbers as a list of
  values per channel, each keyable; text; and curves (a curve setting's `[key, value]` points per
  curve, in key order, not animated). Settings left out keep the plugin's defaults. The host
  evaluates curves for the plugin with a monotone cubic through the points (no overshoot, flat
  beyond the ends).

In Studio the inspector shows the plugin's settings. A number setting's key button adds a key at
the playhead (or removes the one there); once keyed, changing it where it has no key is a try-out,
kept with Add keyframe or Ctrl+Enter, as for every other setting. Switches and choices do not
animate (the host tells plugins so). A curve setting has a curve editor: drag a point, double-click
to add one, right-click to remove one. "Default" returns a setting to the plugin's own. Keys on
OpenFX settings are not shown on the timeline or in the curve editor yet. Ports are named by the
plugin clip they feed (Source, A, Mask, ...), or "(not used)".

Ports: `source`, `input_2`, `input_3` and `mask`, in that order, feed the plugin clips named in
`clips` (in Studio: its picture inputs in order, then its mask). With no plugin chosen the source
passes on unchanged; with nothing connected either, the node is clear.

Plugins that read other frames (frame holds, time offsets, retimes, time blurs) work: such a
plugin names, before each render, which frames of each input it needs, and with `other_frames`
set on the node (Studio sets it from the plugin's own description) Veylvik renders each of those
inputs at those frames as well and hands all of them over. They are kept like any other frames
in the caches, and a frame's name includes the frames it was made from. At most 64 frames of an
input a render; a fractional frame of footage is the frame at or before it. The plugin sees the
composition's length as its clips' frame range.

Not supported yet: on-screen handles, OpenGL, CUDA or Metal rendering, stereo views, and 8- or
16-bit-only plugins. `VEYLVIK_OFX_TRACE=FILE` records whatever a plugin asks of the host that
the host does not have.

Speed: each OpenFX node reads its inputs back from the graphics card and uploads its result. With
shared memory, a plugin that does nothing costs about 8 ms a frame at 1080p and about 33 ms at 4K
(release build, measured with openfx-misc's NoOp); the plugin's own work comes on top.

## Nuke scripts

`veylvik import-nuke SCRIPT.nk NEW_FILE` (or File > Import Nuke script in Studio) rebuilds a Nuke
script as a new composition. Size, frame rate and frame range come from the Root; nodes are wired
as the script's stack wires them (the most recent push is input 0, so a Merge's B is its
background and A its foreground) and keep their places in the node graph.

| Nuke | Veylvik | Carried over |
|---|---|---|
| Read | Footage | file; a sequence (`%04d`, `####`) stands in with its first frame: import it with Import sequence |
| Constant | Solid | colour |
| Merge2 | Merge, or Blend | over; plus, multiply, screen, difference, max, min, overlay, soft-light and `mix` become a Blend; other operations are laid over and noted |
| Grade, ColorCorrect | Colour correct | gain (times multiply), lift, gamma; ColorCorrect also saturation and contrast. Per-channel values take their red channel; black point, white point and offset are noted, not carried |
| Transform | Affine | translate, rotate, scale, center; y and turns are flipped to Veylvik's top-down, clockwise convention. Skew is noted |
| Blur | Blur (gaussian) | size as radius (size / 2) |
| Text2 | Text over its input | the message, centred; place it by hand |
| Write | the output | |
| Dot, NoOp, Viewer | passed through | |

Keyed knobs (`{{curve x1001 1 x1050 2}}`) become smooth keys, with the script's first frame at
Veylvik's frame 0. Every other node, groups and gizmos included, passes its first input on and is
named in the report (`not_rebuilt`), with what was carried over only roughly in `notes`: nothing is
dropped silently. Expressions are not evaluated.

## Linked to an editor

A video editor can hand one clip of its timeline to Veylvik and get the finished picture
back in its place. The two stay separate programs: the editor only starts `veylvik` and
reads its answers, and Veylvik knows nothing about the editor beyond a small file. That
file is the whole agreement, version 1.

**The link file** is JSON, kept beside the project as `NAME.veylvik.link`:
`protocol` (1), `host` (the editor's name as shown, such as "Klipp"), `clip` (the clip's
name as shown), optional `clip_id` (the editor's own, kept and never read), `media` (the
clip's original file, a full path: the project reads it directly and nothing is copied),
`source_in` and `source_out` (the part of the media the clip uses, exact seconds as
`{ticks, rate}`, out exclusive), `handles` (extra frames wanted on each side, at most
600), `frame_rate` (frames a second as `{ticks, rate}`), `width` and `height` (the
editor's frame), optional `playhead` (the clip frame to show first), `result` (where the
picture goes: a full path to a `.mov`), and optional `notify` (`socket`, `message`).
Fields this build does not know are ignored; a file of a later `protocol` is refused
with a message to update Veylvik.

**The commands**, each answering with one line of JSON:

- `veylvik link info` says that Veylvik is here: its version, the protocol it speaks
  and where Studio is.
- `veylvik link new REQUEST.json PROJECT.veylvik` makes the project: a composition of
  the editor's size and rate holding the clip's own media, as long as the clip plus the
  handles the media really has (reported as `before` and `after`), with markers **Clip
  starts** and **Clip ends**. It never replaces an existing project.
- `veylvik link send PROJECT.veylvik [--socket PATH]` renders the whole composition,
  handles included, to `result` as ProRes 4444 with straight alpha and the
  composition's sound, replaces an earlier result only once the new one is complete,
  and then tells the editor: `notify.message` is written as one line to `notify.socket`
  (or to `PATH`) exactly as the editor gave it, and one line is read back as `reply`. An
  editor that does not answer is not an error: the answer says `notified: false` with a
  note. Progress goes to standard error, each line ending in `done/total`.
- `veylvik link show PROJECT.veylvik` prints the stored link, or `null`.

The result's first frame is `before` frames ahead of the clip's first frame, so the
editor places it with that offset.

**In Studio** a linked project shows **Linked to** and the editor's name beside the
pages, and opens on the frame the editor was showing. **Update in** the editor (also in
the File menu, Ctrl+Shift+U) saves the project, renders it with a progress bar and
Cancel, and tells the editor. The frames outside the two markers are the handles.

Limits: the result is standard range (highlights above white are not carried), its
sound is AAC, and a moved media file or result breaks the link, whose paths are full
paths. The
editor takes the clip's first frame to be at **Clip starts**: moving the footage earlier or
later inside the composition shifts what the editor shows, and a composition made
shorter than the clip leaves the clip's end empty in the editor. A project that is not linked is unaffected by all of this.

## Inline MCP preview images

The headless MCP server exposes `preview_image` for visual feedback without a
file export. Supply the current `revision` and exact `ticks`/`rate`; optional
`node` and `region` select the same render root and crop as `render`.

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"preview_image","arguments":{"revision":0,"ticks":24,"rate":24,"max_edge":512}}}
```

The result includes a standard MCP PNG image content block and small structured
metadata containing revision, node, time, image dimensions, and source region.
Image data is excluded from the text/structured metadata. `max_edge` defaults to
512 and accepts 1..2048; images are never enlarged. `alpha: true` (also on
`render`) shows the picture's alpha as grey instead of its colour: a matte check
for any node. A picture whose PNG would not
fit one message (2.9 MB) is refused with advice to lower `max_edge` or to ask
for a `region`, which shows part of the frame at full size. Area filtering happens in
linear premultiplied color before conversion to straight-alpha sRGB PNG. HDR is
clipped at the existing SDR export boundary, and transparency is preserved.

This size limit applies to the returned image. The graph still renders at its
composition resolution, with the renderer's existing memory limits. The tool
creates no files and changes neither document revision nor undo history. The
live editor's `preview` tool remains an asynchronous seek/display operation.

The live editor also exposes `preview_image`, requiring `session` and `revision`
from `inspect` and accepting the same `max_edge` bound. First use `preview` to
pause/seek, then wait until `inspect.preview.rendering` is false. Capture rejects
playback, incomplete previews, and an older frame left visible after a render
failure. `inspect.preview.playing` reports playback explicitly.

Live capture reads an immutable completed GPU frame on a background worker with
one active and one queued job. Editing remains available while readback and PNG
encoding run. Returned session, revision, frame, and time identify the captured
snapshot even if the project changes afterward. The image contains applied
composition pixels, excluding inspector drafts, viewer exposure/alpha settings,
and overlays; metadata reports `inspector_draft` and
`viewer_settings_applied: false`. No file is created, and capture does not change
selection, playhead, document history, or viewer settings.


## Growing and shrinking masks

**Grow/shrink mask** (`morphology`) reads input alpha and produces a white
premultiplied mask. Positive radius expands coverage using the maximum alpha in
a square neighborhood; negative radius contracts it using the minimum. Radius
animates from −256 to +256 pixels and rounds to the nearest integer, with half
values rounded away from zero. Samples outside the canvas are transparent, so
erosion also contracts shapes touching the canvas boundary.

At radius zero the result is still white alpha coverage, not the original RGB.
Use **Channel mask** first when coverage comes from image luminance or another
color channel. Follow with **Blur** to soften the edge, **Colorize** to tint it,
or connect it to **Mask** to limit another image. The square neighborhood is
implemented as two separable GPU passes; corners are square rather than circular.


## Combining masks

**Combine masks** (`combine_mask`) combines alpha from `mask` and `other`,
ignores their RGB, and outputs white premultiplied coverage. It supports soft
edges rather than thresholding them. With input alpha `a` and `b`:

| Mode | Coverage |
|---|---|
| Union | `a + b − a*b` |
| Intersect | `a*b` |
| Subtract | `a*(1−b)` |
| Exclude overlap | `a*(1−b) + b*(1−a)` |

Subtract is directional: it removes `other` from `mask`. These are soft-alpha
operations; for example intersecting two half-covered pixels gives one-quarter
coverage, and subtracting a soft mask from itself can retain fractional edges.
For an outside outline, connect **Grow/shrink mask** with a positive radius to
`mask` and the original shape to `other`, then choose Subtract. Follow with
**Colorize** for a colored outline or **Blur** for a halo. Combine masks can also
intersect moving shapes or cut holes in image-derived mattes.


## Branch duplication over MCP

Both headless and live servers expose `duplicate_branch`. Supply `revision` and
`node`; live requests also require `session`. The result includes the copied
`root`, `copied_nodes`, and a `mapping` object from original UUIDs to copied UUIDs.
The operation is one atomic undo step and preserves composition output, animation,
shared ancestors, and asset references. It writes no source files.

`dry_run: true` validates the proposed transaction without changing revision,
history, selection, playback, or preview. Returned IDs are provisional: a later
commit generates fresh IDs, so use the mapping returned by that committed call.
Live copies are placed outside existing graph bounds and selected for preview.
Headless copies retain stored positions; use `place` commands or Studio's Arrange
when a different layout is needed. Live mutations require applied/reverted
inspector drafts; dry runs inspect the applied document.


## Files a composition may read

A composition names files: footage, images and sequences, the file kept beside a host's media key, LUTs, sounds, 3D models and OpenColorIO configurations. Since a project can come from someone else, these names go through one check (`veylvik_document::access::resolve`) before anything is read. A composition that is *confined* reads only inside its own folder. The check refuses empty or absolute names, any `..` or root part, and a link inside the folder that leads out of it (compared after resolving links on both sides). A refused file is an unavailable source with that reason. A queued render or export of a composition that names one is refused before it reads anything. Image sequences already keep their frames inside the sequence's folder.

- **Inside a host** (`Project::hosted_by`, so every `ClipSource`): always confined. The host's own media come through the host, not the disk.
- **A project file in Studio**: a project opened for the first time that names files outside its folder opens confined, and Studio asks: *Allow* reads them and remembers the project file in `$XDG_STATE_HOME/veylvik/trusted.json`; *Open without them* leaves them unread. Projects saved in Studio, and the ones in the recent list when this check arrived, are trusted. Saving a confined project under a new name does not trust it. A file the artist imports in the session is read wherever it is.
- **The command line and the MCP servers** act on the artist's own instructions and read anywhere.

## Compiled GPU programs

The first time a graphics driver compiles one of Veylvik's GPU programs it can take many
seconds; the material program alone took 18.7 s on an RTX 4080. Veylvik keeps what the
driver compiled in a file, so this is paid once per driver and graphics card, not once per
program start or build: `$XDG_CACHE_HOME/veylvik/pipelines` (else `~/.cache/veylvik/pipelines`),
one file per card. Measured with the driver's own cache empty: starting a renderer 6.9 s
without it and 0.45 s with it, compiling one composition's programs 19.7 s and 0.07 s.

The file is read only when whole (a header with its length and a checksum); a damaged or
foreign file starts an empty cache. It needs `wgpu::Features::PIPELINE_CACHE` on the
device, which Veylvik asks for where the driver offers it.

A host making its own renderer calls `Renderer::use_pipeline_cache(folder)` right after
making it, `Renderer::pipeline_cache()` gives the cache to its own GPU code (the 3D renderer
takes it in `Engine::with_cache`), `Renderer::save_pipeline_cache()` writes it, and
`Renderer::compile_for(plan)` / `compile_kernels()` compile beforehand on a thread of the
host's and write the cache when done. `ClipSource::compile()` does this for a host's
composition; a clip source whose composition films a 3D scene registers the 3D renderer
itself when the host has none.

## GPU working-memory budget

CLI renders, headless MCP rendering, and Studio share the optional
`VEYLVIK_GPU_BUDGET_MIB` environment setting; accepted values are decimal
integers from 64 to 16384. With no setting the budget follows the graphics card:
half its memory, between 256 and 8192 MiB, leaving the rest for the desktop,
video decoding, AI models and other applications. The card's memory is read from
the kernel (`mem_info_vram_total`) or from `nvidia-smi`; when neither answers the
budget is 2048 MiB. Studio's Preferences have the same choice: automatic, or a
fixed figure. A render that needs more than the budget fails with a message that
names both figures. For example:

```sh
VEYLVIK_GPU_BUDGET_MIB=1024 ./target/release/veylvik open project.veylvik
VEYLVIK_GPU_BUDGET_MIB=1024 ./target/release/veylvik render project.veylvik frame.png
```

Set it when starting the process. Studio applies it before sharing the renderer
with workers; headless MCP reads it when rendering first initializes Vulkan.
Invalid settings fail rendering explicitly, while headless document inspection
and editing remain available without initializing the GPU. Live MCP diagnostics
and the Stats window report the effective limits.

Smaller budgets also reduce the idle pool to at most one-quarter, frame cache to
one-eighth, and vector cache to one-sixteenth of the budget. Larger budgets retain
the usual cache caps. The budget covers declared GPU buffers, including held
frames; it excludes driver allocations, vector rasterizer scratch, and UI
textures. Device buffer-size limits and existing image-decoding limits still
apply. Increasing this setting does not change rendering quality or pixel values.


`check` validates the graph and decodes reachable image assets one at a time,
without initializing Vulkan or applying a GPU budget. Its JSON reports
`working_bytes` for the compiled plan and `source_bytes` for decoded inputs.
A valid check confirms document and asset validity; rendering still enforces the
configured budget, held-frame accounting, and device limits.


## Editable glow and outline recipes

Search **Glow effect** or **Outline effect** in Add node. Each recipe expands
around the selected image into ordinary, editable nodes and one undo step. The
new composite becomes the preview; the composition output stays unchanged.
Nodes are placed together without overlapping the existing graph.

- **Glow:** an 8-pixel Blur, +1-stop Exposure, and additive Blend with the original.
  Edit radius and exposure to control spread and brightness. This blurs the full
  image rather than selecting only highlights; scene-linear RGB can exceed one.
- **Outline:** a 4-pixel Grow/shrink mask, Subtract of the original alpha,
  white Colorize, and Merge over the original. Edit width and the Colorize
  highlights color to customize it. It follows alpha coverage and uses a square
  neighborhood; a fully opaque canvas has no outside space for an outline.

MCP `nodes` includes a `recipes` catalog. Both servers expose `add_effect` with
`revision`, `input` UUID, and `recipe` (`glow` or `outline`); live calls also need
`session`. Optional `dry_run` validates without changing the document or editor.
The returned `root`, `added_nodes`, and `roles` identify the new graph. Glow roles
are `blur`, `brightness`, and `composite`; outline roles are `grow`, `outline`,
`color`, and `composite`. Use those IDs with `get_node` and `set_parameter` to
edit controls. Dry-run IDs are provisional; use committed IDs for later edits.
Headless recipe nodes use automatic layout; live nodes receive explicit positions.


Solid and Colorize controls include **Pick color** beside the numeric RGB/alpha
fields. The picker chooses standard colors in the 0–1 range and leaves alpha
unchanged, including zero alpha. Numeric RGB still supports HDR and negative
values. Merely opening the picker does not clamp or rewrite those authored
values; choosing a color replaces RGB in the inspector draft. Apply/Ctrl+Enter,
Revert, and undo behave as for numeric edits.


Use **Find** in the graph header or **Ctrl+F** to locate an existing node by name,
operation type, or UUID. Searches match all typed words, ignore case, and include
the full authored label even when a long display label is shortened. Up/Down
select a result, Enter selects and previews it, and Escape cancels. Choosing a
node brings its graph card into view without changing composition output,
document revision, or undo history. Apply or revert any inspector draft first.
The result list lays out only visible rows, keeping large graphs navigable.

Inspector scalar controls show a value, previous-key arrow, keyframe diamond,
next-key arrow and (where a default is available) reset icon. Red diamonds remove
the current key when clicked; outlined diamonds add one. Amber outlines indicate
an animated parameter between keys. The arrows navigate that parameter's keys;
`...` opens interpolation and detailed key editing. Reset restores the default at
the playhead while preserving other keys. Text inspector tabs keep these controls
beside their parameters, with a compact overview in Animation.

The playback strip's frame-step buttons and Left/Right arrows move one frame and
pause playback. Keyboard stepping is suppressed while editing text. Frame stepping
and parameter-key navigation commit valid inspector edits before seeking.

The timeline’s **Prev key** / **Next key** buttons and marker strip navigate the
selected node’s applied scalar keys in a dedicated full-width row. Gold diamonds
mark keyed frames; a red diamond marks a key at the playhead, and the vertical
playhead line remains visible between keys. Click or drag on the strip to seek the
nearest keyed frame; navigation pauses playback and does not edit the document.
Keys shared across parameters appear once. Subframe keys seek the nearest output
frame (half frames round up), while authored times remain unchanged. Keys before
frame zero or after the composition’s final frame are hidden. Unapplied inspector
changes appear in the strip after **Apply**.

Choose **Animation** beside **Nodes** to open the animation workspace. Expand a
node to select a scalar parameter. **Keyframes** shows parameter lanes for that
node; **Curves** plots the selected parameter with the same interpolation used by
the renderer. Click a key to select it, Shift-click to select several keys within
one or more parameters, and drag to move them. Drag empty space across lanes to
box-select keys; hold Shift to add to the selection. Shift-click a parameter in
the tree to retain a selection while switching tracks. Curve dragging changes
time and value;
keyframe dragging changes time only. Multi-parameter selections always change
time only, preserving values with different units. Horizontal movement snaps the
*offset* to
whole frames, preserving any existing subframe spacing. Escape cancels a drag.

**Copy keys** / Ctrl+C copies the selection; **Paste at playhead** / Ctrl+V anchors
its first key at the current frame. Delete removes selected keys. Removing all
keys retains the curve's evaluated value as a constant. Paste and drag reject
colliding timestamps rather than overwriting existing keys. Each operation is
one undo step, committed immediately; the inspector's Apply button is not needed.
During dragging only the curve/key preview changes; the GPU viewer updates on
release. Pause playback and apply or revert inspector drafts before editing.

Use **Add key**, the interpolation selector, **Fit composition**, and **Fit keys**
for common operations. Scroll over the plot to zoom; Shift-scroll pans time.
Scroll bars navigate parameter lanes. Fit keys includes keys outside the rendered
composition; the playhead itself stays within the composition. Resize the lower
workspace by dragging its top divider for a larger curve view.

Select keys and choose **Bézier** under **Selected outgoing segments** to reveal
yellow tangent handles. Drag these to adjust acceleration and overshoot. Each key
can use Auto, Smooth, Linear, Hold, or Bézier for the segment following it;
**Use curve default** removes selected overrides. The main interpolation selector
resets all segment overrides in the active parameter. Converting Linear, Smooth,
or Auto to Bézier preserves the curve to handle precision; Hold starts with flat
handles. Handle times cannot cross, and control values must remain inside the
parameter's allowed range. Group easing changes, retiming, paste, and delete are
atomic undoable transactions across up to 64 parameters. Group copy preserves
relative timing across tracks; group paste targets those original parameters in
the current composition. The clipboard accepts up to 4096 keys total.

Keys may include an optional outgoing `segment` object, for example
`{"mode":"bezier","outgoing":{"time":0.25,"value":1},"incoming":{"time":0.25,"value":0}}`.
Handle times are nonnegative fractions of the adjacent key interval and sum to at
most one. Values are offsets from the respective left/right endpoint. Omitted
segments inherit the scalar interpolation, so existing compositions retain their
original timing and pixels. Plots, GPU parameter evaluation, CLI exports, and MCP
all use the same bounded normalized-time evaluator.

Edits use revision-checked `set_parameter` transactions, also available through
MCP; no separate animation format or renderer is involved.

To move or archive an editable project, choose **File > Project files…** and
**Choose parent and collect…**, or use the CLI:

```sh
veylvik collect scene.veylvik portable-scene
veylvik verify-collection portable-scene
veylvik open portable-scene/project.veylvik
```

Collection includes every referenced still, video, LUT and image-sequence frame,
including disconnected nodes. It preserves source bytes, deduplicates canonical
aliases and writes relative references. Sequence manifests are normalized to
portable `.veyseq` lists. Fonts are bundled or embedded in the project already;
text outlines, tracking curves and other document data travel with it.

Custom OCIO conversions become lossless resolved CTF transforms with local OCIO
configs. They retain the used conversion (including resolved external LUTs and
context), not the original config's full colour-space/display catalogue. Builtin
OCIO config identities remain version-pinned. This is not an approximate LUT bake.

The collector streams large video files, reports progress and supports cancellation.
The destination must not exist. Missing/invalid sources fail collection; normal
failure/cancellation removes only the new collection. A process crash can leave an
incomplete folder. Original files and the current project stay unchanged. Limits
are 1 TiB / 100,000 dependency files; existing media decoder limits still apply.
Rendered outputs, render-queue jobs/music and application caches are not project
assets and are not included.

`collection.json` stores relative paths, sizes and SHA-256 hashes, including the
project. Verification rereads the copies and checks that every project file
reference resolves inside the collection, including sequence frames and colour
LUTs. It never falls back to originals. Editing a collected project or media makes
its saved verification hashes stale; collect it again for a new verified archive.

**Project files** also offers **Search folder…** and **Locate…** for unavailable
media and custom OCIO configs. The unavailable-media indicator opens this window.
Search proposes same-name files without following symlink directories, bounded to
100,000 entries / 32 levels. A unique match to a collection's SHA-256 is preselected;
name-only suggestions and ties require your choice. It does not yet implement
Klipp's reel/timecode/transcode matching for ordinary Veylvik projects, which do
not store that identity metadata. Review paths and click **Relink selected sources**.
Validation precedes one undoable transaction updating all uses, preserving node
IDs, connections, timing and animation. Project changes invalidate an old search.

Bundled library previews are generated from the editable showcase factories using
the Vulkan renderer (12 pictures a second over the whole template, downsampled to
320 × 180 and kept as JPEG). Regenerate
them after changing a showcase or starter effect (an optional final starter ID
regenerates just that entry):

```sh
cargo run -p veylvik-io --example showcase_previews -- crates/veylvik-editor/assets/showcase
```

Gallery textures load only for visible cards and use a six-atlas cache (about 64 MiB
of pixel data), independent of the number of effects in the library.


### Lighting-driven shadows and viewer guides

**Contact shadow** (`contact_shadow`, and the **Contact shadow** button among a
title's attached effects) makes a layer sit on what is behind it. It outputs black
premultiplied occlusion to merge behind the layer: a ring of taps on the layer's
sharp alpha gives dense, tight darkening right at the edge and in counters, and a
gaussian of the alpha over **Reach** pixels (up to 256) a soft falloff that fades to
nothing at the reach. Both are read from a point shifted **Lean** pixels towards the
light, so the occlusion leans away from it: with a material on the optional
**Lighting** input, from that material's enabled lights (weighted by power, in the
same frame as cast shadows); otherwise towards **Angle** (degrees, 90 = down).
**Strength** scales it. The title button sizes Reach and Lean to the composition
(32 and 6 pixels at 1080p) and connects Lighting to the title's surface. Use it with
or instead of a cast Shadow.

New text **Shadow** actions create a Shadow node followed by a merge. **Follow scene
lighting** defaults off. When enabled, the nearest upstream Material on the Lighting
input supplies its area lights; breadth-first traversal follows input-name order to
resolve ties. Connect Lighting directly to a material for unambiguous control.
Light 0 uses all enabled emitters; 1–8 chooses one. Lights behind the receiver or with
zero intensity contribute nothing. An HDR environment has no positional emitters and
does not generate a directional shadow. In the text inspector, use **Style → Attached effects → Text shadow → Follow scene
lighting**; the checkbox is visible even with Controls collapsed. Existing offset/blur
shadow groups retain their original behaviour until **Enable light-following shadow**
is clicked in the text Style tab or group inspector. That one-step undoable upgrade
keeps the output identity, strength and softness, resets manual offsets, and connects
the same material branch for lighting. Shared internal nodes are protected from removal.

Distance is object separation from a flat receiving plane in pixels. The renderer
samples rectangular emitters with a deterministic 32-sample pattern and uses a local
parallel-light projection. Larger emitters and greater separation broaden the shadow;
X/Y, additional softness and strength remain artistic adjustments. Multiple emitters
contribute intensity/colour-luminance-weighted coverage. This is not geometric ray
tracing, depth reconstruction or shadow reception on arbitrary 3D objects.

Opening **Studio lighting** shows optional editor-only light guides. Their diagram
uses the viewer centre as the rig origin and one eighth of the fitted image's shorter
side per scene unit. Enabled lights have vector handles; the selected emitter has an
outline and line to the origin. Drag moves X/Y; inspector controls retain Z, size and
rotation. Off-screen markers stay at the viewer edge. Closing the lighting section or
unchecking **Show light guides in viewer** hides them. Environment rotation remains
separate, with no invented markers for photographic highlights.

### Renderer shutter sampling API

`Renderer::render_gpu_shutter` evaluates a compiled output at 1–32 stratified
subframe times and averages scene-linear premultiplied RGBA32F on the GPU.
`Shutter` specifies angle (0–360 degrees), midpoint phase (-0.5–0.5 frames),
sample count and rational frame rate. Offset rounding is limited to nanoseconds;
absolute timestamps retain rational arithmetic. The caller can select a branch
with `Plan::compile_output`. Footage is requested at each sample time; there is no
optical-flow interpolation. The API does not yet expose a Studio motion-blur node.

A cancellation callback is checked between samples; cancellation returns `None`,
never a partial frame. One sample and one accumulator are retained, both within
the renderer budget. Temporal outputs do not enter the ordinary frame cache.


### Material-edge and viewer antialiasing

Material nodes default `smooth_edges` to true, including documents where the field
is absent. **Surface response → Smooth bevel highlights** switches between continuous
Gaussian-derivative normals with coverage-weighted subpixel shading and the legacy
integer-tap bevel. Source alpha is preserved exactly; this does not blur or enlarge
the text silhouette. The material setting is saved and applies to exports as well
as previews. Smoothing changes the bevel's reflection profile and adds GPU work.

Viewer minification integrates the source-pixel footprint with up to 8 × 8 bilinear
samples before exposure/display conversion, in linear premultiplied colour. At 100%
and higher zoom it retains the normal bilinear reconstruction. **Fast view** disables
footprint filtering without modifying the composition or exports. Antialiasing cannot
recover detail missing from a low-resolution composition enlarged beyond 100%.

## Temporal effects and colour management

**Motion blur** samples its upstream branch at fractional times on Vulkan. Place it after animated transforms/warps and before merging a background. Shutter angle and phase are animatable; preview/final sample counts are separate, capped at 32. Nested temporal evaluation is limited to 256 evaluations per request and eight boundary levels. Superseded previews cancel between samples. Existing camera blur is not removed.

**Time remap** evaluates `source seconds = timeline seconds × rate + source time`. Negative rate reverses; zero freezes. Set rate to zero and keyframe Source time for explicit speed ramps. These image nodes do not retime audio. Clip trims and out-of-range transparency still apply.

**Optical flow retime** evaluates adjacent source-cadence frames and interpolates using bidirectional pyramidal Lucas–Kanade motion fields on Vulkan. When adding a node, a single consistent upstream clip cadence is detected, otherwise composition cadence is used. Set Source frame rate explicitly for mixed-rate or already-retimed branches. Fast/Balanced/Fine cap final analysis at 512/1024/1536 pixels on the long edge; Balanced/Fine preview caps are 768/1024. The output retains full composition resolution. Confidence combines image texture, residual and forward/backward agreement; occluded or unreliable areas fall back to the nearest source, and major detected cuts fall back completely. Show confidence renders a green/red diagnostic **into the node output, including export**. A bounded one-pair motion-field cache supports repeated interpolation. Textureless regions, complex deformation, large motion or illumination changes can still fail; this is not learned optical flow or vector motion blur.

**Colour management** under View separates preview and output OCIO transforms. Preview never changes exported pixels; enabled output transforms affect all exports, including EXR. An OCIO node supplies explicit branch conversions. Configurations can be built-in `ocio://` URIs or local config files with their LUTs. Native OpenColorIO 2.5 generates the GPU transform; unsupported dynamic uniforms fail explicitly. Config/LUT changes invalidate cached processors. External assets must accompany custom configurations; portable presets reject external config references.

The default working domain is linear Rec.709. ACEScg project mode converts compositing, grading and spatial passes to AP1 with D60 adaptation; materials keep their authored Rec.709 interpretation through explicit boundaries. Public frames and EXR remain linear Rec.709 unless an explicit output transform changes them. AgX requires a config that supplies it, such as Blender's; it is a view transform, not a working colour space.


### Camera orbit and surround lighting

The viewer's **Moves → Full orbit (editable)** command sets a complete orbit over
the play range and selects the camera. Camera's **Orbit camera** controls create continuous motion without generating
position keys. Choose **Aim at**, then set radius, height above the target, start
and duration in seconds, start angle and sweep in degrees, clockwise direction,
and optional ease in/out. A 360-degree sweep makes a complete revolution.
Before the start and after the end the camera holds the endpoint. With no target
(or a missing target) it orbits the frame centre at depth zero. The orbit follows
a moving target in world coordinates; it overrides manual camera placement while
enabled. Disable it to restore the untouched manual tracks. Orbit is evaluated
at fractional shutter times for Render scene motion blur, and its path appears
in the scene guides. To include the exact endpoint in a 240-frame, 24 fps clip,
use duration 239/24 seconds; 10 seconds puts that endpoint at frame 240.

The optional `camera_3d.orbit` object is exposed in `nodes`, with fields `enabled`,
`radius`, `height`, `start`, `duration`, `start_angle`, `sweep`, `clockwise`, and
`ease`. Omitted fields use defaults. `apply`/`set_parameter` can set `orbit` in
one transaction; `null` removes it. The `nodes` catalogue includes `scene_contract`
with coordinate and vector-animation conventions. Placement vector keys use
`set_track_key` paths `placement.position`, `placement.rotation`, and
`placement.scale` on scene nodes.

Render scene's **Add surround lighting** menu offers neutral and warm studio
presets. Four broad editable softboxes surround the composition centre, providing
reflection bands on the front, sides and back. Existing lights are preserved;
balance their intensities for the particular scene. This is a starting lighting
rig, not an automatic exposure or physically calibrated studio. MCP
`surround_lights` takes `render` (the Render scene node UUID) and optional `warm`.
It connects the rig in one undo step without changing downstream compositing.

Inspector labels distinguish 3D scene elements from 2D image layers. Images
merged after Render scene stay fixed on screen. Use Image card for an image in
the scene, Text 3D for extruded lettering, or Environment with Background enabled
for surroundings that respond to camera direction.

### MCP launch environment

When an MCP launcher omits `XDG_RUNTIME_DIR`, the relay also checks
`/run/user/<current uid>`. This directory must be owned by the current user,
private (no group/other permissions), and not a symlink. It never falls back to
a shared temporary directory. `VEYLVIK_CONTROL_SOCKET` or an explicit socket
argument still takes precedence. The relay answers initialization and tool
listing without Studio running; actual project calls require the editor.

After adding or changing a server in Codex, reload its MCP connection or restart
and resume the task. An inventory handshake alone does not establish that the
current conversation has attached the tools. Studio's **MCP ready** means its
local socket is listening, not that a client has attached.
