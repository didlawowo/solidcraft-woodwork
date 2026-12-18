"""Drawers, handle holes, and the joints doors and drawers move on."""
import subprocess

from helpers import *


def test_drawers(approval):
    # Drawers: 3 in a 600 x 720 cabinet. The boxes clear the sides by 12.7 mm and follow a resize.
    results = cli([plugin(approval, "cabinet", {"drawers": 3}),
                   {"command": "inspect.measure", "params": {}},
                   {"command": "parameters.change", "params": {"name": "Cabinet_width", "expression": "800 mm"}},
                   {"command": "inspect.measure", "params": {}}],
                  "--save", str(ROOT / "dist" / "drawers.sc"))
    box = {b["name"]: [round(v, 4) for v in b["bbox"]["min"] + b["bbox"]["max"]] for b in boards(results[1])}
    assert len(box) == 5 + 3 * 6, sorted(box)
    assert box["Cabinet Drawer 1 Left"][0] == -300 + 18 + 12.7, box["Cabinet Drawer 1 Left"]
    assert box["Cabinet Drawer 1 Right"][3] == 300 - 18 - 12.7, box["Cabinet Drawer 1 Right"]
    front = box["Cabinet Drawer 2 Front"]  # (720 - 4 gaps of 2) / 3 high
    assert round(front[5] - front[2], 3) == round(712 / 3, 3), front
    assert box["Cabinet Drawer 1 Bottom"][4] <= 280 - 12 - 6, box["Cabinet Drawer 1 Bottom"]  # clear of the back
    # the lowest box clears the cabinet's bottom and the highest its top, by 10 mm
    assert box["Cabinet Drawer 1 Left"][2] == box["Cabinet Bottom"][5] + 10, box["Cabinet Drawer 1 Left"]
    assert box["Cabinet Drawer 3 Left"][5] == box["Cabinet Top"][2] - 10, box["Cabinet Drawer 3 Left"]
    box = {b["name"]: [round(v, 4) for v in b["bbox"]["min"] + b["bbox"]["max"]] for b in results[3]["bodies"]}
    assert box["Cabinet Drawer 1 Right"][3] == 400 - 18 - 12.7, box["Cabinet Drawer 1 Right"]


def test_drawers_with_doors_and_a_graduated_stack(approval):
    # A 150 mm drawer over two doors, in 870 on a 150 plinth: the doors from 152 to 716, the front
    # from 718 to 868, and a rail centred behind the reveal between them (717), where both lap it.
    # The shelf is below the rail. The drawer slides out and a door turns.
    made = plugin(approval, "cabinet", {"drawers": 1, "doors": 2, "height": 870, "plinth": 150,
                                        "shelf_pins": True, "handles": "knob"})
    results = cli([made, MEASURE, drive("Cabinet Drawer 1 slide", 300), drive("Cabinet Door L hinge", 90), MEASURE],
                  "--save", str(ROOT / "dist" / "drawer-over-doors.sc"))
    box = boxes(results[1])
    assert box["Cabinet Door L"][2:6:3] == [152, 716] and box["Cabinet Door R"][2:6:3] == [152, 716], box["Cabinet Door L"]
    assert box["Cabinet Drawer 1 Front"][2:6:3] == [718, 868], box["Cabinet Drawer 1 Front"]
    assert box["Cabinet Rail"] == [-282, -280, 708, 282, 262, 726], box["Cabinet Rail"]
    assert box["Cabinet Shelf 1"][5] < 708 and box["Cabinet Drawer 1 Bottom"][2] > 726, (box["Cabinet Shelf 1"], box["Cabinet Drawer 1 Bottom"])
    assert box["Cabinet Drawer 1 Left"][5] < box["Cabinet Top"][2], box["Cabinet Drawer 1 Left"]
    assert cylinders(results[1], "Cabinet Door L") == 3, cylinders(results[1], "Cabinet Door L")  # 2 cups, a knob
    moved = boxes(results[4])
    assert moved["Cabinet Drawer 1 Front"][1] == -300 - 300 and moved["Cabinet Rail"] == box["Cabinet Rail"], moved["Cabinet Drawer 1 Front"]
    assert moved["Cabinet Door L"] == [-298, -597, 152, -280, -300, 716], moved["Cabinet Door L"]
    # Doors over drawers: two 140 mm fronts from the plinth (152 to 292, 294 to 434), the rail
    # behind the reveal at 435, the door from 436 to 868 with the shelf over the rail.
    made = plugin(approval, "cabinet", {"drawers": 2, "doors": 1, "drawers_at": "bottom", "height": 870,
                                        "plinth": 150, "drawer_height": 140, "shelf_pins": True})
    results = cli([made, MEASURE, drive("Cabinet Drawer 2 slide", 300), MEASURE])
    box = boxes(results[1])
    assert [box[f"Cabinet Drawer {n} Front"][2:6:3] for n in (1, 2)] == [[152, 292], [294, 434]], box["Cabinet Drawer 2 Front"]
    assert box["Cabinet Door"][2:6:3] == [436, 868] and box["Cabinet Rail"][2:6:3] == [426, 444], (box["Cabinet Door"], box["Cabinet Rail"])
    assert box["Cabinet Shelf 1"][2] > 444 and box["Cabinet Drawer 2 Left"][5] < 426, (box["Cabinet Shelf 1"], box["Cabinet Drawer 2 Left"])
    assert boxes(results[3])["Cabinet Drawer 2 Front"][1] == -600, boxes(results[3])["Cabinet Drawer 2 Front"]
    # Inset: the door from 20 to 548 and the 150 front from 550 to 700 inside the opening, the
    # rail behind them, the drawer box clear of it.
    box = boxes(cli([plugin(approval, "cabinet", {"fronts": "inset", "drawers": 1, "doors": 1}), MEASURE])[1])
    front = box["Cabinet Drawer 1 Front"]
    assert box["Cabinet Door"][2:6:3] == [20, 548] and front[1] == -280 and front[2:6:3] == [550, 700], front
    assert box["Cabinet Rail"] == [-282, -262, 540, 282, 262, 558], box["Cabinet Rail"]
    assert box["Cabinet Drawer 1 Bottom"][2] > 558, box["Cabinet Drawer 1 Bottom"]
    # Graduated: the top front 140 mm, the two below share the rest of 720: 286 each; inset
    # the rest of the 684 opening: 268 each.
    for fronts, rest, top in (("overlay", 286, 718), ("inset", 268, 700)):
        box = boxes(cli([plugin(approval, "cabinet", {"drawers": 3, "drawer_height": 140, "fronts": fronts}), MEASURE])[1])
        heights = [round(box[f"Cabinet Drawer {n} Front"][5] - box[f"Cabinet Drawer {n} Front"][2], 3) for n in (1, 2, 3)]
        assert heights == [rest, rest, 140] and box["Cabinet Drawer 3 Front"][5] == top, (fronts, heights, box["Cabinet Drawer 3 Front"])
    assert box["Cabinet Drawer 3 Left"][5] - box["Cabinet Drawer 3 Left"][2] == 140 - 2 * 8, box["Cabinet Drawer 3 Left"]


def test_handles(approval):
    # Handles: a pull is two holes through each front, next to a door's two hinge cups.
    results = cli([plugin(approval, "cabinet", {"name": "H", "doors": 2, "plinth": 100, "handles": "pull"}),
                   plugin(approval, "cabinet", {"name": "K", "drawers": 2, "handles": "knob"}),
                   {"command": "inspect.measure", "params": {}}],
                  "--save", str(ROOT / "dist" / "handles.sc"))
    assert cylinders(results[2], "H Door L") == 4 and cylinders(results[2], "K Drawer 2 Front") == 1


def test_handle_position(approval):
    # The door stands from z = 2 to 718. A pull's two holes are 128 mm apart, its middle 164 mm
    # from the end; a knob is 100 mm from it.
    for at, pull in (("top", [490, 618]), ("middle", [296, 424]), ("bottom", [102, 230]), ("auto", [490, 618])):
        results = cli([plugin(approval, "cabinet", {"doors": 1, "handles": "pull", "handle_position": at}),
                       faces("Cabinet Door")])
        assert handle_heights(results[1]) == pull, (at, handle_heights(results[1]))
    # Both corner shapes, with a knob: on the L it is on the door that folds.
    for shape, door in (("L-shaped", "Cabinet Door return"), ("diagonal", "Cabinet Door")):
        for at, knob in (("top", [618]), ("middle", [360]), ("bottom", [102])):
            results = cli([plugin(approval, "corner", {"shape": shape, "doors": "hinged right", "handles": "knob",
                                                       "handle_position": at}),
                           faces(door)])
            assert handle_heights(results[1]) == knob, (shape, at, handle_heights(results[1]))


