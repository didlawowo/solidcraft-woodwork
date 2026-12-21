"""Edit: the selected cabinet built again where it stands, with some of its values changed."""
import subprocess

from helpers import *


def move(occurrence, by):
    ground = lambda grounded: {"command": "occurrence.ground", "params": {"occurrence": occurrence, "grounded": grounded}}
    return [ground(False), {"command": "occurrence.move", "params": {"occurrence": occurrence, "translate": by}}, ground(True)]


def change(name, expression):
    return {"command": "parameters.change", "params": {"name": name, "expression": expression}}


def test_shelves_and_handles_on_a_cabinet_that_was_moved_and_resized(approval):
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "doors": 2, "plinth": 100}),
                   pick("A Door L", "A Door R"),
                   plugin(approval, "material", {"material": "Oak", "scope": "parts"}),
                   select("A Top"),
                   plugin(approval, "cabinet", {"name": "B", "place": "right", "match": "selected"}),
                   select("A Top"),
                   plugin(approval, "edit", {"joints": "dowels"}),
                   MEASURE,
                   *move("A:1", [0, 500, 300]),
                   change("A_width", "800 mm"),
                   select("A Top"),
                   plugin(approval, "edit", {"shelves": 3, "doors": 2, "handles": "pull", "shelf_pins": "yes"}),
                   MEASURE,
                   change("Run_A_height", "900 mm"),  # the run's shared height (#137)
                   MEASURE,
                   {"command": "component.list", "params": {"compact": True}}])
    assert results[13]["result"]["edited"], results[13]
    box = boxes(results[14])
    # three shelves now, and nothing left of the cabinet as it was
    assert sorted(n for n in box if n.startswith("A Shelf")) == ["A Shelf 1", "A Shelf 2", "A Shelf 3"], sorted(box)
    assert len([n for n in box if n.startswith("A ")]) == 11, sorted(box)
    # still 800 wide, where it was moved to: 500 back and 300 up
    assert box["A Side L"][:3] == [-400, 220, 300] and box["A Side R"][3] == 400, (box["A Side L"], box["A Side R"])
    # 2 hinge cups and now 2 screw holes for a pull in each door, which is still oak
    assert cylinders(results[14], "A Door L") == cylinders(results[14], "A Door R") == 4
    material = {b["name"]: b["material"] for b in results[14]["bodies"]}
    # its dowel holes were drilled again: as many in the new top as there were in the old
    assert cylinders(results[14], "A Top") == cylinders(results[7], "A Top") > 0, cylinders(results[14], "A Top")
    assert material["A Door L"] == "Oak" and material["A Shelf 3"] == "Birch plywood", material
    # the cabinet matched to it still follows its height, and being placed against it, is still
    # held to it: it went along 500 back and 300 up, and stands against the side that is now at 400
    assert boxes(results[16])["B Top"] == [418, 220, 300 + 882, 982, 780, 300 + 900], boxes(results[16])["B Top"]
    # and it is one component as before, grounded
    tree = results[17]["components"]
    assert [c["occurrences"][0]["grounded"] for c in tree if c["name"] == "A"] == [True], tree


def test_a_corner_cabinet_and_what_cannot_be_edited(approval):
    results = cli([plugin(approval, "corner", {"name": "C"}),
                   select("C Top"),
                   plugin(approval, "edit", {"corner_doors": "hinged left", "shape": "diagonal"}),
                   MEASURE])
    assert "C Door" in boxes(results[3]) and "C Door return" not in boxes(results[3]), sorted(boxes(results[3]))
    # a field of the other kind of cabinet is left out (the dialog sends it, hidden)
    results = cli([plugin(approval, "corner", {"name": "C"}), select("C Top"), plugin(approval, "edit", {"dividers": 1})])
    assert results[2]["result"]["edited"] is False, results[2]
    # a body that is no cabinet, two cabinets, and a design-wide field are refused
    loose = {"command": "solid.box", "params": {"length": "10 mm", "width": "10 mm", "height": "10 mm", "body_name": "Loose"}}
    both = {"command": "select.set", "params": {"items": [{"type": "body", "name": n} for n in ("A Top", "B Top")]}}
    joints = entry_step(approval, "edit", {"joints": "none"})
    for steps in ([loose, select("Loose"), plugin(approval, "edit", {"shelves": 2})],
                  [plugin(approval, "cabinet", {"name": "A"}), plugin(approval, "cabinet", {"name": "B", "place": "origin"}),
                   both, plugin(approval, "edit", {"shelves": 2})],
                  [plugin(approval, "cabinet", {"name": "A"}), select("A Top"), joints]):
        try:
            cli(steps)
        except subprocess.CalledProcessError:
            continue
        raise AssertionError("an edit that should be refused went through")


