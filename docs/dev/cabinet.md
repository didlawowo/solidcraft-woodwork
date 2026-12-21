# Box cabinet

On overlay boxes, `shared_reveal` halves the lateral end allowances in the door and separate drawer front expressions. It leaves gaps within a unit and vertical allowances unchanged.

Box cabinet builder: the one Cabinet dialog, fronts, drawers, slides, hinges, hardware models, pilasters, joinery at build, plinth, wall mount, Match selected, and build limits.

**One Cabinet dialog for box and corner cabinets:** its `shape` (`box`, `L-shaped`,
`diagonal`) shows the box's fields (`top`, `doors`, `drawers`, `dividers`, ... on `shape: box`;
a field over `doors` says `doors in [1..11]`, as `not` over a field that can hide is true) or
the corner's (`corner`, `return`, `corner_doors`, `boards`); the corner's sizes and name are
conditional defaults on `shape` (`x-solidcraft-defaults` takes any condition, first rule wins).
`entries` in `lib.rs` sends a corner shape to `corner::build` as the entry `corner`, its
`corner_doors` as `doors`, so the cabinet remembers `corner` and Edit, the Edit hook and every
`entry == "corner"` test work as before. There is no `corner` entry (`woodwork.corner` is gone);
`build.plugin` still takes `"corner"` in the tests and sends Cabinet with a shape.

A new kind of cabinet is a new module that builds on `Kit` and a new entry with its own dialog.
`lib.rs` runs `cabinet` and `corner` through the same steps (component, material,
place, ground), so a builder only returns its commands and `Kit`'s summary.

- The gap round the fronts is the field `reveal`, 0.5 to 6 mm, always in mm whatever `units`
  says (read with `num`, made with `Kit::parameter_as` as `2 mm`; `edit::merge` does not
  scale it). It is the parameter `<Prefix>_reveal` on a cabinet with doors or drawers (kept
  once made, so an edit that puts fronts back takes it up: `Kit::has`). `fittings::DOOR_GAP` is
  only its default.