def test_joints(approval):
    # Joints: doors swing out on their hinges and a drawer slides out, in an inch design to
    # check the joint's point is not read in inches. The cabinet still moves as one piece.
    results = cli([{"command": "document.units", "params": {"units": "in"}},
                   plugin(approval, "cabinet", {"name": "D", "doors": 2}),
                   plugin(approval, "cabinet", {"name": "E", "drawers": 2}),
                   drive("D Door L hinge", 90), drive("D Door R hinge", 200), drive("E Drawer 1 slide", 300),
                   {"command": "occurrence.ground", "params": {"occurrence": "D:1", "grounded": False}},
                   {"command": "occurrence.move", "params": {"occurrence": "D:1", "translate": [0, 0, 1000]}},
                   {"command": "inspect.measure", "params": {}},
                   plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "joints.sc"))
    # the cut list measures the doors as boards, however far they stand open
    # (716 x 297 x 18 mm, listed in inches in this inch design)
    assert '2,28 3/16,11 11/16,23/32,"Birch plywood",yes,L2 W2,"D Door L, D Door R"' in results[9]["result"]["csv"], results[9]["result"]["csv"]
    box = {b["name"]: [round(v, 3) for v in b["bbox"]["min"] + b["bbox"]["max"]] for b in results[8]["bodies"]}
    # left door: turned 90 degrees about its front left edge (x -298, y -300), now along -Y and
    # still inside the cabinet's width, clear of a door on the next cabinet
    assert box["D Door L"] == [-298, -597, 1002, -280, -300, 1718], box["D Door L"]
    # right door: stopped by its limit at 110 degrees
    assert box["D Door R"][1] < -300 - 297 * 0.9 and box["D Door R"][3] > 298, box["D Door R"]
    assert box["E Drawer 1 Front"][1] == -300 - 300, box["E Drawer 1 Front"]
    assert box["E Drawer 2 Front"][1] == -300, box["E Drawer 2 Front"]


def test_the_first_door_hinges_on_the_side_that_is_asked(approval):
    # One door, 600 wide. Hinged left it swings out about x = -298, hinged right about x = 298,
    # with its handle hole at the other edge. Edit turns it round. Of three doors the end ones
    # hinge on the sides whatever is asked (#157), the middle one on the side asked,
    # and a pair opens from the middle whatever is asked.
    def door(params, name="Cabinet Door", joint="Cabinet Door hinge", then=()):
        made = [plugin(approval, "cabinet", {"handles": "knob", **params}), *then]
        hole = [f["centroid"][0] for f in cli([*made, faces(name)])[-1]["faces"]
                if abs((f.get("cylinder") or {}).get("radius", 0) - 2.5) < 0.01][0]
        box = boxes(cli([*made, drive(joint, 90), MEASURE])[-1])[name]
        return box[0], box[3], round(hole, 3)
    assert door({"doors": 1}) == (-298, -280, 248), door({"doors": 1})
    assert door({"doors": 1, "door_hinge": "right"}) == (280, 298, -248), door({"doors": 1, "door_hinge": "right"})
    turned = door({"doors": 1}, then=[select("Cabinet Top"), plugin(approval, "edit", {"doors": 1, "door_hinge": "right"})])
    assert turned == (280, 298, -248), turned
    three = {"width": 900, "dividers": 2, "doors": 3, "door_hinge": "right"}
    opened = [door(three, f"Cabinet Door {n}", f"Cabinet Door {n} hinge") for n in (1, 2, 3)]
    # each opened door stands at its hinge edge: Side L, the second's right (asked), Side R
    assert (opened[0][0], opened[1][1], opened[2][1]) == (-448, 148.667, 448), opened
    pair = {"doors": 2, "door_hinge": "right"}
    assert door(pair, "Cabinet Door L", "Cabinet Door L hinge")[0] == -298, "a pair opens from the middle"


def test_a_bifold_handle_is_at_the_free_end(approval):
    # The second door of a corner cabinet's pair hangs on the first at the fold. Its handle is
    # 50 mm from its other end, the free one, not beside the fold: in both corners, hinged at either end.
    for corner in ("left", "right"):
        for doors in ("hinged left", "hinged right"):
            params = {"corner": corner, "doors": doors, "handles": "knob"}
            box = boxes(cli([plugin(approval, "corner", params), MEASURE])[1])
            first, second = "Cabinet Door", "Cabinet Door return"
            for name, other, axis in ((first, second, 0), (second, first, 1)):
                holes = [f["centroid"] for f in cli([plugin(approval, "corner", params), faces(name)])[1]["faces"]
                         if abs((f.get("cylinder") or {}).get("radius", 0) - 2.5) < 0.01]
                if not holes:
                    continue  # the door that is hinged on the cabinet
                lo, hi = box[name][axis], box[name][axis + 3]
                middle = (box[other][axis] + box[other][axis + 3]) / 2
                free = lo if abs(lo - middle) > abs(hi - middle) else hi  # the end away from the other door
                assert round(abs(holes[0][axis] - free), 3) == 50, (params, name, holes[0], box[name])
                break
            else:
                raise AssertionError(("no handle", params))


def test_a_diagonal_door_is_made_closed_and_opens_outwards(approval):
    # The diagonal door stands at 45 degrees. Whichever end it is hinged at, in either corner,
    # it is made closed across the front, that is where its joint is at 0, and at 90 it has
    # swung out of the cabinet, away from its middle.
    for corner in ("left", "right"):
        closed = {}
        for doors in ("hinged left", "hinged right"):
            made = plugin(approval, "corner", {"shape": "diagonal", "corner": corner, "doors": doors})
            door = lambda *steps: boxes(cli([made, *steps, MEASURE])[-1])["Cabinet Door"]
            away = lambda box: ((box[0] + box[3]) ** 2 + (box[1] + box[4]) ** 2) ** 0.5 / 2
            closed[doors] = door()
            assert door(drive("Cabinet Door hinge", 0)) == closed[doors], (corner, doors, closed[doors])
            opened = door(drive("Cabinet Door hinge", 90))
            assert away(opened) > away(closed[doors]) + 200, (corner, doors, opened, closed[doors])
        assert closed["hinged left"] == closed["hinged right"], (corner, closed)


def test_a_drawer_handle_follows_its_position(approval):
    # Top, middle and bottom move a drawer front's handle holes too: 40 mm from the front's
    # edge, or its middle, which auto also is. Two drawers in 720: the lower front is 2 to 359.
    wanted = {"auto": 180.5, "middle": 180.5, "top": 359 - 40, "bottom": 2 + 40}
    for at, height in wanted.items():
        for handles, holes in (("knob", 1), ("pull", 2)):
            results = cli([plugin(approval, "cabinet", {"drawers": 2, "handles": handles, "handle_position": at}),
                           faces("Cabinet Drawer 1 Front")])
            assert handle_heights(results[1]) == [height] * holes, (at, handles, handle_heights(results[1]))


def test_hinges_follow_a_resize(approval):
    # A cabinet made small and then widened and deepened opens its doors exactly as one made
    # at that size does: the hinge is on the door's edge, not at a point from when it was made.
    change = lambda name, to: {"command": "parameters.change", "params": {"name": name, "expression": to}}
    cases = [("cabinet", {"doors": 2}, {"width": 600, "depth": 560}, {"width": 900, "depth": 400},
              {"Cabinet Door L hinge": 90, "Cabinet Door R hinge": 60}),
             ("corner", {"doors": "hinged right"}, {"width": 900, "return": 900}, {"width": 1100, "return": 1000},
              {"Cabinet Door hinge": 70, "Cabinet Door return fold": 80}),
             ("corner", {"doors": "hinged right", "corner": "right"}, {"width": 900, "return": 900}, {"width": 1100, "return": 1000},
              {"Cabinet Door return hinge": 70, "Cabinet Door fold": 80}),
             ("corner", {"shape": "diagonal", "doors": "hinged left"}, {"width": 900, "depth": 560}, {"width": 900, "depth": 400},
              {"Cabinet Door hinge": 60})]
    for entry, params, small, large, joints in cases:
        drives = [drive(joint, value) for joint, value in joints.items()]
        resized = cli([plugin(approval, entry, {**params, **small}),
                       *[change(f"Cabinet_{key}", f"{value} mm") for key, value in large.items()], *drives, MEASURE])[-1]
        made = cli([plugin(approval, entry, {**params, **large}), *drives, MEASURE])[-1]
        doors = lambda measure: {name: box for name, box in boxes(measure).items() if " Door" in name}
        assert doors(resized) == doors(made) and doors(made), (entry, params, doors(resized), doors(made))


def test_labels(approval):
    # Each flat board gets its name on it, as a sketch that survives a resize; the drawer
    # boxes' thin boards and a cabinet made without the field get none.
    inspect = {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}
    change = {"command": "parameters.change", "params": {"changes": {"Cabinet_width": "900 mm", "Cabinet_depth": "400 mm"}}}
    for entry, params, wanted in (("cabinet", {"doors": 2, "plinth": 100}, 9), ("corner", {"doors": "hinged right"}, 9),
                                  ("corner", {"shape": "diagonal", "doors": "hinged left", "plinth": 100}, 9)):
        results = cli([plugin(approval, entry, {**params, "labels": True}), MEASURE, change, inspect, plugin(approval, "cutlist")])
        sketches = {s["name"]: s["status"] for s in results[3]["sketches"]}
        bodies = [b["name"] for b in boards(results[1])]
        assert sorted(sketches) == sorted(f"{body} label" for body in bodies), (entry, sorted(sketches), bodies)
        assert set(sketches.values()) == {"solved"} and len(sketches) == wanted, (entry, sketches)
        assert results[4]["result"]["boards"] == len(bodies)  # the cut list counts boards, not labels
    results = cli([plugin(approval, "cabinet", {"doors": 2}), inspect])
    assert results[1]["sketches"] == [], results[1]["sketches"]