def test_the_dialog_hook_leaves_the_edit_as_it_was(approval):
    # The hook hides the other kind's fields (`edit::hidden`): `plugin.run` calls it first with
    # the picked board, as the dialog does, and the edit must run as without it. Picked in the
    # field, not selected, and a face as the dialog sends it.
    face = lambda body: [{"type": "face", "body": body, "index": 0}]
    results = cli([plugin(approval, "corner", {"name": "C"}),
                   plugin(approval, "cabinet", {"name": "B", "place": "origin", "doors": 1}),
                   plugin(approval, "edit", {"selection": face("C Top"), "shelves": 2}),
                   plugin(approval, "edit", {"selection": face("B Door"), "shelves": 3}),
                   MEASURE])
    assert results[2]["result"]["edited"] and results[3]["result"]["edited"], results[2:4]
    box = boxes(results[4])
    assert "C Shelf 2" in box and "C Door" not in box, sorted(box)
    assert "B Shelf 3" in box and "B Door" in box, sorted(box)


def test_a_corner_that_followed_its_place_stays_that_corner(approval):
    # Placed right of a cabinet a corner cabinet becomes a right corner by itself. Edit builds
    # it again without knowing where it was placed: it must still be a right corner, there.
    results = cli([plugin(approval, "cabinet", {"name": "A"}), select("A Top"),
                   plugin(approval, "corner", {"name": "K", "place": "right"}), MEASURE,
                   select("K Top"), plugin(approval, "edit", {"shelves": 2}), MEASURE])
    before, after = boxes(results[3]), boxes(results[6])
    # the return's end is its right side, forward at the far end of the run
    assert before["K Side R"] == [640, -620, 0, 1200, -602, 720], before["K Side R"]
    # every board but the shelves, which are spaced anew, is where it was
    fixed = lambda box: {name: b for name, b in box.items() if "Shelf" not in name}
    assert "K Shelf 2" in after and fixed(after) == fixed(before), (fixed(after), fixed(before))


def test_fronts_and_the_reveal_through_edit(approval):
    # An overlay door made inset with a 3 mm reveal (Woodwork settings', design-wide): 564 - 6
    # wide in the opening. The reveal is then a parameter: changed in the design the door
    # follows, an edit of something else keeps it, and back to overlay the door laps the
    # carcass by that reveal.
    door = lambda measure: boxes(measure)["Cabinet Door"]
    results = cli([plugin(approval, "cabinet", {"doors": 1}), plugin(approval, "edit", {"reveal": 3}),
                   select("Cabinet Top"), plugin(approval, "edit", {"fronts": "inset"}), MEASURE,
                   change("Cabinet_reveal", "2.5 mm"), MEASURE,
                   select("Cabinet Top"), plugin(approval, "edit", {"shelves": 2}), MEASURE,
                   select("Cabinet Top"), plugin(approval, "edit", {"fronts": "overlay"}), MEASURE])
    assert door(results[4]) == [-279, -280, 21, 279, -262, 699], door(results[4])
    assert door(results[6]) == [-279.5, -280, 20.5, 279.5, -262, 699.5], door(results[6])
    assert door(results[9]) == door(results[6]) and "Cabinet Shelf 2" in boxes(results[9]), door(results[9])
    assert door(results[12]) == [-297.5, -300.5, 2.5, 297.5, -282.5, 717.5], door(results[12])


def test_drawers_with_doors_and_the_drawer_height_through_edit(approval):
    # A cabinet with one door gets a drawer over it; the drawer front height is then a
    # parameter that Edit takes from the design, and Edit can set it, and put the drawer under
    # the door.
    results = cli([plugin(approval, "cabinet", {"doors": 1, "plinth": 100}), select("Cabinet Top"),
                   plugin(approval, "edit", {"drawers": 1}), MEASURE,
                   change("Cabinet_drawer_height", "200 mm"), select("Cabinet Top"),
                   plugin(approval, "edit", {"shelves": 2}), MEASURE,
                   select("Cabinet Top"), plugin(approval, "edit", {"doors": 1, "drawers": 1, "drawer_height": 120}), MEASURE,
                   select("Cabinet Top"), plugin(approval, "edit", {"doors": 1, "drawers": 1, "drawers_at": "bottom"}), MEASURE,
                   drive("Cabinet Drawer 1 slide", 200), drive("Cabinet Door hinge", 90), MEASURE])
    front = lambda measure: boxes(measure)["Cabinet Drawer 1 Front"][2:6:3]
    door = lambda measure: boxes(measure)["Cabinet Door"][2:6:3]
    assert front(results[3]) == [568, 718] and door(results[3]) == [102, 566], (front(results[3]), door(results[3]))
    assert "Cabinet Rail" in boxes(results[3]), sorted(boxes(results[3]))
    # the 200 set in the design survives an edit of something else
    assert front(results[7]) == [518, 718] and "Cabinet Shelf 2" in boxes(results[7]), front(results[7])
    assert front(results[10]) == [598, 718] and door(results[10]) == [102, 596], (front(results[10]), door(results[10]))
    # under the door: the 120 front from the plinth up, the door over it
    assert front(results[13]) == [102, 222] and door(results[13]) == [224, 718], (front(results[13]), door(results[13]))
    assert boxes(results[16])["Cabinet Drawer 1 Front"][1] == -300 - 200, boxes(results[16])["Cabinet Drawer 1 Front"]
    assert boxes(results[16])["Cabinet Door"][1] < -500, boxes(results[16])["Cabinet Door"]


