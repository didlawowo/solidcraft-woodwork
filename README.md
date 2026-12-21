# solidcraft-woodwork

A woodworking plugin for SolidCraft: parametric cabinets, joinery, materials, shop drawings
and a cut list. Woodwork 0.8.0 needs SolidCraft 0.59 or later; for older SolidCraft, see
[SolidCraft versions](#solidcraft-versions). Where it is going: [ROADMAP.md](ROADMAP.md).

![Woodwork, a SolidCraft plugin: parametric cabinets, joinery and cut lists](docs/banner.png)

[![Watch the one minute introduction on YouTube](docs/intro-video.jpg)](https://www.youtube.com/watch?v=N4oWhdVGvVY)

The picture opens a one minute introduction on YouTube. Three how-tos follow it in the
[Woodwork for SolidCraft playlist](https://www.youtube.com/playlist?list=PLCpxga1LxgoA).

## Functions

Under **Plugins > Woodwork**, and as buttons on the ribbon:

- **Cabinet**: makes a cabinet, or changes one you already made. Its **Mode** starts on Auto:
  pick a door, drawer front, shelf, divider or drawer part and it edits that cabinet; pick a
  side, top, bottom or back and it makes a new one next to that cabinet; pick nothing for a
  new one on its own.
  - A box cabinet with shelves, dividers, a back (in a groove, in a rabbet, overlaid, or back
    rails instead of a panel), a bottom board or bottom rails, and a plinth / toe kick (a board,
    notched sides, legs or casters).
  - Doors, drawers, or drawers above or below doors, overlay or inset, that open on their
    joints. Holes for shelf pins (or metal pilaster strips), handles, hinges and drawer slides, or no handles at all:
    a grip edge bevelled behind the front, a finger groove along it, or a tab under a drawer
    front to pull by, set apart for doors and drawers. Drawers on metal slides (side-mount, at the
    bottom, middle or top of the box side, or undermount), dado runners (on a runner pitch grid
    if you like) or wooden strip runners (with a false back so they do not tip out), the bottom in a
    groove, with lower sides and back if you like.
  - Fronts flat, Shaker (a frame round a panel), glass in a Shaker frame, or with
    vertical or horizontal grooves (square, round or V), and drawer fronts separate or integrated (the drawer
    box's own front is the front). Where overlay doors meet on a divider: half overlay
    hinges, or double dividers so every door gets standard hinges.
  - A full top board, or top rails for a cabinet under a worktop, and corner cabinets: L-shaped with a pair of
    folding doors, or diagonal with one door.
  - Hangs on the wall on a French cleat, a hanging rail or a steel rail.
  - Placed against the cabinet you picked, and held to it, so a run stays together when a
    cabinet changes size. Or along a line: a sketch line, a wall's edge or face, as wide as
    the line, and as tall or deep as other lines, if you like; an edit puts a cabinet on a line,
    changes its line or takes it off. Match selected puts the cabinets of a run on one shared height,
    depth, thickness and plinth, so changing one parameter resizes the whole run.
- **Drawers**: a cabinet's drawers one at a time: change a drawer's height, add one above or
  below it or on top, or remove it; a box drawer or a sled (a bottom and a front, for a tool).
- **Woodwork settings**: what is the same for the whole design, a dialog per group: General
  (board material and thickness), Fronts, Doors, Drawers, Plinth and wall mount, Joinery, Cut
  list, and Display (General also shows the Woodwork version). On the Model tab they are under one **Woodwork
  settings** button with a dropdown; each is also in the menu. New cabinets start from them.
- **Apply settings**: builds the picked cabinets, or all of them, again with the Woodwork
  settings, keeping each cabinet's own sizes and choices. It runs as a long job with progress
  per cabinet and a Cancel button. If a cabinet holds something Woodwork did not make (a
  fillet, a body you modelled), it lists that and stops, unless **Rebuild anyway** is ticked.
- **Joinery** (in Woodwork settings): dowels, finger joints, confirmat screws, plain screws,
  pocket screws, cam locks, biscuits or Dominos, or a dado, drilled as the cabinet is made and counted in
  the cut list. Finger joints also for the drawer boxes.
- **Material**: birch plywood, MDF, white melamine or oak, for a whole cabinet or just the
  parts you pick (the doors, say).
- **Panel**: an end panel or a filler on one side of a cabinet, following its size.
- **Base**: one frame of boards or timber on locking casters, feet or straight on the floor (a riser) under a group of
  cabinets, with stiffeners across it, a toe recess and an optional kick board; the cabinets lose
  their plinth (keeping their overall height if you like), are bolted to each other and screwed
  down to the frame. For a workbench that
  rolls, or a kitchen's toe kick. The base holds its cabinets and
  follows a line they stand along. Pick a board of it to change it or add cabinets.
- **Connector bolts**: counterbored M6 bolt holes through the touching sides of cabinets
  that stand side by side, with or without a base.
- **Worktop**: over the picked cabinets: kitchen runs with butt or mitred corners, or one top
  over an island or bench, split into pieces that fit your stock or sheets, solid or a
  torsion box (skins over a grid of ribs). Front, back and
  end overhangs, dog holes, a sink cut-out, an opening for a benchtop tool set flush with the
  top (its shelf drilled for the tool's bolts, also in a lower or turned cabinet), and a side
  wing past one end, on two legs or folding down. Pick a piece of it to change it.
- **Drawing**: an A3 shop drawing per cabinet, with front, right and iso views, its sizes and
  its boards.
- **Door travel**: supply measured four-bar hinge pins to check moving fronts and handles
  in the cut list. See the [3 mm kitchen simulation](docs/images/kitchen-linkage.png)
  for an example using illustrative dimensions.
- **Cut list**: every Woodwork board with its size, edge banding and grain, the hardware to buy, a cost
  estimate from your prices, worktops bought to length (or on the sheets in a sheet
  material), a warning for doors that hit a neighbour's front when open, and
  cutting layouts for the sheets (saw kerf, trim, grain). As a printable PDF with a cutting
  diagram per sheet, CSV, part labels for A4 sticker sheets, or a DXF per sheet for a CNC.

Every size is a design parameter: change one in Parameters and the cabinet follows.

**[How to use each function](docs/usage.md)**

## Install

1. Download `woodwork-<version>.zip` from the [latest release](../../releases/latest)
   (under **Assets**, not the source code zip).
   To try new functions early, take the newest release candidate (marked Pre-release) from
   the [releases page](../../releases) instead. It may still change before the full release.
   The [nightly](../../releases/tag/nightly) pre-release is `develop` built each night (version
   `<version>-nightly.<date>`): the newest work, tested only by CI, and it may break. It is never
   offered as an update, and a nightly gets no update offers: install the latest release to go back.
2. In SolidCraft open **Preferences > Plugins** and choose **Install plugin...**

Or choose **Install from URL...** under **Preferences > Plugins** and enter
`TomasDJo/solidcraft-woodwork`: it installs the latest release and finds its updates.

Or find **Woodwork** in the SolidCraft Workshop and install it from there.

The functions then appear under **Plugins > Woodwork**.

However you installed it, SolidCraft then offers each new stable release on Woodwork's card in
**Preferences > Plugins** (**Update to X.Y.Z**), from Woodwork 0.8.0. A pre-release is never
offered: take it from the releases page.

## SolidCraft versions

| SolidCraft | Plugin | Notes |
|---|---|---|
| 0.59+ | 0.8.0 | Tested on 0.59.0. A Drawers function that changes, adds or removes a cabinet's drawers one at a time, box or sled; a runner pitch that puts dado-runner drawers on a grid; a torsion box worktop, built as a cabinet; back rails and bottom rails instead of a back panel and a bottom board; domino joinery for the toe kick; a grooved back's groove through the sides; an older cabinet migrated on Edit, not rebuilt, and a rebuild that says what it would lose first; a cut list of Woodwork's own parts only; and SolidCraft offering new Woodwork releases. |
| 0.53+ | 0.7.0 | Tested on 0.53.0. One Base function on casters, feet or as a riser, with a toe recess and kick board, that keeps the cabinets' overall height, follows their line and holds matched cabinets; Top: full or top rails (the sink base is gone); a back in a rabbet; Depth from line, and Edit puts a cabinet on a line, changes it or takes it off; the worktop as one island or bench top split to stock or sheets, with a back overhang, edited by picking a piece, and in a sheet material laid out on the sheets; a benchtop tool in a lower or turned cabinet; runner drawers as wide as the opening and the false back as a setting; the slide at the bottom, middle or top of the box side; the Woodwork version under About; faster tall cabinets; and the mobile workbench example. |
| 0.51.2+ | 0.6.0 | Tested on 0.51.2. Cabinets placed along a wall or sketch line; Mobile base of boards or timber, with stiffeners, connector bolts and frame screws, that you can edit and add cabinets to; handle-less fronts (grip edge, finger groove, bottom tab), Shaker, glass and grooved fronts, and integrated drawer fronts; drawers on wooden strip runners, and lower drawer sides and backs; half overlay hinges or double dividers where doors meet on a divider; a cost estimate in the cut list; Match selected as one shared group per run; the worktop's side wing on legs or folding down, and tool bolt holes; counterbored connector bolts without a base; V grooves and shelf pilaster strips; separate door and drawer handle settings; a false back in runner drawers; a warning for doors that clash; Woodwork settings as a dialog per group under one ribbon dropdown; links from the dialogs' fields to the usage guide; and the hardware models' definitions hidden. |
| 0.49 | 0.5.0 | Tested on 0.49.0. One Cabinet dialog that makes or edits (Auto mode), Woodwork settings in sections, Apply settings as a long job, and finger joints. |
| 0.47 | 0.4.0 | Tested on 0.47.0; works on 0.46 too. Joinery and hardware are design-wide Woodwork settings, one dialog for box and corner cabinets, and hinges, slides and fasteners as models. |
| 0.46 | 0.3.0 | Tested on 0.46.1. Dialogs show only the fields that apply, Woodwork settings give new cabinets their defaults. |
| 0.45 | 0.2.0 | Tested on 0.45.0. The view is framed after a cabinet is added, and agents get each function as a tool. |
| 0.44 | 0.1.8 | A cabinet is previewed before it is added, and each function has its own icon. |
| 0.43 | 0.1.6 and 0.1.7 | Dropdowns explain each choice, and installing asks you to approve the plugin. |
| 0.42 | 0.1.4 and 0.1.5 | A button per function on the ribbon. |
| 0.41 | 0.1.0 to 0.1.5 | The first SolidCraft with plugins. 0.1.4 and 0.1.5 were not tested on it. |
| 0.40 and earlier | none | No plugin support. |

A design made with the plugin is ordinary bodies, joints and parameters: it opens in
SolidCraft with or without the plugin.

## Example

The kitchen in the banner is in the repo:

- [`examples/kitchen.sc`](examples/kitchen.sc): the design. Open it in SolidCraft; it needs
  no plugin.
- [`examples/kitchen-cutlist.csv`](examples/kitchen-cutlist.csv): its cut list, 143 boards.
- [`examples/kitchen.py`](examples/kitchen.py): the script that built both. An L-shaped
  kitchen with a tall unit, base and wall units placed against each other and matched in size
  (change `Base_1_height` and the floor run follows), an L-shaped and a diagonal corner
  cabinet, floor units with top rails, an inset door, white melamine carcasses with oak fronts, end panels,
  an oak worktop with a sink cut-out, a different joinery method on several cabinets, a shelf
  added with an Edit, a shop drawing of every cabinet, and some doors and a drawer left open.

The mobile workbench from the YouTube video is there too: [`examples/workbench.sc`](examples/workbench.sc),
its cut list [`examples/workbench-cutlist.csv`](examples/workbench-cutlist.csv), and the script
[`examples/workbench.py`](examples/workbench.py): two sketches, a saw bay, four cabinets on a line,
a worktop with dog holes and a timber base on casters. It was made with Woodwork 0.7.0
and SolidCraft 0.52, so open it in SolidCraft 0.52 or newer.

To rebuild the kitchen, run `python build.py` and then `python examples/kitchen.py`.

## Build from source

Needs Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python and the
`solidcraft-cli` that comes with SolidCraft.

    python build.py            # unit tests, build, package, end-to-end tests
    python build.py --install  # the same, then install into SolidCraft

The package lands in `dist/woodwork-<version>.zip`; it can also be installed from
**Preferences > Plugins > Install plugin...**

This fork publishes its French package as a GitHub release, built from `origin/develop`:

    task release:dry-run       # the next version (v<version>-fr.<N>), its notes, nothing done
    task release               # build woodwork-<version>-fr.<N>.zip and publish it (NUMBER=8, TEST=1)

`task release` is `python scripts/release_fork.py`, which refuses a working tree with changes
or a number already released.

## Layout

- `plugin.json`: the manifest: the functions, their dialogs and the app commands they use.
- `src/lib.rs`: runs each function and talks to the app.
- `src/cabinet/` (Cabinet and Drawers), `src/corner/`, `src/edit/` (Cabinet in Edit mode), `src/panel/`, `src/base/` (Base and
  Connector bolts), `src/worktop/`, `src/settings/`,
  `src/material.rs`, `src/cutlist/`, `src/drawing/`: one module per function, plain Rust.
  The cut list's files are written by `src/pdf/` and `src/dxf/`, its cutting layouts by
  `src/nesting/` and its cost estimate by `src/cost/`.
- `src/kit/`, `src/fittings.rs`, `src/joint/` and `src/hardware/`: what the cabinets share:
  panels and parameters, hardware, joinery, and the hinge and slide sizes.
- `src/select/`: finds the picked cabinet; `src/line/`: Place along a line.
- `build.py`: build, package and end-to-end tests through `solidcraft-cli`.
- `tests/`: the end-to-end tests. Unit tests are in `tests.rs` beside each module.

## Licence

MIT, see [LICENSE](LICENSE). `wit/plugin.wit` is SolidCraft's plugin interface, from
[tangency-labs/solidcraft](https://github.com/tangency-labs/solidcraft) (MIT OR Apache-2.0).