def overlap(a, b):
    """Whether two boxes share any volume."""
    return all(a[i] < b[i + 3] - 1e-6 and b[i] < a[i + 3] - 1e-6 for i in range(3))


def test_inset_doors_sit_in_the_opening_and_open_clear_of_the_sides(approval):
    # Two inset doors with a 3 mm reveal in 600 x 720: the opening is 564 x 684 between the
    # panels, so each door is (564 - 3 x 3) / 2 = 277.5 wide and 684 - 6 = 678 high, its front
    # face on the carcass front (y = -280). Open at 90 degrees, each stands in front of the
    # carcass, clear of its side. The cut list measures the doors at that size.
    made = plugin(approval, "cabinet", {"fronts": "inset", "reveal": 3, "doors": 2, "handles": "knob"})
    results = cli([made, MEASURE, drive("Cabinet Door L hinge", 90), drive("Cabinet Door R hinge", 90), MEASURE,
                   plugin(approval, "cutlist")], "--save", str(ROOT / "dist" / "inset-doors.sc"))
    box = boxes(results[1])
    assert box["Cabinet Door L"] == [-279, -280, 21, -1.5, -262, 699], box["Cabinet Door L"]
    assert box["Cabinet Door R"] == [1.5, -280, 21, 279, -262, 699], box["Cabinet Door R"]
    assert box["Cabinet Shelf 1"][1] == -262 and box["Cabinet Side L"][1] == -280, box["Cabinet Shelf 1"]
    assert cylinders(results[1], "Cabinet Door L") == 3, cylinders(results[1], "Cabinet Door L")  # 2 cups, a knob
    opened = boxes(results[4])
    assert opened["Cabinet Door L"] == [-279, -557.5, 21, -261, -280, 699], opened["Cabinet Door L"]
    assert opened["Cabinet Door R"] == [261, -557.5, 21, 279, -280, 699], opened["Cabinet Door R"]
    for door, side in (("Cabinet Door L", "Cabinet Side L"), ("Cabinet Door R", "Cabinet Side R")):
        assert not overlap(opened[door], opened[side]), (opened[door], opened[side])
    assert '2,678,277.5,18,"Birch plywood",yes,L2 W2,"Cabinet Door L, Cabinet Door R"' in results[5]["result"]["csv"], results[5]["result"]["csv"]


def test_inset_drawers_and_doors_per_compartment(approval):
    # Two drawers in 870 on a 150 plinth: the opening is 684 high between the bottom (top face
    # at 168) and the top panel, so each front is (684 - 3 x 2) / 2 = 339, from 170 to 509 and
    # from 511 to 850. The box sits behind the front and slides out with it.
    made = plugin(approval, "cabinet", {"fronts": "inset", "drawers": 2, "height": 870, "plinth": 150,
                                        "handles": "knob"})
    results = cli([made, MEASURE, drive("Cabinet Drawer 1 slide", 300), MEASURE],
                  "--save", str(ROOT / "dist" / "inset-drawer.sc"))
    box = boxes(results[1])
    assert box["Cabinet Drawer 1 Front"] == [-280, -280, 170, 280, -262, 509], box["Cabinet Drawer 1 Front"]
    assert box["Cabinet Drawer 2 Front"][2:6:3] == [511, 850], box["Cabinet Drawer 2 Front"]
    assert box["Cabinet Drawer 1 Left"][1] == -262 and box["Cabinet Drawer 1 Left"][2] == 178, box["Cabinet Drawer 1 Left"]
    assert boxes(results[3])["Cabinet Drawer 1 Front"][1] == -580, boxes(results[3])["Cabinet Drawer 1 Front"]
    # Three compartments in 900: each door fills its own, 276 - 4 wide, the dividers behind them.
    box = boxes(cli([plugin(approval, "cabinet", {"fronts": "inset", "width": 900, "dividers": 2, "doors": 3}), MEASURE])[1])
    assert [box[f"Cabinet Door {n}"][0:4:3] for n in (1, 2, 3)] == [[-430, -158], [-136, 136], [158, 430]], box
    assert box["Cabinet Divider 1"][0:2] == [-156, -262], box["Cabinet Divider 1"]


def test_overlay_fronts_with_a_reveal(approval):
    # Overlay doors with a 3 mm reveal: 3 mm in from the outside and between them, 3 mm proud.
    box = boxes(cli([plugin(approval, "cabinet", {"reveal": 3, "doors": 2}), MEASURE])[1])
    assert box["Cabinet Door L"] == [-297, -301, 3, -1.5, -283, 717], box["Cabinet Door L"]


def test_the_lowest_drawer_front_height(approval):
    # 0 is Auto, else 100 mm or more: 102 mm with 18 mm boards, the room for a box. The lowest
    # builds, one below is refused (the message, naming the minimum, is a unit test's).
    results = cli([plugin(approval, "cabinet", {"drawers": 3, "drawer_height": 102}), MEASURE])
    heights = [round(b[5] - b[2], 3) for name, b in boxes(results[1]).items() if name.endswith("Front")]
    assert 102 in heights, heights
    try:
        cli([plugin(approval, "cabinet", {"drawers": 3, "drawer_height": 101})])
    except subprocess.CalledProcessError:
        return
    raise AssertionError("a drawer front under the minimum went through")


def test_drawer_box_and_bottom_thickness(approval):
    # Woodwork settings' drawer box boards and bottoms: 15 and 9 mm instead of 12 and 6. The
    # box keeps its outside; its front, back and bottom fit between the thicker sides.
    results = cli([plugin(approval, "cabinet", {"drawers": 1, "drawer_thickness": 15, "drawer_bottom": 9}), MEASURE])
    box = boxes(results[1])
    size = lambda name, axis: round(box[f"Cabinet Drawer 1 {name}"][axis + 3] - box[f"Cabinet Drawer 1 {name}"][axis], 3)
    assert (size("Left", 0), size("Right", 0), size("Box back", 1), size("Bottom", 2)) == (15, 15, 15, 9), box
    assert box["Cabinet Drawer 1 Left"][0] == -300 + 18 + 12.7, box["Cabinet Drawer 1 Left"]
    # (and 6 mm into a groove in each side, #247)
    assert size("Bottom", 0) == 600 - 2 * 18 - 2 * 12.7 - 2 * 15 + 2 * 6, box["Cabinet Drawer 1 Bottom"]


def test_drawer_side_and_back_height(approval):
    # Woodwork settings' drawer side and back heights (#221): sides 100 mm, the back 80, both on
    # the box's bottom edge; the box front stays full height. Raised past the box in Parameters,
    # the sides stop at the box's height, and an unrelated Edit of that cabinet still builds.
    results = cli([plugin(approval, "cabinet", {"drawers": 2, "drawer_side_height": 100, "drawer_back_height": 80}), MEASURE,
                   {"command": "parameters.change", "params": {"name": "Cabinet_drawer_side_height", "expression": "900 mm"}}, MEASURE,
                   select("Cabinet Side L"), plugin(approval, "edit", {"drawers": 2, "handles": "knob"}), MEASURE])
    box = boxes(results[1])
    high = lambda name, b=box: round(b[f"Cabinet Drawer 1 {name}"][5] - b[f"Cabinet Drawer 1 {name}"][2], 3)
    assert (high("Left"), high("Right"), high("Box back")) == (100, 100, 80), box
    assert box["Cabinet Drawer 1 Left"][2] == box["Cabinet Drawer 1 Box front"][2]
    assert high("Box front") > 100, box["Cabinet Drawer 1 Box front"]
    raised = boxes(results[3])
    assert high("Left", raised) == high("Box front", raised), raised["Cabinet Drawer 1 Left"]
    edited = boxes(results[6])
    assert high("Left", edited) == high("Box front", edited), edited["Cabinet Drawer 1 Left"]