def test_edit_left_as_shown_changes_nothing(approval):
    # Edit's hook gives every field the picked cabinet's value, its sizes as they are in the
    # design: run with nothing changed, the cabinet is not built again; one change still
    # builds it.
    results = cli([plugin(approval, "cabinet", {"doors": 2, "drawers": 1, "plinth": 100}),
                   select("Cabinet Top"), plugin(approval, "edit", {}),
                   select("Cabinet Top"), plugin(approval, "edit", {"shelves": 2}), MEASURE,
                   select("Cabinet Top"), plugin(approval, "edit", {"doors": 2, "drawers": 1, "drawer_height": 180}),
                   select("Cabinet Top"), plugin(approval, "edit", {})])
    assert results[2]["result"]["edited"] is False, results[2]
    assert "nothing changed" in results[2]["result"]["message"], results[2]
    assert results[4]["result"]["edited"] is True and "Cabinet Shelf 2" in boxes(results[5]), results[4]
    # an Edit's values, the drawer front height too, are where the next Edit starts (#129)
    assert results[7]["result"]["edited"] is True, results[7]
    assert results[9]["result"]["edited"] is False, results[9]
    # resized in Parameters: Edit starts at the new width
    more = cli([plugin(approval, "cabinet", {"doors": 1}), change("Cabinet_width", "450 mm"),
                select("Cabinet Top"), plugin(approval, "edit", {}), select("Cabinet Top"), plugin(approval, "edit", {"doors": 2}), MEASURE])
    assert more[3]["result"]["edited"] is False, more[3]
    assert boxes(more[6])["Cabinet Side R"][3] == 225, boxes(more[6])["Cabinet Side R"]


def test_mode_auto_edits_what_a_front_is_picked_of(approval):
    # Cabinet with Mode Auto: a door picked changes that cabinet (the hook prefills Edit's
    # fields, the run edits); a side picked makes a new cabinet next to it; nothing picked, a
    # new one.
    auto = lambda **p: plugin(approval, "cabinet", {"mode": "auto", **p})
    comps = {"command": "component.list", "params": {"compact": True}}
    results = cli([plugin(approval, "cabinet", {"name": "A", "doors": 1}),
                   select("A Door"), {"command": "plugin.run", "params": {**auto()["params"], "params": {"mode": "auto", "selection": [], "shelves": 3}}},
                   select("A Side R"), auto(name="B", place="auto"), comps])
    assert results[2]["result"]["edited"] is True and results[2]["result"]["name"] == "A", results[2]
    assert results[4]["result"]["name"] == "B" and "right of A" in results[4]["result"].get("placed", ""), results[4]
    tops = [c["name"] for c in results[5]["components"] if c["name"] in ("A", "B", "Cabinet")]
    assert sorted(tops) == ["A", "B"], tops


