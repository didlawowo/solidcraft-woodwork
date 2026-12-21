# Cut list, nesting, PDF, DXF, cost

Cut list, edge banding and grain, door clashes, hardware list, cutting layouts, DXF, PDF and cost.

- The cut list lists Woodwork's own parts only (#334): a cabinet's boards (by their names, a
  cabinet is recognised by its `<Cabinet> Side L` body, `select::owner`), a worktop's pieces and
  a base's boards (by the files the plugin wrote for them, `worktop/<name>.json` and
  `base/<name>.json`, `worktop::file_owner` and `base::owner`), and a body whose name starts
  with `Worktop` (the plugin writes a file for a worktop, but a worktop made under v0.6.0 or
  earlier has none, and one the user drew has none either: the rule brings the old ones under
  the default name back, and gives a simple rule for one drawn by hand). A body the user added,
  a plain box for a stand-in, is none of ours and stays out of the list, of the sheets to buy
  and of the cost estimate. `cutlist::our_bodies` picks them out of `inspect.measure`'s reply,
  and the entry gives the cut list only those. The reply's `left_out` names the bodies it left
  out (`cutlist::left_out`), and its `message` how many, so that nothing disappears without notice.
  The entry passes those names to the cut list (`params`'s `_left_out`), which tells a design with
  none of Woodwork's own bodies from a design with no bodies at all: the first has no boards to
  list, so the reply is empty and names the bodies it left out; the second is refused.
  The filter is the board list's (and the hardware's): the door-clash check keeps the whole
  design, so a front of the user's own beside a cabinet is checked for a clash too. A cabinet
  whose `<Cabinet> Side L` body is gone (the user deleted or renamed that one board) is no
  cabinet to the plugin, so none of its boards are listed: the same recognition Edit, the
  selection and the drawings use. The plugin's files are the mark for made by Woodwork until the
  app has one of its own (#301), and a name that starts with `Worktop` is a mark of its own: a
  design whose files are gone loses its base's boards, the base's frame-joint hardware (counted
  from the base's `Frame front` body) and the pieces of a worktop not named `Worktop ...` (the
  reply names them in `left_out`).
  The user's own bodies that are boards all the same (`cutlist::their_boards`: a material other
  than `Default`, at most 50 mm thick, at least twice as wide, filling 80 % of their box, and not
  a pane or a foot by its name) are listed with ours, and taken off `left_out` one name per
  board, so a name two bodies share stays named for the one that is not a board. Their names go
  to the cut list as `_theirs`: their material's grain is guessed by its name
  (`material::grained`), while ours keep `GRAINED`. They are not banded, not drilled in the DXF
  and, with `Worktop` in their name (`Kitchen Worktop`), bought to length.
  The rest of the user's bodies are sorted by `cutlist::theirs` and its `kind_of` (a
  `Theirs`): a bar (solid, at most 150 mm across, three times as long as wide) goes to the cut
  list as `_bars` and is bought by the metre of its material (`timber_metres` keyed by material
  and section); a round part (a cylinder face, filling 70 to 80 % of a square box) is hardware
  (`cutlist::round_parts`); a hollow body (under 70 % of its box, ten or more faces, all flat) goes as `_hollow`, named in
  `hollow`, the message and the head of the CSV and the PDF, not split into boards. Each comes
  off `left_out` like a board.
- A material's own sheet (`sheets` setting, `cutlist::sheet_sizes`, keyed by `cost::key`) is
  used for its layouts, its sheet count and its yield; `sheet_mm` stays the dialog's size, and
  each line of `sheets` carries its `size_mm`. The message is put together from capped parts
  (no material, hollow, oversize, unused sizes, default names (`unnamed`, from
  `cutlist::default_name`), left out), each listing its names in its share of bytes:
  `cutlist::fitted_message` halves the shares until the whole fits in `LOG_MAX` (#19); if it still does not, only the
  sentences are kept, without their names, cut at `LOG_MAX` (in practice out of reach: the
  sentences alone are about 700 bytes).
- Boards outside the shop's thicknesses (`thicknesses` setting, `cutlist::thicknesses`, keyed by
  `cost::key`; `cutlist::off_rules`): only the boards laid out on sheets are checked, grouped by
  material and thickness. A named material is checked against its list; any other by the general
  rule (more than two thicknesses for the material, or a thickness of the design one or two boards
  alone have, when the design has more than one). The setting is not a field of the cut list's
  dialog: `settings::design` fills it from the settings or `DEFAULT_THICKNESSES`, and a stored
  empty text keeps the general rule. The reply's `off_rules`, a part of the message and the PDF's
  head warning and « À vérifier » table (`pdf::render`, before the sheets to buy) carry it.