def test_wooden_runners(approval):
    # Slide type Wood: the bottom, 6 mm, is wider than the box and runs in a 6 mm deep groove in
    # each side with 1 mm of play; the drawer comes out two thirds of its box (544 mm deep: from a
    # reveal before the carcass to the back, against which it stops, #257).
    # No slide holes, models or hardware; the cut list notes the grooves. Beside a door with
    # inset fronts too.
    results = designed(approval, {"slide_type": "wood"}, [
        plugin(approval, "cabinet", {"drawers": 2}), {"command": "joint.list", "params": {}}, MEASURE,
        drive("Cabinet Drawer 1 slide", 600), MEASURE, plugin(approval, "cutlist"),
        plugin(approval, "cabinet", {"name": "B", "drawers": 1, "doors": 1, "fronts": "inset", "place": "origin"}),
        MEASURE])
    limits = {j["name"]: j["values"][0]["limits"] for j in results[1]["joints"]}
    assert limits["Cabinet Drawer 1 slide"] == [0, 363], limits
    shut, out = boxes(results[2]), boxes(results[4])
    assert abs(shut["Cabinet Drawer 1 Box back"][4] - shut["Cabinet Back"][1]) < 0.01, (shut["Cabinet Drawer 1 Box back"], shut["Cabinet Back"])
    bottom = shut["Cabinet Drawer 1 Bottom"]
    assert (round(bottom[0], 3), round(bottom[3], 3)) == (-300 + 13, 300 - 13), bottom
    assert shut["Cabinet Drawer 1 Left"][0] == -300 + 19 and shut["Cabinet Drawer 1 Left"][2] == bottom[5]
    assert abs(out["Cabinet Drawer 1 Front"][1] - (shut["Cabinet Drawer 1 Front"][1] - 363)) < 0.01
    # the false back (#258): between the box's sides, as high as them, its back face 120 mm
    # (False back, #290) from the box's back end; a board of the cut list
    stop, left, box = shut["Cabinet Drawer 1 False back"], shut["Cabinet Drawer 1 Left"], shut["Cabinet Drawer 1 Box front"]
    assert abs(stop[4] - (box[1] + 544 - 120)) < 0.01, (stop, box)
    assert round(stop[0], 3) == round(left[3], 3) and (stop[2], stop[5]) == (left[2], left[5]), (stop, left)
    assert "Cabinet Drawer 1 False back" in [n for p in results[5]["result"]["parts"] for n in p["parts"]]
    # each side loses two grooves of 6 x 8 mm, front to back
    side = volume(results[2], "Cabinet Side L")
    assert side < 720 * 560 * 18 - 2 * 6 * 8 * 500, side
    assert not [n for n in boxes(results[2], models=True) if n.startswith("HW slide")], "slide models"
    cutlist = results[5]["result"]
    assert not [h for h in cutlist["hardware"] if "slide" in h["item"].lower()], cutlist["hardware"]
    notes = [p.get("note", "") for p in cutlist["parts"] if "Cabinet Side L" in p["parts"]]
    assert notes and "grooved for the drawer runners" in notes[0], cutlist["parts"]
    b = boxes(results[7])
    assert b["B Drawer 1 Bottom"][3] - b["B Drawer 1 Bottom"][0] > b["B Drawer 1 Right"][3] - b["B Drawer 1 Left"][0], b


def test_drawer_inside_depth_is_in_front_of_the_false_back(approval):
    # #290: Size by drawer inside 672 x 672 on dado runners: the space from the front's inside
    # face to the false back's front face is 672 mm, whatever False back (Woodwork settings)
    # asks; 0 gives none, and the inside is then up to the box's back as before.
    for false_back in (120, 60, 0):
        results = designed(approval, {"slide_type": "wood", "false_back": false_back}, [
            plugin(approval, "cabinet", {"drawers": 1, "sizing": "drawer", "drawer_width": 672, "drawer_depth": 672}),
            MEASURE])
        b = boxes(results[1])
        front = b["Cabinet Drawer 1 Box front"]
        end = b["Cabinet Drawer 1 False back"][1] if false_back else b["Cabinet Drawer 1 Box back"][1]
        assert abs((end - front[4]) - 672) < 0.01, (false_back, end, front)
        if false_back:
            back = b["Cabinet Drawer 1 Box back"]
            assert abs((back[4] - b["Cabinet Drawer 1 False back"][4]) - false_back) < 0.01, b


def test_strip_runners(approval):
    # Slide type Strip runners: a 12 x 18 mm strip on each side under each drawer, the box
    # 12 + 1 mm clear of each side, its 6 mm bottom wider and resting on the strips' tops. No
    # grooves, slide holes, models or slides in the hardware; the strips are boards in the cut
    # list. The drawer comes out two thirds of its box (363 mm), which stops against the back (#257).
    results = designed(approval, {"slide_type": "strips"}, [
        plugin(approval, "cabinet", {"drawers": 2}), {"command": "joint.list", "params": {}}, MEASURE,
        plugin(approval, "cutlist"), {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}])
    limits = {j["name"]: j["values"][0]["limits"] for j in results[1]["joints"]}
    assert limits["Cabinet Drawer 1 slide"] == [0, 363], limits
    b = boxes(results[2])
    assert abs(b["Cabinet Drawer 1 Box back"][4] - b["Cabinet Back"][1]) < 0.01, (b["Cabinet Drawer 1 Box back"], b["Cabinet Back"])
    strip, bottom, left = b["Cabinet Side L strip 1"], b["Cabinet Drawer 1 Bottom"], b["Cabinet Drawer 1 Left"]
    assert (round(strip[0], 3), round(strip[3] - strip[0], 3), round(strip[5] - strip[2], 3)) == (-300 + 18, 12, 18), strip
    assert round(strip[5], 3) == round(bottom[2], 3), (strip, bottom)
    assert (round(bottom[0], 3), round(bottom[3], 3)) == (-300 + 19, 300 - 19), bottom
    assert round(left[2], 3) == round(bottom[5], 3), left
    assert round(b["Cabinet Side R strip 2"][3], 3) == 300 - 18, b["Cabinet Side R strip 2"]
    # #285: the box's sides stand at the cabinet's sides, a play off each, and reach up to
    # just under the strip above (the next drawer's strip is a kicker, so a drawer pulled out
    # does not tip); the top drawer's reach up to just under the top
    assert round(left[0], 3) == -300 + 18 + 1, left
    assert round(b["Cabinet Drawer 1 Right"][0], 3) == 300 - 18 - 1 - 12, b["Cabinet Drawer 1 Right"]
    assert round(left[5], 3) == round(b["Cabinet Side L strip 2"][2], 3) - 1, (left, b["Cabinet Side L strip 2"])
    assert round(b["Cabinet Drawer 2 Left"][5], 3) == 720 - 18 - 1, b["Cabinet Drawer 2 Left"]
    # #261: the strips stop 20 mm behind the front, so the face of the carcass stays clean
    # with an empty slot; the bottom still reaches in front of them, and the drawer travels
    assert round(strip[1], 3) == -280 + 20, strip
    assert round(bottom[1], 3) == -280 - 2, bottom
    assert round(bottom[1], 3) < strip[1], (bottom, strip)
    # the lowest strip stands on the carcass bottom, not in it; the box's top is as on slides
    assert strip[2] >= b["Cabinet Bottom"][5] - 0.01, (strip, b["Cabinet Bottom"])
    # no groove is cut in the sides
    assert not [f["name"] for f in results[4]["timeline"] if " runner " in f["name"]], "grooves"
    assert not [n for n in boxes(results[2], models=True) if n.startswith("HW slide")], "slide models"
    cutlist = results[3]["result"]
    assert not [h for h in cutlist["hardware"] if "slide" in h["item"].lower()], cutlist["hardware"]
    parts = [n for p in cutlist["parts"] for n in p["parts"]]
    assert "Cabinet Side L strip 1" in parts and "Cabinet Side R strip 2" in parts, parts
    # the strips' size from Woodwork settings: 15 x 22 mm; the box a play off each side (#285)
    other = designed(approval, {"slide_type": "strips", "strip_thickness": 15, "strip_height": 22}, [
        plugin(approval, "cabinet", {"drawers": 1}), MEASURE])
    b = boxes(other[1])
    strip = b["Cabinet Side L strip 1"]
    assert (round(strip[3] - strip[0], 3), round(strip[5] - strip[2], 3)) == (15, 22), strip
    assert round(b["Cabinet Drawer 1 Left"][0], 3) == -300 + 18 + 1, b["Cabinet Drawer 1 Left"]
    # #285: the top drawer has no strip above it, so its sides reach up to just under the top,
    # not as high as the drawers below it: with three drawers the top box stays under the top
    three = designed(approval, {"slide_type": "strips"}, [
        plugin(approval, "cabinet", {"drawers": 3}), MEASURE])
    b = boxes(three[1])
    assert round(b["Cabinet Drawer 3 Left"][5], 3) == 720 - 18 - 1, b["Cabinet Drawer 3 Left"]
    assert round(b["Cabinet Drawer 2 Left"][5], 3) < 720 - 18 - 1, b["Cabinet Drawer 2 Left"]
    # #444: a drawer pulled out clears the front above it: with overlay fronts each box ends
    # under its own front's top edge, where the strip above it starts
    for settings in ({"back": "none"}, {"fronts": "inset"}):
        issue = designed(approval, {"slide_type": "strips", "false_back": 0, **settings}, [
            plugin(approval, "cabinet", {"drawers": 4, "height": 800, "depth": 650, "top": "rails", "bottom": "rails"}), MEASURE])
        b = boxes(issue[1])
        for n in (1, 2, 3):
            front, over = b[f"Cabinet Drawer {n} Front"], b[f"Cabinet Drawer {n + 1} Front"]
            assert round(b[f"Cabinet Side L strip {n + 1}"][2] - front[5], 3) == 0, (n, b)
            for part in ("Left", "Right", "Box front", "Box back"):
                assert round(b[f"Cabinet Drawer {n} {part}"][5] - front[5], 3) == -1, (n, part, b)
                assert b[f"Cabinet Drawer {n} {part}"][5] < over[2], (n, part, b)