def test_a_rebuild_says_what_it_would_lose_and_waits_for_rebuild_anyway(approval):
    # #297: a fillet the user put on a door's edge is in the cabinet's component, which Edit
    # deletes and builds again, so it would be lost without a word.
    timeline = {"command": "document.inspect", "params": {"bodies": False, "timeline": "summary"}}
    gave = [
        plugin(approval, "cabinet", {"name": "A", "doors": 2}),
        {"command": "component.activate", "params": {"component": "A"}},
        {"command": "solid.fillet", "params": {"body": "A Door L", "radius": "5 mm", "name": "Fillet 1",
                                               "edges": [{"body": "A Door L", "index": 1}]}},
        {"command": "component.activate", "params": {"component": "Untitled"}},
        timeline,
    ]
    names = lambda result: [f["name"] for f in result["timeline"]]
    assert "Fillet 1" in names(cli([*gave])[4])
    # no tick: refused with the exact sentence (Doors 2 to 1, as the issue's example), so
    # nothing was built; a failed step stops the script, the step before it shows the design
    error = refused([*gave, select("A Door L"), plugin(approval, "edit", {"doors": 1})])
    assert error.removeprefix("Woodwork: ") == (
        "`A` ferait perdre ce que Woodwork n'a pas fabriqué : features `Fillet 1`. Cocher "
        "Reconstruire quand même pour le reconstruire sans eux, ou les déplacer hors du caisson d'abord."), error
    # ticked: built, the fillet gone, and the reply says what that lost
    results = cli([*gave, select("A Door L"), plugin(approval, "edit", {"doors": 1, "rebuild_anyway": True}), timeline])
    reply = results[6]["result"]
    assert reply["edited"] is True, reply
    assert reply["lost"] == {"A": {"features": ["Fillet 1"], "bodies": []}}, reply
    assert "lost 1 feature you added" in reply["message"], reply
    assert "Fillet 1" not in names(results[7])
    # only Woodwork's own parts: built again with no tick (an end panel is remade by Panel)
    results = cli([plugin(approval, "cabinet", {"name": "A", "doors": 2}), select("A Side R"),
                   plugin(approval, "panel", {"kind": "end"}), select("A Door L"),
                   plugin(approval, "edit", {"doors": 1})])
    assert results[4]["result"]["edited"] is True, results[4]


def test_an_edit_builds_at_the_height_a_line_now_gives_it(approval):
    # #297: the loss check builds the cabinet the rebuild will. A height read from an edge (no
    # sketch dimension to follow) is stored as the number it was read at; when the edge grows,
    # the check must read it before its draft, or six drawers that fit only at 720 mm are
    # refused at the stored 550 mm.
    wall = lambda h: {"command": "solid.box", "params": {"name": "Wall", "body_name": "Wall",
                       "corner": [0, 500, 0], "length": 1000, "width": 100, "height": h}}
    edges = cli([wall(550), {"command": "model.edges", "params": {"body": "Wall"}}])[1]["edges"]
    # the body's upright edge at its left back corner, (0, 500, 0) to (0, 500, 550)
    edge = next(e for e in edges if e["start"][:2] == [0, 500] and e["end"][:2] == [0, 500]
                and e["end"][2] == 550)
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    height = [{"type": "edge", "body": "Wall", "index": edge["index"], "point": edge["mid"]}]
    results = cli([
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Floor"}},
        {"command": "sketch.line", "params": {"points": [[0, 500], [1200, 500]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "1200 mm"}},
        {"command": "sketch.finish", "params": {}},
        wall(550),
        plugin(approval, "cabinet", {"name": "A", "place": "line", "line": line,
                                     "width_from_line": True, "height_line": height,
                                     "doors": 0, "drawers": 5, "depth": 400}),
        MEASURE,
        {"command": "timeline.delete", "params": {"features": ["Wall"]}},
        wall(720),
        select("A Side L"),
        plugin(approval, "edit", {"drawers": 6}),
        MEASURE])
    before, after = boxes(results[6]), boxes(results[11])
    assert results[10]["result"]["edited"] is True, results[10]
    assert before["A Side L"][5] - before["A Side L"][2] == 550, before["A Side L"]
    assert after["A Side L"][5] - after["A Side L"][2] == 720, after["A Side L"]
    assert "A Drawer 6 Front" in after, sorted(after)


def test_an_edit_off_a_base_builds_at_the_cabinets_own_height(approval):
    # #297: the check builds the replacement it is given. A cabinet that has left its base
    # remembers 550 of its 720 mm (the base's 170 lift), and six drawers fit its own height and
    # not the draft: it has to get its height back before the check, or the Edit is refused.
    results = cli([plugin(approval, "cabinet", {"name": "A", "doors": 0, "drawers": 5, "width": 600}),
                   select("A Side L"),
                   plugin(approval, "base", {"name": "Bench", "under": "feet"}),
                   {"command": "component.delete", "params": {"component": "Bench"}},
                   select("A Side L"),
                   plugin(approval, "edit", {"drawers": 6}),
                   MEASURE, {"command": "component.list", "params": {"compact": True}}])
    assert results[5]["result"]["edited"] is True, results[5]
    side = boxes(results[6])["A Side L"]
    # its own 720 mm again, standing where the base left it
    assert side[5] - side[2] == 720, side
    assert "A Drawer 6" in [c["name"] for c in results[7]["components"]], results[7]