- The entry's `sheets` and `prices` fields are the settings' fields of those names for one run.
  `settings::design` fills a field the run leaves out from the settings, and also a free text
  (`Def::Choice("")`) the run leaves empty, so the dialog's empty field keeps the settings'.
- A body left out that would be listed but for its material (`cutlist::without_material`: not a
  foot or a pane, `shape_of` says a board, a bar, a round part or a hollow body) goes as
  `_no_material`, named in `no_material` and at the head of the message, and stays in
  `left_out`. A board split off another (Split Body) has no material of its own.
- `lib.rs`'s `save` notes what it wrote: `saved`, `saved_folder` (the grant, `cutlist::FOLDER`,
  as the plugin never sees the folder's path) and `saved_bytes`. It then calls
  `cutlist::shorten`, which for `reply: "short"` takes `csv`, `layouts` and `parts` off the reply:
  serde_json's map is sorted, so those come before `saved` and `sheets` and a reader that cuts a
  long reply never showed them. The file is written from the whole list, before.

- The cut list measures a board by its world bounding box when the board fills that box, and
  otherwise (an open door, a turned cabinet) by `model.mesh` in the body's own component: one
  extra command per such board, so about 250 of them at most. A board turned inside its own
  component (a sketch drawn at an angle) is measured by its smallest enclosing box, its
  thickness across its largest flat faces (`cutlist::extents`). A worktop's torsion box's board
  (`worktop::box_board`, #380) stands square, turned by quarter turns, so it goes by its box
  whatever its dog holes or slots take out (its top skin's mesh is over the app's 16384
  triangles). The mesh is asked at a chord tolerance of 5 mm: `extents` and `open_corner` read
  only the board's outer corners, exact at any tolerance on flat faces, and a drilled board's
  holes then take few triangles. A mesh still
  over SolidCraft's 16 384-triangle budget for a plugin is refused, and the app then discards
  the whole run (measured on 0.51.2 and 0.53.0), so no fallback in the plugin can rescue it: a
  board denser than about 810 20 mm holes still stops the cut list (#392).
- `fabrication::inspect` uses `joint.list` and the world planes returned by
  `model.faces`. Each active named slide or door starts at its measured pose.
  Sample limits independently every 5 degrees or 20 mm at most, capped at 128
  intervals per joint. With hinge_paths the target step is 1 degree.
  For a prescribed door rotation R, solve for translation T by intersecting
  circles about A−RC and B−RD with radii |A−C| and |B−D|. Select the signed
  branch through T=0 at closure. Reject unreachable or singular samples.
  Reconstruct the local basis from the neutral leaf, mirror by joint sign
  and apply the resulting world offset after the original rotation. See
  motions[].offsets_mm, including the inherited row for the return.
  Reproduce the 3 mm variant with
  `python examples/kitchen.py /tmp/gap3.sc --gap-3` and run the cut list
  with the example pin set in the usage guide. A return panel follows the same fraction of its parent
  hinge's travel. The two leaves of that hinge are not checked against one another.
  `axis_gap_mm` is the minimum over pose pairs of the largest separating-axis gap
  on the two rectangles and Z. It is a conservative clearance estimate, not the
  volume of interference. Thresholds are 3 mm between fronts and 0.1 mm for
  slide mounting, with 0.01 mm numerical tolerance on front and side gaps.
- `fabrication.slides` gives the two side gaps in world axis order. The
  side-mounted slide check uses the design's HW parameters. It matches two
  holes of the expected diameter on each member by pitch and height. It does
  not check longitudinal offsets or identify a specific hardware catalogue item.
  The panel check reuses the DXF face coordinates (also on previews) to check
  rectangular containment, depth and intersecting bores, allowing coaxial
  counterbores. For edge holes, match world axes at a shared box boundary
  within 0.1 mm. Allow equal diameters and the 5/7, 8/5 and 9.5/3.5 mm
  pairs. This does not verify thread engagement or edge drilling depth.
  Fixed solids use world boxes, refined for panels up to 100 mm high when
  a top outline is available within the query budget. Cutouts and complex
  shapes may produce false positives. Handle boxes follow the fixing axes
  with the same transforms as their fronts.
  The diagnostic includes `issues` and `unchecked`, warnings in the reply.
  `fabrication::enforce`, before any write, refuses only `bore` and `bores` issues,
  `oversize` parts and `off_rules` of reason `thickness`. A failed `model.faces`,
  `model.edges` or `joint.list` marks the part unchecked (a DXF still stops on its holes').
  A frame door or drawer front (`<front> stile`) sweeps the box of both stiles, and its own
  stile, rails and panel or glass are not obstacles. Only Woodwork's boards (`ours`) are read
  for bores, as the DXF always did. For a DXF, one read per drilled board is kept before the
  motion checks spend the rest; a slide side not read is unchecked, not a `rail_pattern`.
  Reproduce with `python build.py kitchen_motion`. The test replays the reported
  poses in memory with `joint.drive` and `inspect.interference` on the sample.
- Door clashes (`cutlist::clashes`, #140, the reply's `clashes` and `Clash` CSV lines): a box
  cabinet's edge door (the one nearest a side with `<Side> hinge plate` features) and any other
  cabinet's ` Door`, ` Front` or integrated ` Box front` (its drawer has no `Front`) body within
  60 mm beyond that edge (an integrated front starts a side and a slide's gap in), in the same front plane
  (30 mm) and overlapping in height, both shut (thin across the front, 40 mm): opened past 90
  degrees the door swings in front of it. From names and world boxes only; corner cabinets
  (a `Back return`) and fronts open in the design are skipped. The bodies are the whole
  design's, not only Woodwork's own (#334): the door is ours (only a Woodwork cabinet has the
  `<Side> hinge plate` feature that names it), but the front it meets may be the user's own.
  The door's hinge line, its front edge on the hinge side, is already the effective pivot of a
  concealed hinge (the open door stands within the cabinet's width, thrown forward by its
  thickness), so no linkage is modelled.
- The hardware list is counted from feature and body names (`hinge cup`, `handle`, `pins`, `Left slide 1 (<length>)`,
  `joint`, `Drawer n Front`, `Leg n`, `Caster n`), so renaming those breaks it. A feature counts
  only under one of Woodwork's own names: a cabinet's name (`<Cabinet> Side L`), or a body of
  `our_bodies` (a worktop's piece, a base's board). A feature under no such name belongs to a
  body the user added, so it is dropped also when the design names no cabinet at all (a worktop
  alone): there the old fallback kept every feature, and counted a handle of the user's own body
  (#334). Joinery at build counts from parameters (below). For a design drilled by the removed
  Joinery function (0.2.0 and before), the cut list still counts its screws and dowels: the round
  holes in `Bottom`, `Top`, `Rail front`, `Rail back` of a cabinet with a feature `<Name> joint
  Side L Bottom pilot` (confirmat) or `... dowel end` (dowels).
- The cutting layouts (`nesting::nest`) are greedy guillotine packing into the free pieces of
  all open sheets: eight tries (four orders, best area or best short side fit, each piece split
  along its shorter leftover), the fewest sheets wins, then the emptiest last sheet. Free
  pieces are never joined again, so a cutting optimiser may save a sheet on a big job (the
  sample kitchen's 18 mm melamine: 13 sheets for 10.4 sheets of area). A part bigger than the
  sheet is only reported (`oversize`), not split. A corner's one-piece L board (`cutlist::l_boards`: its `<Board> notch` cut) is laid out
  as its square; `lib.rs` reads its open corner from the `model.mesh` it already takes (it fills
  no box: `turned`), `cutlist::open_corner` (the box corner no point reaches), passed as
  `_corners`, and each laid part carries `corner` (along x and y, at its far corner), which
  `dxf::part_outline` draws as an L in the DXF and the PDF's diagrams, the label on the bigger leg.
- Edge banding and grain in the cut list go by the part's name (`cutlist::role`), with no
  per-part override (that would need `storage@0.1`). A cabinet's width axis is across its
  `Side L` in the world, or X for a board measured in its own component, so a cabinet turned
  off a quarter turn is right only for its turned boards. An L-shaped or diagonal corner
  shelf gets one front edge marked, not its two (or slanted) front edges. A material that is
  not ours has no grain (`material::GRAINED`).
- PDF views (`pdf::views`): for a `.pdf` Save as (not labels), `lib.rs` puts the boards' boxes
  (`pdf::views::of` over `inspect.measure`'s bodies: name, bbox `min` and `max`, no feet,
  casters or glass, as the list) in `list["_views"]`, and `save` takes them out of the reply
  before it answers. `views::pages` first closes the boards drawn at an angle
  (`views::closed`: those with `axes`, grouped when their axes agree and their boxes come
  within 2 mm; a group turned about one world axis is tried about each of its box's four edges
  along it, by -θ and -θ ± 90°, each pose slid by at most `SLIDE` (5 mm) along the turning plane
  when that clears it (`views::slid`), the pose that clears the square boards by 2 mm and sticks out
  least from their extent kept, ties within 1 mm to the smallest turn; a group turned about no
  world axis, or with no pose, is set square about its centre), then pushes back the drawers
  drawn pulled out (`views::pushed_in`: a group of touching boards other than the largest whose
  front stands more than `PULLED`, 40 mm, in front of it, slid +Y until it meets a board
  behind, never past the furniture's front), and page 1's note names them.
  It then draws the two pages that open the PDF: each board as its box, in a painter's order (a pair parted along one
  axis seen; two axes that disagree say nothing; else by depth, the seen face's in a flat
  view, the centre's in a corner view). A board's number is the row of `parts` that names it
  (a name on several rows takes the row whose sorted sizes are nearest its box's); its disc
  goes on a point of its faces that no later-drawn face covers, else the number is listed
  under the drawing as hidden. Drawers (`<Cabinet> Drawer <n> …`) are pulled out of the front
  by the depth in the exploded view. The exploded view colours a board by its row's table
  (`pdf::groups`, the list's order: `views::tint(k)`, shaded by the face's axis), and the
  list's table headings carry the same colour when the PDF has views. A detail (`crowds`) is a
  group of bubbles with more than `CROWDED` others within `NEAR` points, grown to the numbered
  boards inside its boxes in the design; at least `DETAIL_BOARDS` of them, up to `DETAILS`
  details. Its boards lose their bubbles on the exploded view, framed there, and are drawn on
  a page after it, exploded among themselves by `DETAIL_EXPLODE`. `views::one_each` keeps one
  bubble per number on a drawing, the biggest board's; the *Façades* page instead gives each
  front its own, so a pair of doors of one row shows the number twice. The entry asks `component.list` with
  the bodies' names and `views::of` sets each view's `component`, the path of its components from
  the top one down to the one holding it (`owners`); `assemblies` makes one assembly per
  component of `ASSEMBLY_BOARDS` numbered boards or more that leaves at least as many outside
  (one holding nearly all is the furniture: its own components are looked at), else falls back
  to the names' prefixes.
  With assemblies the pages are `fronts_page` (camera `FRONT`, the closed boards, bubbles on
  the fronts only), then `assembly_pages`: the carcass and each assembly, both set apart by
  `apart` (the carcass by `EXPLODE` of the centres' distance, an assembly by `APART`; then `APART_GAP` of its size
  more for each board face to face within `TOUCH` with one nearer its middle, plus `HIDE` of
  their height side by side, since the nearer board hides a narrower gap;
  and a flat board within `STACK` over another slides out to the front by the lower one's
  depth, as a tray over its shelf would hide it, seen from above). The carcass goes by
  `set_pages`, its nomenclature (`nomenclature_rows`, sizes and material from `parts`) above
  the drawing fitted to the room left, and `scale_text`; the assemblies by `packed_pages`, up to
  `PACKED_MOST` on a page in the design's order, one nomenclature for them all and a cell each
  (two abreast) at least `PACKED_ROOM` high, its name, copies and scale over its own fitted
  drawing; an assembly whose table alone leaves less than that goes by `set_pages`. One
  `hidden_list` for all of a page's drawings. On both, `sizes` writes the row's length × width
  under the number of each board where `draw` found room (`Drawn::wide`: between `SIZES_TOP`
  and `SIZES_FOOT` under the anchor, the widest of `SIZES_ROOM`, its middle on the anchor's face
  in sight, its ends there or on no board), but not where another number stands, and
  `bubbles_clear_of` keeps the numbers off the sizes written (on `packed_pages`, all the page's
  numbers at once).  An assembly is loose when no two boards are joined (within
  `CONTACT` on every axis and overlapping on two) and none is turned. If all copies are loose
  and there is a carcass, only the carcass note lists their name and numbers in the exploded views.
- DXF (`dxf::holes`): `model.faces` answers in world coordinates, also for a moved cabinet, a
  door in its sub-component and an open door, so a board's own axes are taken from its flat
  faces (the biggest is the thickness), not from the bounding box. Face areas are of the
  tessellation (a 5 mm hole's is 10 % short), so a hole's depth comes from its round face's
  centroid, half way down. Only holes along the thickness are drawn; holes into an edge are
  counted (`dxf_edge_holes`), grooves are not drawn. One `model.faces` per board with a round
  face (`face_types.cylinder` in `inspect.measure`), so past the command limit the rest get
  outlines only (`dxf_holes_skipped`). Holes are placed from the part's middle, so at Cut
  sizes they are up to half the banding off, and the part's length is told from its width by
  size, so a nearly square part's holes can be turned a quarter. Layer names write a decimal
  point as `P` (R12 takes no `.`).

Cut list is a `"job": true` entry, so its dialog has no Preview: a preview runs without folder
grants and could only show the refused write (`docs/dev/plugin-platform.md`, Files).

## Kitchen regression checks and timings

Run `cargo test --locked --lib kitchen_cutting_contract` before comparing timings.
The test uses synthetic measured boxes, ten boards per cabinet, widths cycling through
600, 450, 800 and 900 mm. It checks finished dimensions, quantities, names, grain,
material, thickness, sheet assignments, 10 mm trim and 3 mm kerf. The two-unit CSV
also pins banding and its totals. Stock limits from develop at 249eb84, for 2440 × 1220 mm:

| Boards | MDF 6 mm | MDF 18 mm | Oak 18 mm |
| ---: | ---: | ---: | ---: |
| 20 | 1 | 2 | 1 |
| 100 | 2 | 11 | 2 |
| 500 | 11 | 56 | 10 |

A better layout can use fewer sheets. Review any increase per stock type against the
old layout before changing a limit. Never refresh the reference CSV just to pass a test.
Run `python build.py kitchen` to rebuild the L-shaped example with SolidCraft and compare
its exported rows with `examples/kitchen-cutlist.csv`. The comparison ignores row order
and the order of identical parts. Existing clash warnings remain part of the reference.
A passing comparison does not certify that a design is ready for machining.

For native timings, run this command on both revisions with the same toolchain, machine
and power settings, without other builds running:

```sh
cargo test --locked --release --lib kitchen_benchmark -- --ignored --nocapture
```

Each column in milliseconds is the median of nine runs after one warm-up. The first
covers the cut list including nesting and CSV. The second renders the PDF with views
and layouts from the prepared list. Input construction, CAD operations, WebAssembly
overhead and disk writes are outside both timers. Compare the same board counts and
report time saved as 100 × (old − new) / old. Repeat close results before drawing
conclusions. The timing test is opt-in to keep CI independent of runner load.