def test_an_integrated_front_with_finger_joints(approval):
    # #343: with an integrated front and finger joints the side runs forward through the
    # front's depth, so it must not reach above its own front, into the front of the drawer
    # above. The strip above starts at the front's top edge (#444), so it ends below it.
    results = designed(approval, {"slide_type": "strips", "drawer_front": "integrated",
                                  "drawer_joints": "finger"}, [
        plugin(approval, "cabinet", {"drawers": 2}), MEASURE,
        faces("Cabinet Drawer 1 Left"), faces("Cabinet Drawer 2 Left")])
    b = boxes(results[1])
    side = b["Cabinet Drawer 1 Left"]
    front = b["Cabinet Drawer 1 Box front"]
    # the side ends under its front's top edge and keeps its front top corner
    assert round(side[5] - front[5], 3) == -1, (side, front)
    top = [f["centroid"] for f in results[2]["faces"] if abs(f["centroid"][2] - side[5]) < 0.01]
    assert len(top) == 1, top
    assert abs(top[0][1] - (side[1] + side[4]) / 2) < 0.01, (top, side, front)
    # the top drawer's side has no strip above it and reaches no higher than its own front,
    # so it keeps its front top corner
    upper = b["Cabinet Drawer 2 Left"]
    top = [f["centroid"] for f in results[3]["faces"] if abs(f["centroid"][2] - upper[5]) < 0.01]
    assert len(top) == 1, top
    assert abs(top[0][1] - (upper[1] + upper[4]) / 2) < 0.01, (top, upper)


def test_a_cabinet_sized_by_its_drawers_inside(approval):
    # Size by Drawer inside, 672 x 672 mm (16 x 16 Gridfinity bins): the cabinet comes out
    # 757.4 x 724 mm and keeps that as its ordinary size, which an edit keeps.
    results = cli([plugin(approval, "cabinet", {"drawers": 2, "sizing": "drawer", "drawer_width": 672, "drawer_depth": 672}),
                   MEASURE, select("Cabinet Top"), plugin(approval, "edit", {"drawers": 3}), MEASURE])
    size = results[0]["result"]["size"]
    assert (size["width"], size["depth"]) == (757.4, 724), size
    for measure in (results[1], results[4]):
        box = boxes(measure)
        inside = box["Cabinet Drawer 1 Bottom"]  # 6 mm into its groove all round (#247)
        assert (round(inside[3] - inside[0], 3), round(inside[4] - inside[1], 3)) == (684, 684), inside
    # Apply settings to an integrated front (#163): a board shallower outside, the same inside
    results = cli([plugin(approval, "cabinet", {"drawers": 2, "sizing": "drawer", "drawer_width": 672, "drawer_depth": 672}),
                   plugin(approval, "settings", {"drawer_front": "integrated"}),
                   plugin(approval, "rebuild", {"with": "settings"}), MEASURE,
                   plugin(approval, "settings", {"drawer_front": "separate"})])
    box = boxes(results[3])
    inside, side = box["Cabinet Drawer 1 Bottom"], box["Cabinet Side L"]
    assert round(inside[4] - inside[1], 3) == 684, inside
    assert round(side[4] - side[1], 3) == 712, side


def test_a_cabinet_sized_by_its_drawers_inside_on_strip_runners(approval):
    # #267: on strip runners the box is 672 mm inside between its sides whatever the strips'
    # thickness (the bottom is wider, resting on the strips, so the sides are measured).
    for strip in (12, 20):
        results = designed(approval, {"slide_type": "strips", "strip_thickness": strip}, [
            plugin(approval, "cabinet", {"drawers": 2, "sizing": "drawer", "drawer_width": 672, "drawer_depth": 600}), MEASURE])
        b = boxes(results[1])
        inside = round(b["Cabinet Drawer 1 Right"][0] - b["Cabinet Drawer 1 Left"][3], 3)
        assert inside == 672, (strip, inside)


def test_a_cabinet_sized_by_its_drawers_inside_keeps_it(approval):
    # Sized by its drawers' inside, then side-mount slides changed to undermount in Woodwork
    # settings and Rebuild cabinets with them: the boxes keep their inside width, and the
    # cabinet's outside is worked out again around them (undermount needs 42 mm, not 2 x 24.7).
    inside = lambda measure: round(boxes(measure)["Cabinet Drawer 1 Right"][0] - boxes(measure)["Cabinet Drawer 1 Left"][3], 3)
    results = cli([plugin(approval, "cabinet", {"drawers": 2, "sizing": "drawer", "drawer_width": 500, "drawer_depth": 400}),
                   MEASURE, plugin(approval, "settings", {"slide_type": "under_full"}),
                   plugin(approval, "rebuild", {"with": "settings"}), MEASURE,
                   select("Cabinet Top"), plugin(approval, "edit", {}),
                   select("Cabinet Top"), plugin(approval, "edit", {"drawers": 2, "sizing": "drawer", "drawer_width": 550}), MEASURE,
                   plugin(approval, "settings", {"slide_type": "full"})])
    before, after = results[0]["result"]["size"]["width"], boxes(results[4])["Cabinet Side R"][3] - boxes(results[4])["Cabinet Side L"][0]
    assert inside(results[1]) == inside(results[4]) == 500, (inside(results[1]), inside(results[4]))
    assert (before, round(after, 3)) == (500 + 2 * (12 + 12.7 + 18), 500 + 42 + 36), (before, after)
    # Edit shows it by its inside: left as shown nothing changes; a new inside width is built
    assert results[6]["result"]["edited"] is False, results[6]
    assert inside(results[9]) == 550, inside(results[9])


def test_drawer_box_finger_joints(approval):
    # Drawer box joints Finger (#131): the box's front and back as wide as the box, the four
    # corners interlocking (fingers 12 mm wide on 12 mm boards), the cut list noting them.
    results = designed(approval, {"drawer_joints": "finger"},
                       [plugin(approval, "cabinet", {"drawers": 1}), MEASURE, plugin(approval, "cutlist")])
    box = boxes(results[1])
    left, front = box["Cabinet Drawer 1 Left"], box["Cabinet Drawer 1 Box front"]
    assert round(front[0], 3) == round(left[0], 3), (front, left)
    full = (front[3] - front[0]) * (front[4] - front[1]) * (front[5] - front[2])
    assert volume(results[1], "Cabinet Drawer 1 Box front") < full - 1000, full
    notes = [p.get("note", "") for p in results[2]["result"]["parts"]]
    assert any("finger jointed" in n for n in notes), results[2]["result"]["parts"]