- `fronts: inset` (box and corner cabinets; the corner's dialog shows it with doors, and
  `corner::input` takes it only with doors): the fronts fill the opening between the panels, a
  reveal all round, the front face at y = 0 (the hinge line too, so the door's back edge swings
  away from the side).
  Shelves, dividers, pin rows and drawer boxes start at y = t, a panel shallower; sides, top
  and bottom stay full depth. With one door per compartment each door fills its own
  compartment. A drawer box's clearance is `BOX_CLEAR` alone when inset (beside doors it is
  a panel more, as overlay, to clear the rail).
  **Back in a groove** (`back: groove`, the default): `Back groove`, the back's own volume cut from the carcass boards (stopped where the bottom and top meet the sides), and `Back groove through` (#419), the same groove cut from the sides alone over their whole height, so each side's groove runs through, one saw setup.
  **Back in a rabbet** (`back: rabbet`, #288; box only): `Back rabbet`, the back's own volume (as the groove's, depth `min(t/2, 10 mm)`, `ebt` wide) at the rear edge, a millimetre past it, cut from the carcass boards (no Top with rails, where the back runs up to the sides' tops: height `ech + g + t`, else `ech + 2g`), and `Back` the same box without the extra; sides keep the full depth, `shelf_d` is `d - bt` as overlay; refused with a cleat or hanging rail (`mount_t > 0`).
  Corner (`corner::doors`, `corner::diagonal`): the L's pair is the overlay pair a panel back
  (back faces at `depth - t` and `return - depth + t`, the fold at the carcass's inner front
  corner), the reveal in from the end panels; the diagonal door's front face is on the front's
  line and its ends stop `t/sqrt(2) + reveal` along it from the ends' outer corners, as far as
  the 45-degree end panels reach (their inner corner). Shelves only (not bottom and top) and
  the pin rows start a panel back: the L's notch from `depth - t`, the diagonal's chamfer
  `sqrt(2)*t` longer. Seats and links do not change.
- A box cabinet with drawers and doors (one or two: drawers take no dividers) puts the
  drawers at the top or the bottom (`drawers_at`, cabinet and Edit) and a fixed `<Name> Rail`
  between the sides, centred behind the reveal between drawers and doors (at y = t when
  inset, as the shelves); the shelves and pin rows are on the doors' side of it. The rail is
  joined by `joints_inner`. `drawer_height` (beside doors each front, 150 mm when 0; drawers
  only, the top one with the rest equal) is the parameter `<Prefix>_drawer_height` only while
  it is used; an edit that stops using it sets it to 0 (`Kit::has`), so the next Edit does not
  take the old value up again, and an Edit that takes the doors away sets it to 0 unless it
  gives one (`edit::merge`). Set to 0 in Parameters the fronts have no height and the rebuild
  fails.
- **Drawer stack** (#393): the Drawers entry (`woodwork.drawers`: a drawer's or a cabinet's
  board, Action change / above / below / remove / top, Front height in the cabinet's unit, Kind
  box / sled) runs as an Edit of the picked board's cabinet (`execute` turns it into `edit` with
  `edit::DRAWER`, `{action, front, kind, pick}`, which `edit::taken` keeps) and changes the
  remembered `drawer_stack`, a list of `{front (mm), kind}` bottom up, in `edit::merge` (`stack`:
  the drawer number from the pick's name; a cabinet's board only adds on top; `drawers` follows
  the count; `_add`, the drawer added or changed, goes to the build for its own refusals, and
  `_stacked` makes `rebuild` say the stack; neither is remembered). Cabinet's Edit of Drawers on
  a cabinet with a stack changes that stack in the same `stack` (fewer: the top ones dropped;
  more: box drawers sharing `cabinet::drawers_of`'s open space, at least `Input::least`), so
  there is only ever the stack's one set of drawers. A remembered stack that no longer fits its room (or filled
  it, `drawer_full`, and the room grew) is fitted in `input::read` by `input::fit` (open space,
  then the fronts top down to `least`, then the top drawer removed and the one below grown;
  `None` only when one drawer at its least does not fit), `Input::fitted` the build's fronts;
  `cabinet::build` puts the fitted stack, `drawer_full` and the message (`fitted`) in the
  summary, and `make` remembers them, so Edit, Apply settings and a new build all fit the same
  way. A drawer just added (`_add`) that does not fit is still refused. The hook starts at the
  picked drawer: its `{front, kind}` from Edit's file (`edit::shown` keeps `drawer_stack`), else
  the front's measured height and Box; a cabinet's board, Add on top. A cabinet without a stack gets its drawers as they are first
  (`cabinet::fronts`, `Input::fronts`, all box). `input` reads the stack instead of Drawers and
  Drawer front height: `front_h` is the lowest front (every existing check of a front takes it),
  the drawer added or changed at least the drawer front height's floor (the others kept as
  they are, a box's room at least), the fronts with a reveal under each and one
  over the top within the room (`open_above`, the open space, which `cabinet::stack_message` says
  after an Edit), no doors beside it, a sled only on runners (`slide_type` is in Edit's file,
  `edit::shown`, for the hook's check). One path for every drawer cabinet: `drawers::stack` gives the
  drawers bottom up (front height as an expression and in mm, sled), the remembered stack's
  fronts as `mm` constants, else the stack Drawers and Drawer front height give, all box (the
  height rules are there: alike, the top one `drawer_height` and the rest sharing what is left,
  or `drawer_height` beside doors; in mm `Input::fronts`), so a cabinet without a stack builds
  exactly as before and follows those fields and their parameters. `places` puts each front's
  lower edge at `edraw` plus the fronts below in runs of one height, `(height + reveal) * n`
  (the same expressions as before for drawers alike); the space above a remembered stack is
  open.
  A stack's top drawer on strips has its box as the others' (pitch less the strip), not up to
  the top. A **sled** is no box: `Drawer <n> Bottom` (`<Prefix>_sled_bottom`, from the front's
  back less `et/2` to the box's back) and its front; on dado runners `Bottom rabbet L|R` cut it
  from below to a tongue of `drawer_bottom`, `runner_depth` wide, the groove round the tongue
  (`tongue - play`); on strips it rests on them whole. The bottom sits in a dado across the
  front's back, half the front deep, as high as the bottom (off the grid on dado runners the
  bottom stands 5 mm over the front's lower edge, the lowest over an overlay cabinet's bottom
  panel; a sled's least front, `input`'s `sled_least`, is its bottom and 5 mm under and over it,
  on the grid its tongue in its slot's groove in whole pitches, one at least; `fit` and
  `edit::stack` take each drawer's own least): `Joinery::dado`, the same cut as a
  `dado` joint (`dado_cut`) with its own depth and thickness, made while the drawer is open. A
  T-joint takes no fingers: Drawer box joints (none / finger, for the box's corners) leave it a
  dado. **Runner pitch** (`runner_pitch`, #259, built on #383's
  design: a design-wide Woodwork setting, Drawers, `To::Box`, 0 off, 32 to 300 mm, shown with
  Dado runners; `input` and `settings::patch` refuse 1 to 31; the parameter
  `<Prefix>_runner_pitch`, `edit::SIZES`) is `Input::runner_pitch` on a cabinet without doors on
  dado runners, its drawers or none (the parameter then too, so a first drawer added lands on
  the grid; 0 once it is not, `drawers::build`). With drawers it is on the grid
  (`Input::slots`, the whole pitches `P` up the fronts' room from the bottom, `floor((h - plinth
  - 2o - reveal) / pitch)`; the remainder stays open at the top, or is the top drawer's,
  `Input::topup`, when the drawers fill the room, `Input::full`, less than a pitch left; with no
  drawers and no shelves the grooves are cut too): every front `k * pitch - reveal`, `k` at
  least `k_min = ceil((box_front + reveal) / pitch)` (the floor then, not `MIN_DRAWER_FRONT`).
  The stack Drawers and Drawer front height give takes its pitches from `Input::pitches` (Auto
  split, extras at the bottom; a Drawer front height the top one's, on the grid), `drawers::stack`
  making the fronts `(k*pitch - reveal)`; a remembered stack's fronts are snapped to it (up, at least
  `k_min`) and `input::fit` fits it in whole pitches (`step`), and `edit::stack` rounds a new or changed front up to
  `ceil((front + reveal) / pitch)` pitches (down to the most that fit in the open space and a changed drawer's own slot, when those do not and at least `k_min` do), telling the run (`_stacked`'s text, after the stack). The
  grooves are one `<Side> runner 1` and a `solid.pattern.rectangular` `<Side> runners` of
  `slots` copies a side, not a groove a drawer; a sled's bottom is `sled_bottom - drawer_bottom`
  lower so its tongue runs in them (`input` refuses that past the lift under it, as with inset
  fronts and a thick sled bottom). Edit reads a cabinet with no pitch parameter as 0
  (`edit::merge`: made with doors, it is off the grid when they go). Apply settings writes the
  pitch only to a cabinet without doors on dado runners after the settings (`settings::apply`),
  and a rebuild it refuses names the cabinet (`lib::apply`). The cut list counts no slides for a
  cabinet with `Side L runners`.
- Match selected (`match`) is set by the Cabinet hook: `settings::matching` answers
  `{default: selected, visible: true}` when the picked board (the field, else the design's
  selection) is a box or corner cabinet's (`select::owner` and its `Side L`),
  else `{visible: false}`. That is the hook's second read, `document.inspect {bodies: "names"}`
  after `storage.get`: 1-3 ms on the sample kitchen, well within its 250 ms. A hidden field is
  still sent, so the run uses `match` only when something is picked or selected
  (`entries`: `matching && !picked.is_empty()`).
- Match selected links a new cabinet's parameters to its run's shared group (#137:
  `B_height = Run_A_height`; `kit::matched` passes `{prefix, values, names, setup}` to `Kit` as
  `_match`, `names` the group parameter per size). The first match against A makes the group
  (`parameters.add Run_A_<key>` with A's expression, or its value when the expression names one
  of A's own parameters (`names_own`: a name that starts with A's prefix and is not one of the
  app's own (the app's flag on a parameter, `model`: in practice a sketch's dimension, such as
  `Cabinet_plan_l1`, which is the app's, not A's), then `parameters.change A_<key> =
  Run_A_<key>`: `setup`, run by `entries` before the build); a cabinet whose parameter is just
  a `Run_` name already shares that run. So deleting any cabinet breaks no other, and changing
  one cabinet's own parameter (Parameters, Edit, or Apply settings changing its thickness or
  plinth) takes only that size out of the run. An older `_match` without `names` points at
  `<prefix>_<key>` as before; no migration. A matched cabinet gets a plinth only if the selected
  one has one. Material is not matched.
- A cabinet of a run keeps following the run when a base lowers its height (#332): its height is
  the run's shared parameter less the lift (`Run_A_height - 208 mm`), not a number, so it grows
  with the run when the line or the group's parameter changes. `edit::merge` restores the group's
  parameter the height follows from the design (`_run`; `kit::group` reads the design's
  expression, the group's parameter on its own or less the lift a base took off, `base_lift`),
  and `Kit::parameter_as` writes it. A size the user gave a value of its own is out of the run,
  so it is a number as before.
- A height with an expression of the user's own keeps it when a base lowers it (#346): the
  expression less the lift (`Tall - 100 mm - 170 mm`), not a number, so the cabinet follows what
  it followed. `edit::merge` reads the design's expression for the height (`_own`; `kit::own`
  takes the plugin's own term off again, by its text) and `Kit::parameter_as` writes it. The
  line's case and the run's case come first: a height from a line keeps the line's expression,
  and a height of a run keeps the group's parameter. The run's vocabulary is the shared
  parameter's name: that alone is not kept, but an expression over it (`Run_A_height + 100 mm`)
  is the user's own and is kept like any other. A height the user gave a value of its own
  (Edit) is a number, as before. The plugin's own term is found by its text (`kit::own`'s
  `ponytail:`): an expression the user edited by hand so that its last term is the same number
  as the lift is taken for the plugin's, and the user's own term is not kept. When the term is
  not there at all (the expression was rewritten, the terms folded into one, `Tall - 270 mm`
  for `Tall - 100 mm - 170 mm`), the expression is derived from the height the cabinet was made
  with (`kit::derived`), so the height the base asks for is right: its last term is changed, or
  the lift is added as a term of its own when that term is not a length the plugin can read
  (`Tall + Offset`).
- The lift is in each member's expression, not in the group's parameter (`kit::group`'s
  `ponytail:`), and two things follow: the group's value stays the height from before the base
  took its part off (`Run_A_height` reads the line's 910 while the cabinets are 702), and the
  run's owner leaves the run when a base lowers its height, because its own parameter is the
  line's expression again (`A_height = "Top_l1 - 208 mm"`). The group's parameter then drives
  the matched members only: a change of it by hand moves them and not the owner.
- Two limits of that model, named where they are chosen:
  - A line **with no driving dimension** (an edge, or a sketch line nobody dimensioned) gives
    no expression to follow: the size is the number the line is read at (`along_line` puts it
    in `_line`), and Apply settings reads the line again and writes the number. The run's
    expression must not take its place: the size would stop following the line.
  - A **match after a base** (#347): the selected cabinet's height is the run's parameter less
    the lift (`Run_A_height - 170 mm`), or, for the owner, the line's. `kit::matched` joins the
    run that expression names, or the one named after the owner (`Run_A_height`), and the new
    cabinet takes the lift too (the run's height less the selected one's, noted as its
    `base_lift`): it stands beside the selected one at the base's level, so the tops stay level
    and there is never a second group. A base built again with another lift changes its own
    cabinets, not this one (`docs/dev/known-limits.md`).
  - A group's parameter the user wrote with a subtraction of their own (`Top_l1 - 50 mm`) keeps
    its members in the run, and the base lowers them as it lowers any other
    (`Run_A_height - 208 mm`), so they keep following what they followed (#354).
- **Torsion box options** (#380, `Inside` in `cabinet/mod.rs`): internal keys a worktop's torsion
  box passes, not dialog fields, off by default (a cabinet without them builds as before). They
  are internal for now and meant to become Cabinet fields once the dialog has icon and row
  choices (and the manifest has room), so each works on any cabinet on its own and has its own
  unit tests (`..._alone_...` in `cabinet/tests.rs`):
  `_skins` (top and bottom the whole width over the sides, the sides between them, their ends
  joined into the skins by the carcass's and bottom's method: `Cabinet::between`), `_front` (a
  `Front` board a panel thick between the sides and skins, as `back: frame`'s `Back`:
  `Cabinet::frame_board`, joined to all four by the carcass's method; the dividers start behind
  it, `ein` a panel), `_openings` (none, front, back, sides, both, front_sides, back_sides, all:
  `Cabinet::tunnels` and `tunnel`: per compartment (front or back) or row between cross
  dividers (sides) whose slot is longer than high a box and two cylinders through the whole
  depth or width, cutting only the open outer boards and every cross divider (or both sides and
  every divider), `_opening_margin` in (mm, 20 by default; the
  parameter `<Prefix>_opening_margin` while there are slots) from the compartment's sides and
  the inside top and bottom, a pattern over the next compartments as wide), `_divider_at`
  (each divider's centre from the left, mm: the parameters `<Prefix>_divider_<k>`; `cell_x` and
  `cell_w` follow; up to 40 dividers then) and `_cross_at` (each cross divider's centre from the front, mm: `Cross divider <cell>.<n>` in
  each compartment, the parameters `<Prefix>_cross_<n>`, each end into the side or divider by
  the inside's method as fixed shelves; evenly spaced, `Joinery::stack_along` one cut and a
  pattern front to back, dados and single fasteners too, else a joint each). Joints whose run (the clear height) has no room for a row
  (`2*joint_edge + 10`) take one fastener in the middle (`Joint::single`); one right of a
  board with one on its left goes a quarter along (`between`). Finger joints are refused with a
  front board or a frame back: their corners are three boards (it, a side, the bottom or top),
  which each pair's fingers would interleave (`worktop::Torsion::read` says it for a torsion box). A count's parameter past the
  app's 4096 characters counts alike rows once (`joint::summed`). `_crate` (an egg-crate,
  `Cabinet::crate_cross` and `notches`): each cross divider one board from side to side
  (`Cross divider <n>`), its ends into the sides and its edges into the skins by the inside's
  method; where it crosses a divider a halving notch each, `PLAY` 0.5 mm wider than a board and
  half the clear height, the divider's from its bottom edge, the cross divider's from its top
  (one cut a cross divider through every divider, one a divider through every cross divider);
  no joint there. Fasteners clear of openings (`Cabinet::join`, `Joinery::joint_solid`):
  a joint near a slot (`reaches`: the fastener's reach into its board and twice its hole, by
  `Joinery::reach`, past the Opening margin), and every joint of an egg-crate, gets its
  fasteners placed by number on the solid stretches of its run (`joint::solid`), evenly spaced
  within each, `joint_edge` in from a long run's ends, none in a stretch under a millimetre:
  the slots' ranges (`columns_mm`, `rows_mm`) and the crossings (`crossings`) are blocked; a
  joint with nothing blocked, outside an egg-crate, is as before (`Joint::fixed` None).
  An egg-crate's evenly spaced ribs join the skins (and the cross dividers the sides) at once
  (`Cabinet::stacked`, `Joinery::stack_solid`): one cut a stretch, a pattern along it and up the
  stack. A skin fastener skips the crossings only on the notched side (the bottom of a divider,
  the top of a cross divider).
- **Joinery at build** (`src/joint/`): the cabinet's `joints` (a Woodwork setting, filled in by
  `settings::design`; carcass: sides to bottom and top, a `top: rails` cabinet's rails one fastener each,
  a `bottom: rails` cabinet's bottom rails one fastener each (`BOTTOM`), and a `back: rails`
  cabinet's back rails one fastener each over their height (butted with finger joints),
  `Joint::single`) is `none`, `dowels` (the default), `confirmat` or `screws` (4 x 50 mm, a thinner confirmat: `SCREW`), `cam` (thread hole in the face board, cam housing and shank in the end board from the face
  away from `Joint::out`, the housing cut first: the shank into it is about a third cheaper than the other way round, #173; `<Prefix>_cam_d`, `_cam_bolt`), `pocket` (a 9.5 mm pocket and a pilot,
  cylinders on an axis at 15 degrees, a fixed angle: plugin runs take a non-axis `axis`; the
  pocket in the end board's `out` face, or the other with `pocket_face: inside`; its seat `POCKET_SCREW` less the pilot's depth in the face board back from the joint, so the 32 mm screw ends 3 mm short of the face board's far face, #367; refused under 15 mm boards), `biscuit` (a box cut through both boards
  and a pattern, sizes from the `biscuit` choice, `SLOTS`, not parameters; a count parameter per
  size) or `dado` (box cabinets only: the end board
  is `Joinery::extension` (`<Prefix>_dado_depth`) longer at each end in the builder, and the
  joint is one box cut of its volume in the face board, through front to back; nothing counted;
  a corner cabinet refuses it, as its L-shaped boards, chamfer picked by point and backs would
  all have to grow), or `finger` (#131: box and corner cabinets, carcass only; `joints_inner` refuses it):
  `Joinery::extension` is the thickness, so the end board runs through the face board, and each
  joint is two box cuts in the overlap (`joint::finger`): `<face> finger <end>` from the second
  finger on, `<end> finger <face>` from the first, `w = run / (2*floor(run/(2*fw)) + 1)` with
  `fw` the parameter `<Prefix>_finger_width` (auto, 0: the expression `<Prefix>_thickness`, so
  the parameter holds the thickness; Apply settings tells the auto and a width of its own
  apart),
  repeated every `2w` by two shared rows (`<Name> fingers <n>`) for the whole shell: 8 cuts and
  2 patterns a cabinet. The cut list notes the boards (`cutlist::fingered`, `_fingered`).
  Over a plinth board or notch (`closed_bottom` in `Joinery::new`) the bottom's joints take the
  third scope, `BOTTOM`: `none`, butted, unless `finger_bottom` is yes
  (Woodwork settings, design-wide), as its fingers would be closed mortises. The plinth board's
  ends meet the sides' inner faces by the carcass's method (`CARCASS`, #402): a vertical run of
  its height with one fastener in the middle (`Joint::single`, a toekick is about 100 mm high),
  reaching into the sides' grooves in a dado and through them with fingers as the top does; a
  biscuit that leaves less than a millimetre of the plinth at each end is refused (`slot_fits`),
  and so is a finger wider than half its height, where no pair of fingers fits (`finger_fits`).
  Both checks run when the cabinet is built: a later change of `Name_plinth` or
  `Name_finger_width` in Parameters is not checked again until the next Edit or Apply settings
  (`docs/dev/known-limits.md`).
  Corner cabinets
  (`corner::Corner::fingered`, `corner`): every corner joint, the boards grown by `t` on their
  fingered edges in `carcass` and a `t x t` square cut out of the bottom and top where two
  uprights meet (`<Part> corner back left`, ...); butted (`joint_by("none")`) where it is a
  T joint (a wall mount's backs on the bottom, under the top, against the ends' middles) or
  would move the diagonal's chamfer (bottom and top to the ends); no other board has them (the top
  and the rails are flush with the sides' tops).
  Drawer boxes: `drawer_joints` (none / finger; Woodwork settings, box only), read as `Input::box_fingers`; `cabinet::drawers` runs the box's front and back
  through the sides and cuts the four upright corners while the drawer is open (in its
  component), fingers as wide as the box boards (`drawer_thickness`), 8 cuts and 2 patterns a
  drawer. The cut list notes the boards (`cutlist::fingered`, `_fingered`);
  absent is `none`, so a cabinet made before rebuilds as it was.
  `drawer_front` (#163; separate / integrated; Woodwork settings, box only, design-wide like
  `drawer_joints`), read as `Input::integrated`: integrated makes no `Drawer <n> Front`; the
  box's `Box front` takes its height, depth place, thickness (`et`) and handle holes, and the
  box's x and width (#223: flush with the sides, so the fingers stay open; the slide gap
  shows), the sides, back
  and bottom stay at box size behind it (butted); with finger joints the sides run forward
  through it (`side_y` = `efront`, `box_d + et` deep) and the corner cuts are `et` deep. The
  side's raised section (up to the strip above, #285) then stays behind that front: the
  front's top edge cuts the side's front top corner off (`<Drawer> <Left|Right> notch`, a box
  cut over the front's depth, as tall as the side is above the front's top edge, never less
  than a thousandth of a millimetre), or the side would run into the front of the drawer
  above. The cut
  list bands it as a front when its drawer has no `Front` (`cutlist` before `role`). The hardware
  list's plain `Drawer slide, pair` (from `Front` bodies) counts no integrated drawer, which
  always has named slides. Absent is `separate`.
  `joints_inner` (read only when the cabinet has dividers or the rail between drawers and
  doors, `INNER`) does the dividers' ends into the bottom and top (`Joint` along Z) and the
  rail into the sides, rows along the shelves' depth from `ein`; and without shelf pins (`input.fixed`)
  each shelf, per compartment, into the
  side or divider at each end, a compartment's shelves at one end as a stack
  (`Joinery::stack`, all but finger joints and dados): one cut through the board and every
  shelf (`targets`), its pattern 2D, up the stack by the shelves' pitch (`count2` the shelves),
  named after the lowest shelf. A cut costs more the more holes its board has, so a cut and a
  pattern per shelf grew with the square of the shelves: a 2100 mm cabinet with five fixed
  shelves went from 4.9 to 2.8 s (0.51.2). A shelf right of a divider is `Joint::between`: half a pitch
  along, one fewer, so the two shelves' holes in a divider do not meet; two dados opposite in a
  divider are refused past `(t - 3 mm)/2`. So a cabinet made with this branch's joinery and
  no pins gets joined shelves on its next Edit; one with no remembered method has `none` and
  stays as it was.
  `Joinery::new` reads it, checks the sizes and makes the parameters they need, once each
  (`<Prefix>_joint_spacing`, `_joint_edge`, `_dowel_d`, `_dowel_length`: settings in mm, given
  to the builder in the cabinet's unit, `edit::SIZES`, so Edit takes them from Parameters and only changes the
  method). `Joinery::joint` gives a joint's cuts: one cylinder (a dowel's through both boards,
  `targets` two; confirmat a clearance in the face board and a pilot in the end) and a
  `solid.pattern.rectangular` along the row, count `max(2, ceil((run - 2*edge)/spacing) + 1)`,
  an expression, so the number follows a resize; joints that run the same way with the same
  count share one pattern (`Row`). They are cut in the builder's last commands, before the pin
  rows (a cut into a board full of pin holes is slow), with the cabinet on its component's
  origin, where a pattern keeps its copies. A 2D pattern (bottom and top rows in one) made new
  bodies of the copies that missed the targets: not used. Time goes by the hole, about 70 ms
  each on this machine (each copy is a boolean), more in a big design: the default spacing is
  250 mm. A cut costs about 10 ms, 9 more per cylinder it cuts and 6 more per hole already in
  the board (0.51.2, measured on a 2000 mm board): one at a time, a board's holes cost the square
  of their number. So `fittings::hole` (hinge cups and plates, handles, slide screws) makes
  each cylinder a body named as its feature and `Kit::finish` cuts each board's in one
  `solid.combine` (`<Board> holes`), after the joints and pins, whose many cuts are cheaper on
  a board without them; a board with one such hole gets the plain cut back (a combine is a
  command more, and each command costs more the bigger the design). A 2100 mm cabinet with two
  doors (four hinges each) went from 3.0 to 2.0 s. Measured in the sample kitchen: a box cabinet 3-7 s, the corner cabinets 7-8 s (about
  4 without joinery). `finish` adds
  the parameters the cut list counts from, `<Prefix>_dowels`, `_confirmats`, `_screws` (the rows'
  counts summed; `parameters.change` on an edit, `0` when no longer used: `joint::COUNTS` go
  into `_existing` only), and `joint::hardware` names the items from them (the dowel's size from
  its parameters), for a cabinet that is still there (its `Side L`). Features `<Name> joint
  <face> <end> <method>`, `... pilot`, `... row`, in the cabinet's folder. A dowel's depth in the face is `min(t - 5 mm, (L + 2 mm)/2)`.
  A corner cabinet (`corner::Corner::joints`, `joints` only) joins the backs' upright ends (into
  the back leg's end and the back return), the back return's front end (into the return's end)
  and the bottom and top into the four uprights; with a wall mount the backs stand on the bottom
  and under the top (joints along Z). Split, each piece is joined to what it meets and the two
  keep their fixed `return dowel` pair (an edge joint; the cut list's `Dowel, 8 x 60 mm`).
  A corner cabinet's shelves stay on pins (fixed only on a box cabinet).
- **Handle-less fronts** (`handles` `grip`, `groove`; #180, `fittings::grip`): no screw holes, so
  no handles in the hardware list. A groove is one cylinder cut along the edge (20 mm, its axis
  in the front face, 25 mm from the edge); a grip edge is a box made on the back edge, turned
  45 degrees about it (`solid.move`) and cut away by `solid.combine`, all by names, never a
  chamfer's edge pick (the naming depth, below): 3 commands a front. A drawer front's top edge,
  or its bottom on Handle position Bottom (#230); a door's top or bottom by `fittings::grip_on_top`
  (auto by floor or wall unit, also on a tall door; middle is the top for a groove, refused for a
  grip edge), on the corner's folding door only. A grip edge's front is `grip_gap` (Woodwork
  settings, design-wide, the parameter `<Prefix>_grip_gap`; `fittings::grip_gap` checks it and
  that `MIN_GRIPPED` of the lowest front is left) shorter at its grip edge (`fittings::gripped`,
  `Cabinet::gripped`), a drawer's box with it, so a finger fits behind the bevel. `fittings::profile_fits`
  refuses a front too thin for it. Both run a millimetre past the front's ends.
  Handles are two Woodwork settings, no Cabinet field: `handles` (Drawer handles, Drawers
  section, with `tab`) and `door_handles` (Door handles, Doors section, no `tab`; `none` by
  default; `fittings::door_handles`, `Input::door_handles`, a corner's doors' `handles`), both
  `To::Cabinets`, `PER_CABINET` and Edit-only fields (`edit::EDIT_ONLY`), like `fronts`.
  `Cabinet::handles` picks a front's by its part (`Door...`); the grip gap goes on the doors or
  the drawers by their own handles (`gripped_door`, `gripped`). Fronts' Handle position and
  Grip gap stay shared, without a condition (a condition cannot name another entry's field).
  `build.plugin` gives a test's `handles` (not `tab`) to the doors too, as one field did before.
  `tab` (#181, drawers only; doors get nothing; #247): the
  cabinet's fronts are inset (`input`: `fronts` overlay is taken as inset, and Panel's overlay
  check skips a tab cabinet), the drawer's `Bottom` its lowest part at the front's lower edge,
  under the box (from the front's face to the box's back, as wide as the front, #284: out under
  the slides, unless the lowest box side is under the slide members' 45 mm (`wide` in
  `drawers`), then as wide as the box; on runners as before) with the front
  (`bb` shorter) and the box's boards standing on it (`bz = z + bb`, as on runners); the box clears
  only above (`lift`; `lift_mm` its number, and `wide` the guard: the lowest box side, `lowest -
  lift_mm - box_t[1]`, must leave the slide's 45 mm members above the bottom's top face).
  ponytail: `wide` is a build-time number: it does not follow `Cabinet_height`,
  `Cabinet_thickness`, `Cabinet_plinth` nor `Cabinet_drawer_bottom`, so a cabinet made shorter,
  its panels or its drawer bottom made thicker, or its plinth raised after the build can leave
  the slide's members over the widened bottom. It is one guard for the whole stack, the lowest
  drawer's, so a low drawer keeps every bottom as wide as the box.
  `tab` joins `Bottom tab 1/2` (boxes) and `corner 1/2` (cylinders, `TAB_R`) to it,
  `min(<Prefix>_tab_width, box_w)` wide (`tab_width`, Woodwork settings' Drawers,
  120 mm, a parameter while drawers have the tab, `edit::SIZES`) and `TAB_OUT` (12 mm) past the
  front's face, with a `Bottom tab cove` cut along it from below (#256: `COVE_R` 6 mm, its axis
  `COVE_R - min(COVE_DEPTH, bottom/2)` under the underside, so it cuts `min(COVE_DEPTH,
  bottom/2)` deep, half `TAB_OUT` in front of the face). No notch, no groove. Refused with undermount slides, strips and drawers over doors.
- **Grooved fronts** (`front_style` flat, vertical, horizontal: per cabinet with a Settings
  default, as `fronts`; `groove_shape` square or round, `groove_spacing`, `groove_depth`:
  design-wide, the parameters `<Prefix>_groove_spacing` and `_groove_depth` on a cabinet with
  fronts; #182, `fittings::grooves`, `front_grooves`): one cut (a box, or a cylinder centred on
  the face) the front's whole length and one pattern a front, `max(round(len/spacing), 2) - 1`
  grooves at `len/strips`, so they follow a resize. A V groove (`groove_shape` v) is a triangle
  sketched square to the groove at its start (`<cut> V`, its plane's origin and its points
  expressions with units over `_groove_depth`: a bare number in `sketch.line` is mm, text in the
  design's unit) and a `solid.extrude` cut along the front, which
  patterns; a turned box and its combine cannot be patterned ("cannot be patterned or mirrored
  yet"). 5 commands a front instead of 2.
  The depth stays clear of the cups (`t - CUP_DEPTH - 1`, or `t/2` without doors).
- **Shaker fronts** (`front_style` shaker, #183; `frame_width`, `panel_thickness`: design-wide,
  the parameters `<Prefix>_frame_width` and `_panel_thickness`; `fittings::frame`, `front`): the
  part's own name is a stile (a door's hinge stile, so cups, hinge models, `cut` and select work
  as before; a drawer's left one, so `Drawer n Front` still counts), plus `<part> stile`,
  `rail bottom`, `rail top` and `panel`, and one box cut of the panel's size through the four
  frame boards as the groove (`PANEL_GROOVE` 8 mm): 6 commands a front instead of 1.
  `Kit::pieces` notes the boards and `fittings::hole` cuts `Kit::targets`, all five, so cups and
  handle holes need no change (a cut into a target it misses is fine). A door's handle goes to
  the middle of the other stile (`handle_edge`). Drawer fronts lower than `framed` (2 frames +
  60 mm), and integrated ones, stay flat; such a door is refused. The cut list's `role` takes
  ` rail top`/` rail bottom` across, ` stile` and a front's ` panel` upright.
  `glass` (`Input::glass`): a framed front's panel (doors and drawer fronts) is `<part> glass`
  instead, `GLASS_T` 4 mm, not in `Kit::targets` (no hole into it). A glass drawer front's
  handle is at `frame_width/2` into its top rail on Handle position Top or Auto, the bottom rail
  on Bottom; middle is refused (`input`, with `Input::framed_drawers`, which
  `cabinet::drawers` uses too). `fittings::is_glass` (a name
  ending ` glass`): `lib.rs` gives those bodies `material::GLASS` (always `GLASS_OPACITY`, not
  in `BOARDS`, so See-through boards leaves it) and the Material entry skips them; the cut
  list leaves them out of the boards and buys them as `Glass, 4 mm, L x W mm` by size.
- **Pilaster strips** (`shelf_support` pins / strips, #264; a Cabinet and Edit field shown with
  Shelf pin holes, `edit::CABINETS`, `Input::pilasters` in both builders): `Cabinet::strips` instead of
  the pin rows, made with the carcass: each face carrying shelves (both of a single divider,
  `left`/`right`) gets `<board> pilaster dado <front|back>` (`STRIP` 16 x 5, over the shelf
  zone; the back on the back pin row's line, the front `STRIP_SETBACK` 68 mm in, 3 mm behind a
  hinge plate's back edge (`PLATE_SIZE` 40 deep about `HW_setback`), on every face, doors or not; `input::read` refuses a shelf under 121 mm, where the two would overlap) and the body `<board> pilaster <row> (<len> mm)` in it, the length
  `Input::clear_h` rounded at build (a resize leaves the name, as a slide's label); `clips` puts
  `<shelf> clip` (`CLIP` 10 out, 6 high) at its front left and a 2 x 2 pattern of it.
  `hardware::is_model` takes ` pilaster ` and ` clip` names, so measures hide them; the cut list
  counts `Shelf clip` (four a shelf of a cabinet with `Side L pilaster dado front`) and `Shelf
  pilaster strip, <len>` from the strips' names. Shelves keep the pin grid's heights. Corner
  cabinets: `Corner::strips` over `shelf_faces` (the pin rows' four faces, shared with `pins`:
  first row's place, way in, way to the second row, run), a dado and strip at each row (the
  row by the opening `STRIP_SETBACK` in: a face along y starts at the front, one along x ends
  there), and
  per shelf (not a split shelf's `return` piece) a `<shelf> <board> clip` at each face and a
  pattern of it along the face; the cut list counts eight clips a shelf there (`Back return
  pilaster dado front`).
- A box cabinet's `top` (#282; Cabinet and Edit, remembered like any field, no Settings default
  as Auto already depends on the wall mount): `auto` (the dialog's default: rails without a wall
  mount, else full), `full` or `rails`; absent (a cabinet made before, unit tests) is `full`, and
  `build.entry_step` sends `full` unless a test gives it. Rails: no `Top` body but `<Name> Rail
  front` and `<Name> Rail back` (`RAIL_D` 100 mm deep, top face at `_height`, the back one
  ending where the shelves' depth ends); otherwise a standard cabinet (shelves, pins, dividers,
  drawers, doors, Drawer inside as under a top). `select::side` sends Place's Auto on a rail to
  the origin; a script selects such a cabinet by a side or a rail; Match and Worktop read the
  height from the sides. A depth that leaves less than two rails' depth is refused. The back
  groove is not cut into a top it does not have. The sides' joinery goes into the bottom and,
  one fastener each, into the rails (`Joint::single`); a divider's top end the same into each
  rail (the front one over `RAIL_D - ein`). The sink base (`kind`, a false front, half-depth
  boxes, no shelves) was removed for it; a stored `kind` is ignored. No oven housing, by
  decision.
- A box cabinet's `bottom` (#304; Cabinet and Edit, per cabinet only, no Settings default as
  `top`): `full` (the default, and what a cabinet made before has) or `rails`, shown only with
  drawers and no doors (`x-solidcraft-visible-when`); a stale `rails` on a cabinet with doors
  or without drawers is taken as `full`, as for the other hidden fields (`input::read`, and
  `edit::assumed` gives `full`). Rails: no `Bottom` body but `<Name> Rail bottom front` and
  `<Name> Rail bottom back` (`RAIL_D` 100 mm deep, a panel high, their lower faces at z = 0,
  the back one ending where the shelves' depth ends, as the top rails); the drawers are as
  they are with a bottom board. A plinth is refused (the cabinet stands on its sides and
  rails); a depth that leaves less than two rails' depth is refused, as for the top rails. The
  sides' joinery goes into the rails, one fastener each, down through the rail into the side
  (the `BOTTOM` scope); `base::screws` goes through the rails as through a bottom: the base's
  front board runs under the front rail, so two screws go down through it. The back rail ends
  where the shelves' depth ends (542 mm from the front of a 560 deep cabinet with a back in a
  groove), at the front face of the base's back board, so the board's middle line — where
  `base::screws` puts the screw — is past the rail's end and none is made there: with the
  default 18 mm frame the cabinet on a base gets two frame screws, not four. **What decides it
  is the frame's thickness against the rail's end**, not a fixed number: the back board's
  middle line is at `d - t/2` from the front and the rail ends `d` less the space the back
  takes (12 mm of groove and the back's 6 mm), so the frame must be over `2 × (the space the
  back takes) + 9 mm` — 45 mm with the default boards and back. A frame's thickness is its own
  (a board frame's 3 to 50 mm, 18 by default; a timber frame's 20 to 150 mm, 48 by default): a
  timber frame reaches the back rail as it is, and the cabinet is screwed down at the back as
  well; a board frame must be made thicker than usual to get there. The back's
  groove or rabbet is not cut into a bottom the cabinet does not have.
- A box cabinet's `back` takes a fourth kind, `rails` (#306; Cabinet and Edit, and Woodwork
  settings' General as a default for new cabinets): `Back rails`, no back board at all but two
  upright rails, `<Name> Rail back top` and `<Name> Rail back bottom` (`BACK_RAIL_H` 100 mm
  high, a panel deep, as wide as the inside (`eiw`), plus the dado's depth at each end in a
  dado, as the top rails have), their rear faces flush with the sides' back edges
  (y = `d - t` to `d`). The shelves, pins, dividers and drawers stand in front of them
  (`shelf_d` = `d - t`, a panel less behind inset fronts). The top one stands under the top
  (its top face at `h - t`), or with top rails at `h`, flush with the sides' tops, and then
  the flat `Rail back` is not made: the upright one is the top back rail. The bottom one
  stands on the bottom board (its lower face at `plinth + t`), or, with the bottom rails
  (#304), at the sides' lower edges in place of the flat bottom back rail. The sides' joinery
  goes into each rail, one fastener each, over its height and out of its rear face
  (`CARCASS`); with finger joints the rails are butted (no extension and no joint at all), as
  a finger joint in the middle of a side would be a closed mortise. A cabinet less than 200 mm
  high between its bottom and top is refused (the two rails would overlap), and so is one with
  a wall mount board (which needs a back in a groove or none). The back's thickness is not
  used, as without a back.
- `cabinet::build` refuses a cabinet of more than 230 commands (the run itself takes the rest
  of the app's 256; with hardware models on it first builds again with them off, and refuses only
  if that also exceeds it), counting the shared hardware parameters it may have to make: a wide tall
  cabinet with many doors, shelves, pins and labels can reach it.
- **Hinges and slides** (box cabinets, corner doors' hinges too; `src/hardware/`, holes in `cabinet::doors` and
  `cabinet::drawers`): every hole is a cylinder cut (`fittings::hole`) whose size and place
  are expressions over the shared `HW_` parameters, made once per design (`hardware::parameters`,
  run by `make` when the builder's commands mention `HW_`). A door's cups (`<Door> hinge cup n`,
  which the cut list counts) and the plate's two holes in the side it hangs on (`<Side> hinge
  plate n.k`, cut after `Kit::hinge` so the cabinet is active), `HW_setback` behind the front
  of the opening (`ein`, the shelf pins' line); a hinge edge on a divider gets no plate holes.
  With three overlay doors or more (inset ones alternate as asked) the end doors hinge on the
  sides whatever `door_hinge` says
  (`cabinet::doors::hinged_left`), so only the doors between hang on a divider (the first of
  them on the side `door_hinge` says, the rest alternating); such an
  overlay door covers half of it and gets half overlay hinges (`hardware::HALF_OVERLAY`, the
  9.5 mm crank), its cups named `<Door> hinge cup n (half overlay)`, which the cut list counts
  as "Hinge, cup, half overlay" apart from "Hinge, cup" (#157). **Double dividers**
  (`double_dividers`, Woodwork settings, box only, `no` by default, given as a bool;
  `Input::double`, used only with overlay doors one per compartment): each divider is
  `<Name> Divider k L` and `R` side by side (`Cabinet::dividers`, `cell_x` with `2*t`), the
  shelves' pins blind from each board's outer face, the fixed shelves joined to their own
  board, and a door hinged there takes a straight hinge (crank 0) with its plate holes in that
  board (#176).
  A drawer box's sides (`<Drawer n Left> slide k`, cut before `Kit::close` while the drawer is
  active) and the carcass sides (`<Side> Drawer n slide k`, after), whole pitches apart as the slide's length allows; the box is
  `2*HW_slide_t` narrower than the opening, and one shallower than 250 mm is refused
  (`input::MIN_SLIDE`, numbers only). The box cabinet's cups are moved to the pins' grid
  (`hardware::on_grid`, from `Cabinet::shelf_zone`'s base, the rail's top under doors over
  drawers): a plate's two holes are pin holes or clear of the rows, never half into one. The
  grid is `HW_pitch` and the pin rows' `PITCH`, which part if `HW_pitch` is changed. Corner
  doors use the same (`hardware::cups`, `cup_holes`, `plate_holes`, which the box cabinet's
  doors call too): the grid over the bottom panel, the first door's plate holes in the end it
  hangs on (`corner::doors`, after its hinge), none for the fold (it hangs on a door) nor the
  diagonal door (its ends stand at 45 degrees).
  **Models** (`hardware_models`: `on` by default, `off`, `cut`; Woodwork settings and Edit, kept by
  `Kit::models`): `hardware::copy` pushes an `occurrence.copy` of `HW hinge` or `HW hinge crank
  <c>` (cup and arm, in the door, from `cup_holes`, so corner doors too, but not a corner's fold
  door, which has cups and no plate holes: `crank` None, a door-to-door hinge is not modelled; `hardware::hinge`:
  the caller gives the crank, 18 for inset, 9.5 for a box cabinet's hinge edge on a divider,
  else 0), `HW hinge plate` (in the cabinet, over each cup's plate holes, from `plate_holes`:
  none on a divider or the diagonal door) and `HW slide cabinet|middle|drawer <length>` (each
  drawer side; the cabinet member in the cabinet's component, the drawer member and, on a
  3-section slide, the middle member in the drawer's, in `cabinet::drawers`; the middle member
  moves the drawer's whole travel, as half would need a driven joint), with our own keys
  `_matrix` and `_cut`. A hinge is its cup, a `RIM` (40 x 1.5) on the door's back face and a
  `BOSS` over the cup where the arm starts, both outside the door so `cut` cuts only the cup; the
  plate a cross, its middle as high as the arm and `WINGS` (12 x 3) as high as the plate, over
  the screw holes (#140: the bounding boxes and the copies' places are as before). Sizes are constants after a Blum CLIP top 110° hinge on a 0 mm plate and a 45 mm ball-bearing slide
  (`PLATE_SIZE` 8.5 x 40 x 48, `ARM_SIZE` 11 x 52 x 16, `MEMBERS` 6/3/4 thick and 45/40/35
  high): the arm lies on the plate's outer face for the standard geometry (`ARM_REACH`, the cup
  6.5 mm inside the side: 22.5 in from the edge, 18 mm sides, 2 mm reveal; other thicknesses
  or reveals leave it off by the difference, as the definitions are shared), and a crank moves
  it that much towards the hinge edge. The
  turn is given by two unit axes: the model's -Y goes `into` the board and its -X `toward`
  (for a hinge the hinge edge from the cup, so the arm reaches that way: a right-hung door's
  hinge is turned half about Y; `upright` for the rest). `component` in `lib.rs` strips
  them, runs the copy and then `occurrence.move` with `matrix` (the translation column
  expressions, which a move keeps and follows; `occurrence.copy`'s `translate` takes numbers
  only): 2 commands a model. The definitions are components in `Woodwork hardware` at the root
  (`hardware::definitions` of `hardware::wanted`, the components a build copies: one slide
  definition a length, since a move cannot scale; made by `component` before the cabinet when
  one is missing, then back to the user's component): a definition inside a cabinet is deleted with it, with every
  copy elsewhere, and Edit deletes the cabinet. `Woodwork hardware` stands on the origin and
  `component` hides its placement (`browser.visibility` with `paths: [[its occurrence]]`,
  `hardware::home`) each time it adds a definition: a run's hide is kept since 0.51.2
  (tangency-labs/solidcraft#22153), the copies elsewhere still show, and Fit leaves it out.
  Before, it stood just under the floor beneath the first cabinet (`HIDDEN`), where it showed
  from below. In a plugin run a body made in a moved component lands shifted by where the
  component stands, so an older design's `Woodwork hardware` goes back to the origin before a
  definition is added (in a design older still, a definition made later stood offset from its
  component, so every copy of it floated from its cup or slide until its component is deleted
  and the cabinets using it are edited; `tests/test_hardware.py` checks every hinge copy
  against its cup and every plate against its holes, Edit included). Every `inspect.measure` reply in a run goes
  through `hardware::hide` (`execute`), so the cut list, drawing, worktop, select, Edit's
  materials and panels never see a model; the hardware list still counts features (`hinge
  cup`, drawer fronts), so nothing is counted twice. A drawing's views are of the cabinet's
  component, so they draw the models in it. `cut` drops the cup cylinders and, after the
  build, combines each door with its copy (`hardware::world_name` from one `component.list`,
  the occurrences' names from the root), the feature named `<Door> hinge cup n`; outside the
  cabinet's history folder. On 0.46.1 every combine against a copy makes every later
  `occurrence.copy` and `component.create` re-evaluate it (tangency-labs/solidcraft#20787,
  for 0.47), so it is not the default; the app's version cannot be read in a run, so it is not
  refused there. `cabinet::build` counts a copy as 2 commands, a cut as 2 more plus one
  `component.list`, and the definitions it copies (`hardware::cost`); over 230 it builds the
  cabinet again with `off` and says so (`hardware_models` in the summary).
  **Slide length** (`slide_length`, no field: auto at build, a value an older cabinet remembers kept): `hardware::SLIDES`,
  250, 270, 300 to 650 mm and 10 to 28 in; `auto` is the longest of the cabinet's unit
  (`Kit::unit`) within the box depth less `SLIDE_CLEAR` (3 mm), and a chosen one that does not
  fit is refused (`hardware::slide_length`, read in `cabinet::input` as `Input::slide`, mm and
  the label `450 mm`). The label is the slide models' definition names, their bar length, and
  the back screw hole's place (`HW_setback + floor((L - 2*HW_setback) / HW_pitch) *
  HW_pitch`); the box side holes are named `<Drawer n Left> slide k (450 mm, full extension)`, and the
  cut list counts `Drawer slide, full extension, 450 mm, pair` from ` Left slide 1 (` (the
  rest of the drawer fronts, older drawers, as `Drawer slide, pair`). **Slide type**
  (`slide_type`, Woodwork settings and Edit, `BOX_ONLY`: `partial`, `full` by default, `over`;
  `hardware::SLIDE_TYPES`, `travel`: 75 %, 100 %, +25 mm) is the drawer joint's limit
  (`Input::slide_type`), and 2-section slides have no middle member. **Slide position**
  (`slide_position`, #279: where the slide sits on the drawer box's side): a design-wide
  setting, in the Drawers group (`Box`, so no corner cabinet takes it), `middle` by default.
  `Input::slide_position` reads it; `drawers`' `slide_z` is the middle of the side's height
  (`bz + side_h/2`), the slide's lower edge `SLIDE_EDGE` (5 mm) above the box's lower edge
  (`bottom`) or its upper edge that far below the side's top edge (`top`, so it follows the
  side's height). The edge is measured on the slide as a whole (its tallest member,
  `hardware::MEMBERS`, 45 mm, half of it), so the drawer member (35 mm) stands level with the
  bottom board's underside (`BOTTOM_UP`, 10 mm) while the slide keeps that edge (a bottom of
  14 mm or less). The hole is clear of the bottom groove: the groove's band in the side is from
  `BOTTOM_UP` to the bottom's thickness above the box's lower edge, so at the bottom the hole
  stands a hole's diameter (`HW_box_screw_d`) above the groove's top, and a thicker bottom's
  groove lifts the slide (`max`) and the drawer member with it. The `top` position is lifted
  the same way when the side is too short for the rule and the groove at once (at its minimum
  height, 50 mm, with a bottom of 10 mm or more), so its hole always stands a hole's diameter
  above the groove's top, as at the bottom. The box side's holes, the carcass side's beside
  them and the slide's models all follow `slide_z`. Side-mount slides only: undermount slides
  and runners keep their place (they are built before `slide_z`).
  Known limit: the `middle` position, as before, lands in the groove's band when the side is
  short: at its minimum height (50 mm) with a bottom of 14 mm or more.
  **Hinge opening**
  (`hinge_angle`, Woodwork settings and Edit: 95, 110 by default, 165; `Kit::hinge_angle`) is
  every door hinge joint's limit, the box cabinet's, the corner's first door and the diagonal
  door; a corner's fold stays 90 (it lays the second door flat on the first). The hinge model
  is the same for every angle. Hinges a door: `fittings::cup_heights`, 2 up to 900 mm, 3 to
  1600, 4 to 2000, 5 above (the first two cups at the ends keep their names). The cup's two
  screw holes (45 apart, 9.5 off its centre) are not cut: 2 commands a cup more.
  **Strip runners** (`strips`, #146; `Input::strip`, with `runner` for the play): the dado runners' drawer, its box the opening less `2*play` wide (#285: the box's sides stand close to the cabinet's sides, the strips under its bottom, not between it and the carcass), on `<Side> strip <n>` boards (`<Prefix>_strip_thickness` 12, `_strip_height` 18: Woodwork settings' Drawers `strip_thickness`, `strip_height`, `Box`, shown with Slide type Strip runners; then parameters, `edit::SIZES`) under the bottom from `ein + STOP` (20 mm, `drawers::STOP`), `eshelf_d - STOP` deep (#261: the runners stop short of the front, so the face of the carcass stays clean with an empty slot; the box's bottom still reaches past them, riding over the strips' front ends) (the box's base raised by `max(0, strip_h - BOX_CLEAR)` and the box that much lower, so the strip clears the carcass bottom, rail or drawer below; play less than the strip's thickness), made with `panel` in the cabinet's component; no `runner_depth`. The box's sides reach up to just under the strip above, the next drawer's strip a kicker so a drawer pulled out does not tip. Only the lowest box has a board under it (#444): it is lifted as on dado runners (`lift`), the others `BOX_CLEAR` less the reveal, so strip `n + 1`'s lower edge is level with front `n`'s top edge and box `n` ends `play` under it, clear of the front above (`input`'s `strip_lift` checks the same room). The top drawer has no strip above: its sides reach up to just under the top, or under the rail between the drawers and the doors. The front's height stays as it is, and the side and back height settings cap the boards. Two cabinets are refused for the room the strips leave (`input`, `MIN_BOX_SIDE` 50 mm): one whose lower drawers have less of it under the next drawer's strip (`side_room`: `front_h - strip_lift - play - bottom`, the lowest drawer's being the least), and one whose top drawer has less of it under the top or under the rail (`over - play - base`, the base from the drawers' lower edge `drawer_z`, at the top of the cabinet when they are over the doors, plus the grip gap when the drawer fronts have a grip edge at the bottom, which raises them and their boxes with them). Both messages say how much room is missing and name the strip height and the field the room grows with: the drawer front height with the doors (every front alike) and, with the drawers alone, the cabinet's height for the lower drawers (their fronts share what is left of the top one's) and the top front's height for the top drawer when it is set, else the cabinet's height. On dado and strip runners (no stop) the box runs to the back and stops against it (#257; with Back None nothing stops it): `box_d` is `eshelf_d + ein - eback` (from a reveal before an overlay carcass), not `BOX_BEHIND` short, in `drawers`, `input` (travel) and `from_drawers`. **False back** (#258, #290): `Input::false_back` (Woodwork settings' Drawers `false_back`, default 120 mm, 0 none; parameter `<Prefix>_false_back`, in `edit::SIZES`): `<Drawer> False back`'s back face that far from the box's back end (`drawers`); `from_drawers` sizes the asked inside depth as the space in front of it (`box_d = inside + front board + false_back + its board`, else `+ back board`); `input` refuses less than a board or under 50 mm in front. The dado runners' grooves keep running out at the front: the bottom slides out of them, so a set-back there would lock the drawer in. That half of #261 is open: it needs another design (the drawer in from the back, or a bottom that does not run in the groove). The cut list counts no slides for a drawer whose `Side L strip <n>` body is there; the strips' screw holes are not drilled.
  **Bottom groove** (#247, every box but on runners or with a tab): `drawers`' `grooved`: the
  `Bottom` `BOTTOM_GROOVE` 6 mm larger on each edge, its underside `BOTTOM_UP` 10 mm over the box's
  base (undermount: at `UNDER_RECESS`), and one box cut of its size from `Left`, `Right`, `Box front`
  and `Box back` (`<Drawer> Bottom groove`): stopped in a finger-jointed box's front and back. The
  back keeps its height (four-sided groove, not a slide-in bottom).
  **Undermount** (`under_partial`, `under_full`; `Input::under`): box inside = opening - 42 mm
  (`21 mm - bt` a side, so `drawer_thickness` over 16 is refused), box as long as the slide
  (`hardware::UNDER`, `under_length` against the inside depth), bottom `UNDER_RECESS` 13 mm up,
  `<Box back> notch 1/2` (35 x 13), a 6 x 10 mm hook hole by each (the left one named
  `... Left slide 1 (<length>, <type>)`, which the hardware list counts), and `HW slide under
  <length>` (`UNDER_SIZE` 12 x 14) under each side in the drawer's component; no side holes.
  Sizes unconfirmed, from Blum's sheets. Sample kitchen, local: models on cost up to 1.5 s a cabinet run more than off.
  **Fastener models** (`fastener_models`, Woodwork settings, `off` by default by the user's
  decision: they are for looking, with See-through boards; remembered, absent is off; none
  with `hardware_models: off`; `Joinery::fasteners`): after a joint's
  hole `Joinery::fastener` pushes the same command without `operation` and `targets`, named and
  `body_name` `<cut> fastener` (a confirmat or screw: the clearance hole as long as the screw; a
  cam: a 6 mm rod from the bolt's tip, `cam_bolt` long, and the housing; a pocket screw: its
  pilot; a biscuit: its slot; a dowel: the hole), and the row adds a
  `solid.pattern.rectangular` of `bodies` (`<row> fasteners`, copies `<name> (2)`, a fraction of a
  millisecond; a pattern of new-body *features* names its copies `Body1`). One command a joint
  and one a row. `hardware::is_model` takes a name ending in ` fastener`, or ` fastener (n)`, so
  `hide` keeps them from every measure; the drawing's views show them, as the hinge models.
  **The naming depth:** SolidCraft names a feature's faces from its history only up to
  `MAX_DEPTH` 400 (`crates/doc/src/naming.rs`; the depth is the highest of every body's in the
  design plus one a feature, `eval.rs` `stamp`), and past it `Body:face:k`. A chamfer picked
  past it stores `Wall corner Cleat:face:3|...:face:5`; deleting an earlier cabinet brings it
  under 400, the face is `F662:+z` and the chamfer fails ("no longer exists as it was picked").
  The sample kitchen without fasteners had 419 features before the wall corner's bevel (not all
  count) and survived; with them everywhere it did not. So `examples/kitchen.py` sets Fastener
  models off before all but the units on the return (`LATE`), made after the wall corner.
  Fasteners everywhere cost the kitchen about 1.2 s on its slowest run (7.4 to 8.5 s).
- `plinth_type` (Woodwork settings and Edit; `fittings::plinth_type`, `board` when absent, so older cabinets keep theirs):
  `board` is `<Name> Plinth` (the corner's two, or the diagonal's turned one), joined to the
  sides by the carcass's joinery on a box cabinet (#402), `plinth_setback`
  back from the front: the field (shown for board or notch, 50 mm when absent: `KICK_RECESS`)
  is the parameter `<Prefix>_plinth_setback` while a board or notch uses it, kept once made
  (`Kit::has`, as the reveal), in Edit and matched (a selected cabinet without it leaves the
  dialog's: `Kit::size`). `notch` cuts
  `<Name> <Side> notch` (`plinth_setback` deep, plinth high) out of each side's (a corner's two
  ends') front bottom corner, no board; the cut list finds the notched sides by those feature
  names (`cutlist::notched`, passed in as `_notched`) and gives them a line of their own with
  `note`, at their bounding box (layouts and DXF too: the notch is not drawn); the drawing's
  board list marks them `(notched)` (`lib.rs` puts the list in `measure` as `notched`). `legs` puts the
  sides (a corner's ends and backs) on the plinth and makes `<Name> Leg <n>` bodies
  (`fittings::leg`, 40 mm cylinders, not in `Kit`'s bodies, so no material): four, six over
  900 mm wide, fixed when built; a corner gets one under each footprint corner (six on the L,
  five diagonal). Legs are not boards (`fittings::is_leg`: the cut list skips them and counts
  them as hardware, and `cutlist::turned` leaves them out, so no `model.mesh` for one); `select::named` takes the floor from them, so a cabinet placed beside one
  on legs stands on the floor, and a drawing's views take them in (its height dimension is the
  carcass's). The drawing's dimensions are on the sides' top front corners and Side L's rear
  bottom one, as a notched side has no front bottom corner. One long plinth board across a run
  is not made (PLAN.md). `casters` (box and corner cabinets; `fittings::plinth_type` refuses a plinth over 0
  and under `CASTER_MIN` 50 mm, 0 is no plinth; `fittings::foot` places a leg or a caster) stands the sides on the plinth as legs
  do and makes `<Name> Caster <n>` (`fittings::caster`: an 80 mm plate box under the bottom, a 20 mm
  post and a wheel of `min(75 mm, plinth - 2 mm)` on the floor joined, one body, plinth high) at the legs' places by the same loop, but 50 mm in
  from the inside of the sides, so the plate's four 4 mm pilot holes (`<Name> Bottom caster <n>`,
  one cut and a 2 x 2 pattern, 60 mm apart, `min(10 mm, t/2 - 1 mm)` deep from below, clear of a
  back groove) land in the bottom panel. Five commands a caster. `fittings::is_foot` (leg or
  caster) is what the cut list, `cutlist::turned`, `select::named` and the drawing use; the
  hardware line is "Caster, locking". An end panel beside a cabinet on casters starts at the
  plinth (it rolls), read from the remembered `plinth_type`. A corner cabinet's casters stand
  at its legs' places, `t + 50 mm` in from the ends and backs; split, the two at the return's
  end screw into `Bottom return` (`<Name> Bottom return caster <n>`). The post is joined before
  the wheel, which on its own would not touch the plate (a timeline warning).
- `wall_mount` (box and corner cabinets and Edit; `fittings::wall_mount`, `mount_sizes`, `steel_rail`, `mount_board`, shared): `cleat` makes `<Name> Cleat` and
  `<Name> Wall cleat` (a body in the cabinet's component, so it moves and is rebuilt with it),
  bevelled by `solid.chamfer` on a box edge picked by index, sizes the parameters
  `<Prefix>_cleat_height` and `_cleat_thickness`; `rail` makes `<Name> Hanging rail` (panel
  thickness, 90 mm fixed). Either sits under the top, flush with the sides' rear, and the back
  groove moves forward by its thickness (an overlaid back is refused). `steel` is only hardware:
  the parameter `<Prefix>_wall_rail` (the width, 0 after an Edit takes it away) gives the cut
  list a rail bought to length and two hangers; no hanger models yet. The cut list gives
  the cleats as square boards (the bevel is sawn after).
  A corner cabinet gets them along both walls (`Cleat`, `Cleat return`, and the same for the
  wall cleats and rails; the return's bevel edges are the box's +x or -x ones, 11 and 0 or 7
  and 2): the backs stand the mount's thickness off the walls between bottom and top (`ech`
  high), bottom and top reach the walls (`w0` 0), the shelves and pin rows stop at the backs.
  Steel gives it `_wall_rail` and `_wall_rail_return` (`edit::SIZES` has both); the cut list reads
  either.

## Rules moved from CLAUDE.md: hinges, links, remembered values

- **A hinge follows the parameters.** `Kit::hinge` makes the hinge line twice, as a
  construction axis (`construct.axis.two_planes`): once in the door's component and once in
  what it hangs on, and `joint.create` mates the two axes. Both follow a resize, which a
  joint at a point (`joint.as_built`) did not: the door then swung about where the hinge
  used to be. The two planes are given outright in the command (`{plane: {origin, normal}}`
  with expressions), not made as features: plane features showed across every door, and
  inline planes need no hiding (a run's `browser.visibility` is kept since 0.51.2, but that
  would be a command a plane more). Such a plane is read in world coordinates when made and in the component's own
  afterwards, so a turned part (the diagonal door) gets its line before it is turned
  (`Kit::hinge_line`) and its turn as the joint's `angle`. The order of the two planes is
  the way the axis points, so the way the door opens. The axes sit in the cabinet's history
  folder. Four commands a hinge more than before. `solidcraft-cli snapshot` does not draw
  construction planes or axes, so a render does not show whether a design is cluttered.
- **A placed cabinet is held to its neighbour**, by a joint `<Name> link` from the cabinet
  it was placed against (side a) to the new one (side b), made by `link` in `lib.rs`.
  Beside it, the joint mates two **seats**: every cabinet has an upright construction axis
  at each back corner (`Kit::seat`, `<Name> seat L` and `seat R`; a corner cabinet has one
  at the end of its back leg and one at the end of its return, `seat L return`, where the
  wall is beside it and the placed cabinet stands a quarter turned, the joint's `angle`).
  The joint is a revolute between the two axes with limits 0 to 0: the app has no rigid
  joint between axes. Both axes follow their cabinet's parameters, so the two corners at
  the wall stay together whichever cabinet changes width, depth or return: sides against
  each other and backs flush. A seat is made while the cabinet is built, as a hinge line is,
  before it is moved. On top, or against a cabinet made before 0.1.8 (no seats), the joint
  is the older rigid one with the distance between the middles as its `offset`, an
  expression such as `A_height` (`select::Cabinet::toward`); that follows one way only.
  Both sides are then frames in world coordinates with `flip: true`. A held cabinet is
  not grounded: it is fixed through the chain to the first cabinet of the run, which is.
  The link is noted on the component (`link: {to, place}` beside the remembered values).
  Edit deletes the component and its joints with it, so it makes the cabinet's own link
  again and those of the cabinets that hang on it (`edit::links`, from `joint.list`).
  A cabinet with any link cannot be moved (`occurrence.move` answers `reverted: true`, and
  nothing fails), so `inside` (Panel) suppresses all its links while the cabinet is on the origin.
- **A cabinet remembers how it was made.** `make` in `lib.rs` stores the entry and the dialog
  values on the cabinet's component (`edit::remember`, metadata key
  `io.github.tomasdjo.woodwork`; the Joinery function of 0.2.0 and before added `joinery`, its
  kind, there: `edit::merge` turns it into the same `joints` at build). Edit reads them, takes the
  sizes from the design's parameters instead, applies the filled-in fields, deletes the
  component and builds it again: same name, same parameters (`Kit` gets them as `_existing`
  and only changes one whose value the edit changed, so links survive), same placement
  (`component.list`'s transform, transposed for `occurrence.move`'s `to_matrix`), the boards'
  own materials, and the joinery made again. A new dialog field must survive this round
  trip; a field Edit should offer goes into `edit::merge` and the `edit` schema, where an
  empty number or `keep` means unchanged.
- **A rebuild says what it would lose (#297).** Edit and Apply settings delete the cabinet's
  component and build it again, so anything in it Woodwork did not make used to go silently.
  `lost` in `lib.rs` reads the cabinet's **own** component (`component.list`: its features,
  sketches, axes and bodies; the timeline's order from `document.inspect {timeline: "summary"}`)
  and subtracts the names in the commands of `build(entry, params)` — the same builder the
  rebuild runs, computed without changing the design. `edit::lost` is then a plain difference:
  what Woodwork made carries the cabinet's own name (`A Side L`, `A End panel L`, `A Side R
  connector bolt 1 to B Side L`, `A Door hinge cup 1`) and is left out by the prefix, because the
  counts rename its parts (`A Door`, `A Door L`/`A Door R`, `A Side R hinge plate 2.1`): the
  issue's own example, Doors 2 to 1, would otherwise list Woodwork's own hinges. There is no
  rule over a part of a name, because one cannot tell Woodwork's from a user's (a body named
  `Spare axis` would be dropped without a word). The price is that a stale feature an older
  release made under the cabinet's name is not listed either, and a feature the user adds inside
  a door's or drawer's own component is not read. The frame screws, the end panels and fillers,
  the connector bolts (#299 replays them) and the hardware models are all under that prefix. A
  worktop's tool station is not: it cuts `<worktop> tool opening in <cabinet>` into the cabinet's
  top, and a rebuild makes the top whole, so the opening is listed; running Worktop again cuts it
  again. Before the check, Edit restores the height of a cabinet that has left its base
  (`base::fitted`), and `settle` reads its line again: the check builds the cabinet the rebuild
  will, and Edit's rebuild uses the values the check built (Apply settings settles each cabinet
  again as it builds it, for a line on a cabinet built earlier in the run). The check lists, it
  does not validate: a builder that refuses the settled values is refused by `rebuild` itself
  (which builds before it deletes the component). The tick box `rebuild_anyway`
  is per run (`edit::remember` drops it, `merge` skips it like `selection`, `edit::EDIT_ONLY`
  hides it for New, on Cabinet and on Apply settings after Build again); without it the run
  returns the refusal naming the features then the bodies, before anything is changed, and with
  it the reply's `lost` and message say what was dropped. The cabinets a base made again at the
  end of Apply settings rebuilds are checked too: the base entry plans its rebuilds first (those
  on it with a plinth to drop or a height to fit, `base::fitted`), checks each of them with the
  same `lost`, and refuses before it rebuilds any of them, naming the ones that would lose
  something. The tick is the Apply settings run's (`rebuild_anyway`, passed on in the base's
  parameters), so a ticked run rebuilds them and the base's reply says in its `lost` what they
  dropped, which the Apply settings reply takes over; a base run on its own has no tick, so it
  refuses and says to move the things out of the cabinets first or to run Apply settings with
  Rebuild anyway.
- **What other entries made on it is one list, `extras`** (`edit::extras`, beside the
  remembered values): `{"entry": <entry>, "params": {...}}` each. Only entries go in it: an end
  panel or filler (`panel`, one per side) and the connector bolts the Connector bolts entry
  drilled (`bolts`, the cabinets it bolted in name order, written on every one of them). `rebuild`
  replays them through `replay`: a panel while its board is still there, before the cabinet is
  placed; the bolts at the end, in the world, skipping the cuts the timeline already has. A
  bolt's holes go at a quarter and three quarters of where the sides touch now, while the
  cabinets that were bolted keep theirs where they were drilled: those holes are read from the
  other cabinet's board (`model.faces`) and compared with the pattern along the boards
  (`meets_their_holes`), so a neighbour that moved takes its holes with it, and a cabinet
  whose size was changed before the Edit (in Parameters) is caught as well: its holes are
  where they were drilled, and the pattern of the overlap now would miss them. A pattern that
  no longer meets those holes is not cut: the entry leaves the list with the reason, and so is
  one whose holes cannot be located (the neighbour was turned since: a box only moves as a
  whole while it is square to the axes), which says `bolts with <name>: the old holes cannot
  be located`. Only the rebuilt cabinet's own pairs count: a pattern between the others does
  not keep its entry. A bolts entry whose cabinets are gone, or none of which touches the
  rebuilt cabinet any more, leaves the list too, and the reply says so under `extras_dropped`
  (an Edit still builds); a side too thin for a counterbored bolt is such a reason (from
  `base::bolts`). A cabinet made before the list holds `panels` instead: `edit::extras`
  reads it as `panel` extras and the next panel, bolts or rebuild writes `extras`. The tool
  station cut and the frame screws stay out: Worktop and Base remake them.