def test_grip_edges(approval):
    # Handle-less fronts: a grip edge takes a 45-degree bevel, 12 mm along both faces of an 18 mm
    # door, from the back of its top edge (a floor unit's, auto) or bottom edge (a wall unit's);
    # a finger groove a 20 mm half round from the front face, 25 mm under a drawer front's top.
    # Each runs the front's whole width (596), and no handle holes are drilled. A grip edge's
    # front stops the grip gap (20 mm) short of its grip edge (#230), the bevel on the new edge;
    # on a drawer with Handle position Bottom it is the bottom edge.
    results = cli([plugin(approval, "cabinet", {"name": "G", "doors": 1, "handles": "grip"}),
                   plugin(approval, "cabinet", {"name": "N", "doors": 1}),
                   plugin(approval, "cabinet", {"name": "W", "doors": 1, "handles": "grip", "depth": 320}),
                   plugin(approval, "cabinet", {"name": "R", "drawers": 2, "handles": "groove"}),
                   plugin(approval, "cabinet", {"name": "M", "drawers": 2}),
                   plugin(approval, "corner", {"name": "C", "doors": "hinged right", "handles": "grip"}),
                   plugin(approval, "corner", {"name": "D", "doors": "hinged right"}),
                   plugin(approval, "cabinet", {"name": "B", "drawers": 2, "handles": "grip",
                                                "handle_position": "bottom"}),
                   MEASURE, faces("G Door"), faces("W Door"), faces("R Drawer 2 Front"), faces("C Door return"),
                   faces("B Drawer 1 Front"),
                   {"command": "parameters.change", "params": {"name": "G_width", "expression": "800 mm"}},
                   {"command": "parameters.change", "params": {"name": "N_width", "expression": "800 mm"}},
                   MEASURE],
                  "--save", str(ROOT / "dist" / "grip-edges.sc"))
    m = results[8]
    bevel, groove = 12 * 12 / 2 * 596, 3.14159265 * 10 ** 2 / 2 * 596
    cut = 596 * 18 * 20 + bevel  # the gap's slab and the bevel
    assert abs(volume(m, "N Door") - volume(m, "G Door") - cut) < 0.002 * cut, (volume(m, "N Door"), volume(m, "G Door"))
    assert abs(volume(m, "N Door") - volume(m, "W Door") - cut) < 0.002 * cut, volume(m, "W Door")
    for n in (1, 2):
        cut = volume(m, f"M Drawer {n} Front") - volume(m, f"R Drawer {n} Front")
        assert abs(cut - groove) < 0.01 * groove, (n, cut)
    assert boxes(m)["G Door"] == boxes(m)["N Door"][:5] + [698] and cylinders(m, "G Door") == cylinders(m, "N Door")
    assert boxes(m)["W Door"][2] == 22, boxes(m)["W Door"]
    # the drawer front from 2 + 20 up to 359, its box a gap higher too (16 + 20 + 2 over the bottom)
    assert boxes(m)["B Drawer 1 Front"][2:6:3] == [22, 359], boxes(m)["B Drawer 1 Front"]
    assert boxes(m)["B Drawer 1 Left"][2] == boxes(m)["M Drawer 1 Left"][2] + 20, boxes(m)["B Drawer 1 Left"]
    assert cylinders(m, "R Drawer 1 Front") == 1 and cylinders(m, "M Drawer 1 Front") == 0

    def slanted(faces):
        """The bevel's face: its middle, x y z, and its normal."""
        face = next(f for f in faces["faces"] if abs(abs((f["plane_normal"] or [0, 0, 0])[2]) - 0.7071) < 0.001)
        return [round(v, 3) + 0 for v in face["centroid"]], [round(v, 4) + 0 for v in face["plane_normal"]]

    # The door's back face is at y = -282, its top edge at 718 - 20: the bevel's middle 6 mm in from both.
    assert slanted(results[9]) == ([0, -288, 692], [0, 0.7071, 0.7071]), slanted(results[9])
    # The wall unit's door is from 2 + 20 up and its back face at y = -162: the bottom edge.
    assert slanted(results[10]) == ([0, -168, 28], [0, 0.7071, -0.7071]), slanted(results[10])
    # The drawer front's bevel on its bottom edge (22).
    assert slanted(results[13])[1] == [0, 0.7071, -0.7071] and slanted(results[13])[0][2] == 28, slanted(results[13])
    # The groove's round face, 25 mm under the top drawer front's top (718), on its front face.
    top = boxes(m)["R Drawer 2 Front"]
    round_face = next(f for f in results[11]["faces"] if abs((f.get("cylinder") or {}).get("radius", 0) - 10) < 0.01)
    assert abs(round_face["cylinder"]["origin"][2] - (top[5] - 25)) < 0.01 and abs(round_face["cylinder"]["origin"][1] - top[1]) < 0.01, round_face
    # The L corner's folding door, on the return: its bevel faces the corner, at its top.
    assert volume(m, "D Door return") - volume(m, "C Door return") > 0.99 * 72 * (boxes(m)["C Door return"][4] - boxes(m)["C Door return"][1])
    # The bevel follows a resize: the door 796 wide.
    m = results[16]
    cut = 796 * 18 * 20 + 72 * 796
    assert abs(volume(m, "N Door") - volume(m, "G Door") - cut) < 0.002 * cut, volume(m, "G Door")
    centre, normal = slanted(results[12])
    assert normal[1] == 0 and normal[2] == 0.7071 and centre[2] == boxes(m)["C Door return"][5] - 6, (centre, normal)


def test_integrated_drawer_fronts(approval):
    # Drawer front Integrated (#163): no front of its own, the box's front board as high and
    # deep as the separate front (drilled for the knob), one board fewer a drawer in the cut
    # list; and exactly as wide as the box, its edges flush with the box sides (#223).
    steps = [plugin(approval, "cabinet", {"drawers": 2, "handles": "knob"}), MEASURE, plugin(approval, "cutlist")]
    separate = designed(approval, {"drawer_front": "separate"}, steps)
    results = designed(approval, {"drawer_front": "integrated"}, steps)
    box = boxes(results[1])
    assert "Cabinet Drawer 1 Front" not in box, sorted(box)
    for n in (1, 2):
        own, front = box[f"Cabinet Drawer {n} Box front"], boxes(separate[1])[f"Cabinet Drawer {n} Front"]
        same = [1, 2, 4, 5]  # depth and height
        assert [round(own[i], 3) for i in same] == [round(front[i], 3) for i in same], (own, front)
        left, right = box[f"Cabinet Drawer {n} Left"], box[f"Cabinet Drawer {n} Right"]
        assert (own[0], own[3]) == (left[0], right[3]), (own, left, right)
    # the bottom starts at the front's back face (y1 of the front, y0 of the bottom)
    assert box["Cabinet Drawer 1 Bottom"][1] == box["Cabinet Drawer 1 Box front"][4] - 6, box  # its groove (#247)
    holes = cylinders(results[1], "Cabinet Drawer 1 Box front")
    assert holes == cylinders(separate[1], "Cabinet Drawer 1 Front") > 0, holes
    count = lambda r: sum(p["qty"] for p in r[2]["result"]["parts"])
    assert count(results) == count(separate) - 2, (count(results), count(separate))


def test_grooved_fronts(approval):
    # Vertical square grooves, 50 mm apart about and 3 deep, 6 wide, in a 596 x 716 door: 12
    # strips, so 11 grooves up its whole height. Round horizontal ones in two 357 mm drawer
    # fronts: 7 strips, 6 half rounds of 3 mm radius across each 596 mm front. Then the door
    # 200 mm wider: 16 strips. Each against the same cabinet without grooves.
    results = cli([plugin(approval, "cabinet", {"name": "V", "doors": 1, "front_style": "vertical"}),
                   plugin(approval, "cabinet", {"name": "N", "doors": 1}),
                   plugin(approval, "cabinet", {"name": "H", "drawers": 2, "front_style": "horizontal",
                                                "groove_shape": "round"}),
                   plugin(approval, "cabinet", {"name": "M", "drawers": 2}),
                   plugin(approval, "corner", {"name": "C", "doors": "hinged left", "front_style": "vertical"}),
                   plugin(approval, "corner", {"name": "D", "doors": "hinged left"}),
                   MEASURE, faces("V Door"),
                   {"command": "parameters.change", "params": {"name": "V_width", "expression": "800 mm"}},
                   {"command": "parameters.change", "params": {"name": "N_width", "expression": "800 mm"}},
                   MEASURE],
                  "--save", str(ROOT / "dist" / "grooved-fronts.sc"))
    m = results[6]
    square, round_ = 6 * 3 * 716, 3.14159265 * 3 ** 2 / 2 * 596
    cut = volume(m, "N Door") - volume(m, "V Door")
    assert abs(cut - 11 * square) < 0.002 * 11 * square, cut
    for n in (1, 2):
        cut = volume(m, f"M Drawer {n} Front") - volume(m, f"H Drawer {n} Front")
        assert abs(cut - 6 * round_) < 0.01 * 6 * round_, (n, cut)
    assert boxes(m)["V Door"] == boxes(m)["N Door"]
    # The grooves' bottoms are 3 mm behind the door's front face (y = -300), evenly across it.
    bottoms = sorted(round(f["centroid"][0], 3) for f in results[7]["faces"]
                     if f["plane_normal"] == [0.0, -1.0, 0.0] and abs(f["centroid"][1] + 297) < 0.01)
    assert len(bottoms) == 11 and all(abs(b - (-298 + 596 / 12 * (k + 1))) < 0.01 for k, b in enumerate(bottoms)), bottoms
    # Both of the L corner's doors are grooved: whole 716 mm grooves, against the flat ones.
    for door in ("Door", "Door return"):
        grooves = (volume(m, f"D {door}") - volume(m, f"C {door}")) / square
        assert grooves >= 1 and abs(grooves - round(grooves)) < 0.002, (door, grooves)
    cut = volume(results[10], "N Door") - volume(results[10], "V Door")
    assert abs(cut - 15 * square) < 0.002 * 15 * square, cut


def test_v_grooved_fronts(approval):
    # V grooves (#182), 3 mm deep and 6 wide at the face, 90 degrees: 11 up the 716 mm door, as
    # the square ones, each 9 mm2 in section; 15 once the door is 200 mm wider. Horizontal V
    # grooves across two drawer fronts, and a diagonal corner's turned door, against flat ones.
    v = 3 * 3 * 716
    results = cli([plugin(approval, "cabinet", {"name": "V", "doors": 1, "front_style": "vertical", "groove_shape": "v"}),
                   plugin(approval, "cabinet", {"name": "N", "doors": 1}),
                   plugin(approval, "cabinet", {"name": "H", "drawers": 2, "front_style": "horizontal", "groove_shape": "v"}),
                   plugin(approval, "cabinet", {"name": "M", "drawers": 2}),
                   plugin(approval, "corner", {"name": "C", "shape": "diagonal", "doors": "hinged left",
                                               "front_style": "vertical", "groove_shape": "v"}),
                   plugin(approval, "corner", {"name": "D", "shape": "diagonal", "doors": "hinged left"}),
                   MEASURE,
                   {"command": "parameters.change", "params": {"name": "V_width", "expression": "800 mm"}},
                   {"command": "parameters.change", "params": {"name": "N_width", "expression": "800 mm"}},
                   MEASURE])
    m = results[6]
    cut = volume(m, "N Door") - volume(m, "V Door")
    assert abs(cut - 11 * v) < 0.002 * 11 * v, cut
    assert boxes(m)["V Door"] == boxes(m)["N Door"]
    for n in (1, 2):
        cut = volume(m, f"M Drawer {n} Front") - volume(m, f"H Drawer {n} Front")
        assert cut > 0 and abs(cut / (9 * 596) - round(cut / (9 * 596))) < 0.01, (n, cut)
    grooves = (volume(m, "D Door") - volume(m, "C Door")) / (9 * (boxes(m)["C Door"][5] - boxes(m)["C Door"][2]))
    assert grooves >= 1 and abs(grooves - round(grooves)) < 0.02, grooves
    assert boxes(m)["C Door"] == boxes(m)["D Door"]
    cut = volume(results[9], "N Door") - volume(results[9], "V Door")
    assert abs(cut - 15 * v) < 0.002 * 15 * v, cut
    # in an inch design the same 3 mm V (Groove depth 1/8 in), and a deeper Groove depth makes
    # the V deeper too: 4 mm, 16 mm2 in section
    inch = cli([{"command": "document.units", "params": {"units": "in"}},
                plugin(approval, "cabinet", {"name": "V", "units": "in", "doors": 1, "front_style": "vertical",
                                             "groove_shape": "v", "groove_depth": 0.125}),
                plugin(approval, "cabinet", {"name": "N", "units": "in", "doors": 1}),
                MEASURE,
                {"command": "parameters.change", "params": {"name": "V_groove_depth", "expression": "4 mm"}},
                MEASURE])
    height = boxes(inch[3])["V Door"][5] - boxes(inch[3])["V Door"][2]
    strips = round((boxes(inch[3])["V Door"][3] - boxes(inch[3])["V Door"][0]) / 50.8)
    cut = volume(inch[3], "N Door") - volume(inch[3], "V Door")
    assert abs(cut / (3.175 ** 2 * height) - (strips - 1)) < 0.02, (cut, strips)
    deeper = volume(inch[5], "N Door") - volume(inch[5], "V Door")
    assert abs(deeper / cut - (4 / 3.175) ** 2) < 0.02, (cut, deeper)


def test_bottom_tab(approval):
    # Drawer handles Bottom tab (#181, #247): inset fronts (Fronts is Overlay here), each drawer's
    # bottom (12 mm) its lowest part, where a plain inset front's lower edge is, the front and
    # the box standing on it: front and bottom as high as the plain front. The bottom runs from
    # the box's back to 12 mm past the front's face (#256), as wide as the front (#284), Tab width (150 mm) wide there and
    # rounded, with a cove underneath: a 6 mm radius 3 mm deep, its axis along the tab 6 mm in
    # front of the face. The front is whole (no notch), and the cut list's bottom is the long one.
    steps = [plugin(approval, "cabinet", {"drawers": 2, "handles": "tab"}), MEASURE, plugin(approval, "cutlist"),
             faces("Cabinet Drawer 1 Bottom")]
    plain = boxes(designed(approval, {"drawer_bottom": 12, "fronts": "inset"},
                           [plugin(approval, "cabinet", {"drawers": 2}), MEASURE])[1])["Cabinet Drawer 1 Front"]
    for front in ("separate", "integrated"):
        results = designed(approval, {"drawer_front": front, "drawer_bottom": 12, "tab_width": 150}, steps)
        box = boxes(results[1])
        assert "Cabinet Drawer 1 Tab" not in box, sorted(box)
        name = "Cabinet Drawer 1 " + ("Front" if front == "separate" else "Box front")
        bottom, face = box["Cabinet Drawer 1 Bottom"], box[name]
        left, back = box["Cabinet Drawer 1 Left"], box["Cabinet Drawer 1 Box back"]
        assert bottom[2] == plain[2] and face[5] == plain[5] and face[2] == bottom[5], (bottom, face, plain)
        assert left[2] == bottom[5] and bottom[4] == back[4], (bottom, left, back)
        assert round(face[1] - bottom[1], 3) == 12 and round(bottom[5] - bottom[2], 3) == 12, (bottom, face)
        # as wide as the front (#284), out under the slides: no slide model overlaps it
        assert (bottom[0], bottom[3]) == (face[0], face[3]), (bottom, face)
        slides = {n: b for n, b in boxes(results[1], models=True).items() if n.startswith("HW slide") and "(" in n}
        assert slides and not [n for n, s in slides.items()
                               if all(s[i] < bottom[i + 3] - 0.01 and bottom[i] < s[i + 3] - 0.01 for i in range(3))], slides
        cove = [f["cylinder"] for f in results[3]["faces"] if abs((f.get("cylinder") or {}).get("radius", 0) - 6) < 0.01]
        assert cove and all(abs(abs(c["axis"][0]) - 1) < 1e-6 for c in cove), cove
        assert all(abs(c["origin"][2] - (bottom[2] - 3)) < 0.01 and abs(c["origin"][1] - (face[1] - 6)) < 0.01 for c in cove), cove
        whole = (face[3] - face[0]) * (face[4] - face[1]) * (face[5] - face[2])
        assert abs(volume(results[1], name) - whole) < 1, name  # no notch, no scoop
        assert cylinders(results[1], "Cabinet Drawer 1 Bottom") >= 2, front
        parts = results[2]["result"]["parts"]
        sizes = [sorted([round(p["length"], 1), round(p["width"], 1)]) for p in parts
                 if "Drawer 1 Bottom" in " ".join(p["parts"])]
        assert sorted([round(bottom[3] - bottom[0], 1), round(bottom[4] - bottom[1], 1)]) in sizes, (bottom, sizes)

def test_shaker_fronts(approval):
    # A shaker door, 596 x 716, hinged left: 60 mm stiles full height (the left one keeps the
    # door's name and takes the cups), rails 476 long between them, and a 6 mm panel centred in
    # the 18 mm thickness (y -294 to -288), 8 mm into a groove all round: 492 x 612. Two drawer
    # fronts 357 high take a frame too. Then the cabinet 200 mm wider: the boards follow.
    results = cli([plugin(approval, "cabinet", {"name": "S", "doors": 1, "handles": "knob", "front_style": "shaker"}),
                   plugin(approval, "cabinet", {"name": "D", "drawers": 2, "front_style": "shaker"}),
                   MEASURE,
                   {"command": "parameters.change", "params": {"name": "S_width", "expression": "800 mm"}},
                   MEASURE, plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "shaker-fronts.sc"))
    box, m = boxes(results[2]), results[2]
    assert box["S Door"] == [-298, -300, 2, -238, -282, 718], box["S Door"]
    assert box["S Door stile"] == [238, -300, 2, 298, -282, 718], box["S Door stile"]
    assert box["S Door rail top"] == [-238, -300, 658, 238, -282, 718], box["S Door rail top"]
    assert box["S Door panel"] == [-246, -294, 54, 246, -288, 666], box["S Door panel"]
    assert volume(m, "S Door panel") == 492 * 6 * 612, volume(m, "S Door panel")  # the knob is in the stile
    # each rail lost its groove, 6 x 8 along its whole length
    assert volume(m, "S Door rail top") == 476 * 18 * 60 - 476 * 6 * 8, volume(m, "S Door rail top")
    assert cylinders(m, "S Door") >= 2 and cylinders(m, "S Door stile") == 1, (cylinders(m, "S Door"), cylinders(m, "S Door stile"))
    assert all(f"D Drawer {n} Front {p}" in box for n in (1, 2) for p in ("stile", "rail top", "panel"))
    wide = boxes(results[4])
    assert wide["S Door stile"][3] == 398 and wide["S Door panel"][3] - wide["S Door panel"][0] == 692, wide["S Door panel"]
    # the cut list: the panel at its own thickness, the two rails alike, 676 long once wider
    part = lambda name: next(p for p in results[5]["result"]["parts"] if name in p["parts"])
    assert part("S Door panel")["thickness"] == 6, part("S Door panel")
    assert part("S Door rail top")["length"] == 676 and "S Door rail bottom" in part("S Door rail top")["parts"], part("S Door rail top")



def test_glass_doors(approval):
    # Glass: the shaker door's frame round a 4 mm pane in the groove (492 x 612, centred in the
    # 18 mm thickness: y -293 to -289), the Glass material, no hole in it. The cut list buys the
    # pane, it is no board; an Edit keeps it glass.
    made = plugin(approval, "cabinet", {"name": "G", "doors": 1, "handles": "knob", "front_style": "glass"})
    results = cli([made, MEASURE, plugin(approval, "cutlist"), select("G Door"),
                   plugin(approval, "edit", {"height": 760}), MEASURE,
                   drive("G Door hinge", 45), plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "glass-doors.sc"))
    box, m = boxes(results[1]), results[1]
    assert box["G Door glass"] == [-246, -293, 54, 246, -289, 666], box["G Door glass"]
    pane = next(b for b in m["bodies"] if b["name"] == "G Door glass")
    assert pane["material"] == "Glass" and "cylinder" not in pane["face_types"], pane
    assert volume(m, "G Door rail top") == 476 * 18 * 60 - 476 * 4 * 8, volume(m, "G Door rail top")
    cut = results[2]["result"]
    assert {"item": "Glass, 4 mm, 612 x 492 mm", "qty": 1} in cut["hardware"], cut["hardware"]
    assert not any("glass" in name for p in cut["parts"] for name in p["parts"]), cut["parts"]
    pane = next(b for b in results[5]["bodies"] if b["name"] == "G Door glass")
    assert pane["material"] == "Glass" and boxes(results[5])["G Door glass"][5] == 706, pane
    # open at 45 degrees the pane is still bought at its own size, 40 mm taller after the Edit
    bought = results[7]["result"]["hardware"]
    assert {"item": "Glass, 4 mm, 652 x 492 mm", "qty": 1} in bought, bought
    # Drawer fronts too: two 357 mm fronts, each a 492 x 253 pane, the knob (Handle position
    # Top) in the middle of the top rail, no hole in the glass; the cut list buys both panes. A
    # pull at the Bottom: both its holes in the bottom rail. (The middle is refused.)
    made = plugin(approval, "cabinet", {"name": "D", "drawers": 2, "handles": "knob",
                                        "handle_position": "top", "front_style": "glass"})
    low = plugin(approval, "cabinet", {"name": "E", "drawers": 2, "handles": "pull",
                                       "handle_position": "bottom", "front_style": "glass"})
    # and a bottom tab on a shaker drawer front: inset (#247), standing on the bottom, no notch
    tab = plugin(approval, "cabinet", {"name": "T", "drawers": 2, "handles": "tab", "front_style": "shaker"})
    results = cli([made, low, tab, MEASURE, plugin(approval, "cutlist")])
    results = [results[0], results[3], results[4]]
    # (an inset front 560 wide, so 440 between the stiles, less the 6 x 8 panel groove)
    rail = volume(results[1], "T Drawer 1 Front rail bottom")
    expected = 440 * 18 * 60 - 440 * 6 * 8
    assert abs(rail - expected) < 1, (rail, expected)
    assert cylinders(results[1], "E Drawer 1 Front rail bottom") == 2, cylinders(results[1], "E Drawer 1 Front rail bottom")
    m = results[1]
    for n in (1, 2):
        pane = next(b for b in m["bodies"] if b["name"] == f"D Drawer {n} Front glass")
        assert pane["material"] == "Glass" and "cylinder" not in pane["face_types"], pane
        assert cylinders(m, f"D Drawer {n} Front rail top") == 1, cylinders(m, f"D Drawer {n} Front rail top")
    bought = results[2]["result"]["hardware"]
    assert {"item": "Glass, 4 mm, 492 x 253 mm", "qty": 4} in bought, bought


def groove(box, joints):
    """The bottom's groove in a drawer's back (#247): 6 x 6 mm across it, as long as the bottom
    less the two sides' grooves when the back stands between the sides, the whole bottom when it
    runs through them (finger joints)."""
    bottom = box["Cabinet Drawer 1 Bottom"]
    return 6 * 6 * (bottom[3] - bottom[0] - (12 if joints == "none" else 0))


def test_drawer_back_height(approval):
    # Drawer back height (#233) on a plain and a finger-jointed box: the back is 80 mm high, the
    # sides keep the box's height; finger-jointed, the back's corners are cut over its own 80 mm
    # (an odd count of 12 mm boards' fingers: 7 of 11.4 mm), so it is lighter than a plain 80.
    for joints in ("none", "finger"):
        results = designed(approval, {"drawer_back_height": 80, "drawer_joints": joints},
                           [plugin(approval, "cabinet", {"drawers": 2}), MEASURE], "--save",
                           str(ROOT / "dist" / f"back-height-{joints}.sc"))
        box = boxes(results[1])
        back, side = box["Cabinet Drawer 1 Box back"], box["Cabinet Drawer 1 Left"]
        assert round(back[5] - back[2], 3) == 80 and back[2] == side[2], (back, side)
        assert side[5] - side[2] > 200, side
        full = (back[3] - back[0]) * (back[4] - back[1]) * 80 - groove(box, joints)
        cut = volume(results[1], "Cabinet Drawer 1 Box back")
        assert (cut < full - 1000) == (joints == "finger"), (joints, cut, full)


def test_drawer_back_taller_than_sides(approval):
    # A 200 mm back over 100 mm sides (#242), butted and finger-jointed: the back stands at its
    # own height; finger-jointed, its corners are cut only over the 100 mm it shares with the
    # sides (12 mm boards: 4 + 5 fingers of 100/9 mm, the back's 5 at each corner, 12 x 12 each,
    # about 16000 mm3 in all), whole above them.
    for joints in ("none", "finger"):
        results = designed(approval, {"drawer_side_height": 100, "drawer_back_height": 200, "drawer_joints": joints},
                           [plugin(approval, "cabinet", {"drawers": 2}), MEASURE], "--save",
                           str(ROOT / "dist" / f"back-taller-{joints}.sc"))
        box = boxes(results[1])
        back, side = box["Cabinet Drawer 1 Box back"], box["Cabinet Drawer 1 Left"]
        assert round(back[5] - back[2], 3) == 200 and round(side[5] - side[2], 3) == 100, (back, side)
        full = (back[3] - back[0]) * (back[4] - back[1]) * 200
        cut = full - volume(results[1], "Cabinet Drawer 1 Box back") - groove(box, joints)
        expected = 0 if joints == "none" else 2 * 5 * 12 * 12 * 100 / 9
        assert abs(cut - expected) < 200, (joints, cut, expected)


def test_door_and_drawer_handles(approval):
    # Drawer handles and Door handles are two Woodwork settings (Drawers, Doors), no Cabinet
    # field. A bottom tab on the drawer and a pull on the door (two holes beside the two hinge
    # cups); Edit changes the door's to a knob, and the drawer front still has no hole.
    made = plugin(approval, "cabinet", {"doors": 1, "drawers": 1, "height": 900, "drawer_height": 250, "drawers_at": "bottom",
                                        "handles": "tab", "door_handles": "pull"})
    results = cli([made, MEASURE, select("Cabinet Door"),
                   plugin(approval, "edit", {"doors": 1, "drawers": 1, "handles": "tab", "door_handles": "knob"}), MEASURE])
    assert cylinders(results[1], "Cabinet Door") == 4, cylinders(results[1], "Cabinet Door")
    assert cylinders(results[1], "Cabinet Drawer 1 Front") == 0
    assert cylinders(results[4], "Cabinet Door") == 3, cylinders(results[4], "Cabinet Door")
    assert cylinders(results[4], "Cabinet Drawer 1 Front") == 0


def test_drawer_bottom_in_a_groove(approval):
    # The bottom sits in a groove (#247): 10 mm up from the box boards' lower edge, 6 mm into
    # the sides, the box front and the back, so 12 mm wider and deeper than the space between
    # them; the box front (butted between the sides) loses a 6 x 6 groove across its width.
    results = cli([plugin(approval, "cabinet", {"drawers": 2}), MEASURE, plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "bottom-groove.sc"))
    box = boxes(results[1])
    bottom, left, right = (box[f"Cabinet Drawer 1 {p}"] for p in ("Bottom", "Left", "Right"))
    front, back = box["Cabinet Drawer 1 Box front"], box["Cabinet Drawer 1 Box back"]
    assert round(bottom[2] - left[2], 3) == 10, (bottom, left)
    assert round(bottom[0] - (left[3] - 6), 3) == 0 and round(bottom[3] - (right[0] + 6), 3) == 0, (bottom, left, right)
    assert round(bottom[1] - (front[4] - 6), 3) == 0 and round(bottom[4] - (back[1] + 6), 3) == 0, (bottom, front, back)
    whole = (front[3] - front[0]) * (front[4] - front[1]) * (front[5] - front[2])
    groove = 6 * 6 * (front[3] - front[0])
    assert abs(volume(results[1], "Cabinet Drawer 1 Box front") - (whole - groove)) < 1, front
    parts = results[2]["result"]["parts"]
    sizes = [sorted([round(p["length"], 1), round(p["width"], 1)]) for p in parts if "Drawer 1 Bottom" in " ".join(p["parts"])]
    assert sorted([round(bottom[3] - bottom[0], 1), round(bottom[4] - bottom[1], 1)]) in sizes, sizes
