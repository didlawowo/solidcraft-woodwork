"""Base: one frame on casters under a group of cabinets (#101)."""
import subprocess

from helpers import *


def test_a_base_under_a_run_lifts_it_and_is_made_again(approval):
    # A and B, B placed right of A and held to it: a base under both makes a frame round their
    # 1200 x 560 footprint with a cross board where they meet and a caster in each corner, and
    # stands them on it, 100 + 70 mm up (B goes with A). The cut list counts the casters and
    # lists the frame's boards. Run again by its name with a taller frame, nothing picked: the
    # same cabinets, now 200 mm up.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600}), select("A Side R"),
        plugin(approval, "cabinet", {"name": "B", "width": 600, "place": "right"}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench"}),
        MEASURE,
        plugin(approval, "cutlist", {}),
        pick(),
        plugin(approval, "base", {"name": "Bench", "frame_height": 100}),
        MEASURE])
    summary, box = results[4]["result"], boxes(results[5])
    assert summary["cabinets"] == ["A", "B"] and summary["casters"] == 4, summary
    assert box["Bench Frame front"] == [-300, -280, 100, 900, -262, 170], box["Bench Frame front"]
    assert box["Bench Frame cross 1"][0] == 291, box["Bench Frame cross 1"]
    assert box["A Side L"][2] == 170 and box["B Side L"][2] == 170, (box["A Side L"], box["B Side L"])
    hardware = {h["item"]: h["qty"] for h in results[6]["result"]["hardware"]}
    assert hardware.get("Caster, locking") == 4, hardware
    parts = [n for p in results[6]["result"]["parts"] for n in p["parts"]]
    assert "Bench Frame front" in parts and "Bench Block 1" in parts, parts
    again = boxes(results[9])
    assert results[8]["result"]["raised"] == {"A": 30, "B": 30}, results[8]["result"]
    assert again["A Side L"][2] == 200 and again["B Side L"][2] == 200, (again["A Side L"], again["B Side L"])
    assert again["Bench Frame front"][5] == 200 and len([n for n in again if n.startswith("Bench Frame front")]) == 1


def test_a_cabinet_that_cannot_go_up_is_refused(approval):
    # B is held to A; a base under B alone cannot lift it (A stays on the floor): the run is
    # refused with a message naming B, so nothing is made.
    error = refused([plugin(approval, "settings", NONE), plugin(approval, "cabinet", {"name": "A", "width": 600}),
                     select("A Side R"), plugin(approval, "cabinet", {"name": "B", "width": 600, "place": "right"}),
                     pick("B Side L"), plugin(approval, "base", {"name": "Bench"})])
    assert "`B` did not go up onto the base" in error, error


def test_a_narrow_run_and_cabinets_at_different_heights(approval):
    # Two 250 mm cabinets side by side, narrower together (500) than deep (560): the frame's
    # long way is its depth, and the joint at x = 0 still gets a cross board, along it.
    # Not linked, B stands 100 mm up (an earlier base, say): each goes to the frame's top.
    up = [{"command": "occurrence.ground", "params": {"occurrence": "B:1", "grounded": False}},
          {"command": "occurrence.move", "params": {"occurrence": "B:1", "translate": [125, 0, 100]}},
          {"command": "occurrence.ground", "params": {"occurrence": "B:1", "grounded": True}}]
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 250, "doors": 1}),
        plugin(approval, "cabinet", {"name": "B", "width": 250, "doors": 1, "place": "origin"}), *up,
        {"command": "occurrence.ground", "params": {"occurrence": "A:1", "grounded": False}},
        {"command": "occurrence.move", "params": {"occurrence": "A:1", "translate": [-125, 0, 0]}},
        {"command": "occurrence.ground", "params": {"occurrence": "A:1", "grounded": True}},
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Cart"}),
        MEASURE])
    summary, box = results[9]["result"], boxes(results[10])
    assert summary["raised"] == {"A": 170, "B": 70}, summary
    assert box["A Side L"][2] == 170 and box["B Side L"][2] == 170, (box["A Side L"], box["B Side L"])
    cross = box["Cart Frame cross 1"]
    assert cross[0] == -9 and cross[3] == 9 and cross[4] - cross[1] == 524, cross  # along the depth, at x = 0


def test_cabinets_back_to_back_of_different_widths_get_boards_that_do_not_cross(approval):
    # #216: A 600 wide, B 800 wide turned round behind it, back to back, both from A's left side
    # (as Along a line places them). The frame's boards and blocks share no volume: the board
    # along the frame at A's right side stops at the board across where A and B meet.
    turned = [{"command": "occurrence.ground", "params": {"occurrence": "B:1", "grounded": False}},
              {"command": "occurrence.move", "params": {"occurrence": "B:1", "to_matrix": [
                  -1, 0, 0, 100, 0, -1, 0, 560, 0, 0, 1, 0]}},
              {"command": "occurrence.ground", "params": {"occurrence": "B:1", "grounded": True}}]
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600}),
        plugin(approval, "cabinet", {"name": "B", "width": 800, "place": "origin"}), *turned,
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Cart"}),
        MEASURE])
    box = boxes(results[7])
    assert box["B Side L"][1] == 280 and box["B Side L"][4] == 840, box["B Side L"]
    frame = {n: b for n, b in box.items() if n.startswith(("Cart Frame", "Cart Block"))}
    names = sorted(frame)
    crossing = [(a, b) for i, a in enumerate(names) for b in names[i + 1:]
                if all(frame[a][k] < frame[b][k + 3] - 0.01 and frame[b][k] < frame[a][k + 3] - 0.01 for k in range(3))]
    assert crossing == [], crossing
    assert box["Cart Frame cross 2"][0] == 291 and box["Cart Frame cross 2"][4] == 271, box["Cart Frame cross 2"]


def test_a_timber_frame_is_bought_by_length(approval):
    # Frame of Timber, 48 x 98 by default: the frame stands 98 tall and 48 across, in softwood
    # timber, and the cabinet goes up by caster plus 98. The cut list buys it in running metres per
    # section, prices it per running metre (`Timber 48x98`), lays out no sheet for it, and lists
    # the caster blocks as pieces of their own size, out of the metres.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600}),
        pick("A Side L"),
        plugin(approval, "base", {"name": "Cart", "frame_material": "timber"}),
        MEASURE,
        setting(approval, {"prices": "Timber 48x98 = 3.5"}),
        plugin(approval, "cutlist", {})])
    box, listed = boxes(results[3]), results[4]["result"]
    assert box["Cart Frame front"] == [-300, -280, 100, 300, -232, 198], box["Cart Frame front"]
    assert box["A Side L"][2] == 198, box["A Side L"]
    timber = {t["part"]: (t["material"], t["thickness"], t["width"]) for t in listed["timber"]}
    assert timber["Cart Frame front"] == ("Softwood timber", 48, 98), timber
    sections = {m["section"]: m["metres"] for m in listed["timber_metres"]}
    assert list(sections) == ["48 x 98 mm"], sections
    blocks = [t for t in listed["timber"] if t.get("note") == "caster block"]
    assert len(blocks) == 4 and all(b["part"].startswith("Cart Block ") for b in blocks), blocks
    lines = {l["item"]: l for l in listed["cost"]["lines"]}
    assert lines["Timber 48x98"]["total"] == round(3.5 * sections["48 x 98 mm"], 2), lines
    assert all(s["material"] != "Softwood timber" for s in listed["sheets"]), listed["sheets"]


def test_a_long_base_has_casters_evenly_spaced(approval):
    # #228: three 1100 mm cabinets, a 3300 mm frame: casters in the corners and two pairs more,
    # evenly spaced (at most 1500 apart), each block moved off the cross board it would stand on,
    # so no two of the frame's boards and blocks share volume (stiffeners included).
    bare = {"width": 1100, "shelves": 0, "doors": 0}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", **bare}), select("A Side R"),
        plugin(approval, "cabinet", {"name": "B", "place": "right", **bare}), select("B Side R"),
        plugin(approval, "cabinet", {"name": "C", "place": "right", **bare}),
        pick("A Side L", "B Side L", "C Side L"),
        plugin(approval, "base", {"name": "Long"}),
        MEASURE])
    assert results[6]["result"]["casters"] == 8, results[6]["result"]
    box = boxes(results[7])
    front = sorted(b[0] for n, b in box.items() if n.startswith("Long Block ") and b[1] < -250)
    assert front == [-532, 559, 1551, 2642], front
    # #229: a stiffener in each stretch between the ends and the cross boards (each about 1100 mm,
    # over the 600 mm spacing), half way
    stiffeners = sorted(b[0] + 9 for n, b in box.items() if n.startswith("Long Frame stiffener"))
    assert stiffeners == [4.5, 1100, 2195.5], stiffeners
    frame = {n: b for n, b in box.items() if n.startswith(("Long Frame", "Long Block"))}
    names = sorted(frame)
    crossing = [(a, b) for i, a in enumerate(names) for b in names[i + 1:]
                if all(frame[a][k] < frame[b][k + 3] - 0.01 and frame[b][k] < frame[a][k + 3] - 0.01 for k in range(3))]
    assert crossing == [], crossing


def test_close_cross_boards_keep_the_casters_clear(approval):
    # #228 review: two rows back to back, staggered (1100, 1100, 1100 in front; 1150, 1050, 1100
    # behind, turned round): cross boards 50 mm apart at x = 550 and 600. The middle block finds a
    # place clear of both, the casters stay within 1500 mm, and nothing overlaps.
    bare = {"shelves": 0, "doors": 0}
    steps = [plugin(approval, "cabinet", {"name": "A1", "width": 1100, **bare}), select("A1 Side R"),
             plugin(approval, "cabinet", {"name": "A2", "width": 1100, "place": "right", **bare}), select("A2 Side R"),
             plugin(approval, "cabinet", {"name": "A3", "width": 1100, "place": "right", **bare})]
    for name, width, x in [("B1", 1150, 25), ("B2", 1050, 1125), ("B3", 1100, 2200)]:
        steps += [plugin(approval, "cabinet", {"name": name, "width": width, "place": "origin", **bare}),
                  {"command": "occurrence.ground", "params": {"occurrence": f"{name}:1", "grounded": False}},
                  {"command": "occurrence.move", "params": {"occurrence": f"{name}:1", "to_matrix": [
                      -1, 0, 0, x, 0, -1, 0, 560, 0, 0, 1, 0]}},
                  {"command": "occurrence.ground", "params": {"occurrence": f"{name}:1", "grounded": True}}]
    steps += [pick(*[f"{c} Side L" for c in ["A1", "A2", "A3", "B1", "B2", "B3"]]),
              plugin(approval, "base", {"name": "Pair"}), MEASURE]
    results = designed(approval, NONE, steps)
    box = boxes(results[-1])
    starts = sorted({b[0] for n, b in box.items() if n.startswith("Pair Block ")})
    assert all(b - a <= 1500 for a, b in zip(starts, starts[1:])), starts
    frame = {n: b for n, b in box.items() if n.startswith(("Pair Frame", "Pair Block"))}
    names = sorted(frame)
    crossing = [(a, b) for i, a in enumerate(names) for b in names[i + 1:]
                if all(frame[a][k] < frame[b][k + 3] - 0.01 and frame[b][k] < frame[a][k + 3] - 0.01 for k in range(3))]
    assert crossing == [], crossing


def test_joints_that_leave_no_room_for_casters_are_refused(approval):
    # #228 review: thirteen 150 mm cabinets in a row under 150 mm timber: the cross boards at their
    # joints touch each other over 1560 mm, with no place for a caster block between the corners,
    # so the base is refused with a message, not made with casters too far apart.
    bare = {"width": 150, "shelves": 0, "doors": 0}
    steps = [plugin(approval, "settings", NONE), plugin(approval, "cabinet", {"name": "N1", **bare})]
    for i in range(2, 14):
        steps += [select(f"N{i - 1} Side R"), plugin(approval, "cabinet", {"name": f"N{i}", "place": "right", **bare})]
    steps += [pick(*[f"N{i} Side L" for i in range(1, 14)]),
              plugin(approval, "base", {"name": "Row", "frame_material": "timber", "timber_thickness": 150})]
    error = refused(steps)
    assert "ne laissent pas de place pour les cales de roulette sous le bâti" in error, error


def test_a_stiffener_on_a_corner_block_is_refused(approval):
    # #229 review: a 600 x 600 cabinet, 150 mm timber, 300 mm Stiffener spacing: the stiffener
    # would stand on the corner blocks, so the base is refused with a word on the spacing.
    error = refused([plugin(approval, "settings", NONE),
                     plugin(approval, "cabinet", {"name": "A", "width": 600, "depth": 600, "shelves": 0, "doors": 0}),
                     pick("A Side L"),
                     plugin(approval, "base", {"name": "Cart", "frame_material": "timber", "timber_thickness": 150,
                                               "stiffener_spacing": 300})])
    assert "stiffener spacing" in error, error


def test_connector_bolts_join_the_cabinets_on_a_base(approval):
    # A and B side by side on a base: four 9 mm holes through A Side R and B Side L, counted once
    # as connector bolts, each counterbored on both sides for a washer. Run again with the cabinets picked the other way round, no hole is cut
    # twice.
    bare = {"width": 600, "shelves": 0, "doors": 0}
    steps = [plugin(approval, "cabinet", {"name": "A", **bare}), select("A Side R"),
             plugin(approval, "cabinet", {"name": "B", "place": "right", **bare}),
             pick("A Side L", "B Side L"), plugin(approval, "base", {"name": "Bench"}),
             pick("B Side L", "A Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE,
             plugin(approval, "cutlist", {})]
    results = designed(approval, NONE, steps)
    assert results[4]["result"]["bolts"] == 4, results[4]["result"]
    measure = results[7]
    for touching, free in (("A Side R", "A Side L"), ("B Side L", "B Side R")):
        # each hole and its counterbore (#260)
        assert cylinders(measure, touching) - cylinders(measure, free) == 8, (touching, cylinders(measure, touching))
    hardware = {h["item"]: h["qty"] for h in results[8]["result"]["hardware"]}
    assert hardware.get("Connector bolt, M6") == 4 and hardware.get("Washer, M6") == 8, hardware


def test_screws_fix_the_cabinets_to_the_frame(approval):
    # A on a base, Plinth No: its bottom rests on the frame's front and back boards, two 4.5 mm
    # holes down through it into each, counted as frame screws. Run again, none is cut twice;
    # run again with 40 mm frame boards, the old holes go and four new ones are cut on their
    # middle lines.
    steps = [plugin(approval, "cabinet", {"name": "A", "width": 600, "shelves": 0, "doors": 0}),
             pick("A Side L"), plugin(approval, "base", {"name": "Bench"}),
             pick("A Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE, plugin(approval, "cutlist", {}),
             pick("A Side L"), plugin(approval, "base", {"name": "Bench", "thickness": 40}), MEASURE,
             plugin(approval, "cutlist", {}), faces("A Bottom"),
             {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}]
    results = designed(approval, NONE, steps)
    assert results[2]["result"]["screws"] == 4, results[2]["result"]
    holes = cylinders(results[5], "A Bottom")
    assert holes >= 4, holes
    hardware = {h["item"]: h["qty"] for h in results[6]["result"]["hardware"]}
    assert hardware.get("Frame screw, 4 x 50 mm") == 4, hardware
    assert cylinders(results[9], "A Bottom") == holes, cylinders(results[9], "A Bottom")
    hardware = {h["item"]: h["qty"] for h in results[10]["result"]["hardware"]}
    assert hardware.get("Frame screw, 4 x 50 mm") == 4, hardware
    # the holes are on the 40 mm boards' middle lines (20 mm in from the front and the back,
    # not 9), and only the four new cuts are left in the timeline
    after = results[10:]
    front, back = boxes(results[9])["Bench Frame front"][1], boxes(results[9])["Bench Frame back"][4]
    # (a face's centroid is of its tessellation: to the millimetre)
    ys = sorted({round(f["centroid"][1]) for f in after[1]["faces"]
                 if abs((f.get("cylinder") or {}).get("radius", 0) - 2.25) < 0.01})
    assert ys == [round(front + 20), round(back - 20)], (ys, front, back)
    cuts = [f["name"] for f in after[2]["timeline"] if " frame screw " in f["name"]]
    assert len(cuts) == 4 and all(f"{round(front + 20, 1):g}" in c or f"{round(back - 20, 1):g}" in c for c in cuts), cuts


def test_cabinets_ride_on_the_base_through_edit_and_a_new_frame(approval):
    # #215: a cabinet Along a line, then a base under it: it is held to the base by a link
    # (`A link`). Edit (a wider cabinet) keeps it on the frame, where before it went back to
    # the line's height; so does Apply settings after the line got longer. Run again with a
    # taller frame, the cabinet goes up with it and is held again.
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Wall line"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1400, 500]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "1200 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {"name": "A", "depth": 400, "place": "line", "line": line}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench"}),
        {"command": "joint.list", "params": {}},
        select("A Side L"), plugin(approval, "edit", {"width": 700}), MEASURE,
        {"command": "parameters.change", "params": {"name": "d1", "expression": "1500 mm"}},
        plugin(approval, "rebuild", {}), MEASURE,
        pick(), plugin(approval, "base", {"name": "Bench", "frame_height": 100}), MEASURE,
        {"command": "joint.list", "params": {}}])
    assert "A link" in [j["name"] for j in results[7]["joints"]], results[7]
    edited = boxes(results[10])
    assert edited["A Side L"][2] == 170 and round(edited["A Side R"][3] - edited["A Side L"][0]) == 700, edited["A Side L"]
    applied = boxes(results[13])
    assert applied["A Side L"][2] == 170, applied["A Side L"]
    taller = boxes(results[16])
    assert taller["A Side L"][2] == 200 and taller["Bench Frame front"][5] == 200, (taller["A Side L"], taller["Bench Frame front"])
    assert "A link" in [j["name"] for j in results[17]["joints"]], results[17]


def test_the_frame_follows_a_resize_on_apply_settings(approval):
    # #198: A, 600 wide, on Bench. Edit makes it 800 wide: the frame stays 600 (it is numeric),
    # and Edit's reply says to make it again. Apply settings, though A has nothing to change,
    # makes Bench again under it: the frame is 800 long and A still stands on it.
    bare = {"width": 600, "shelves": 0, "doors": 0}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", **bare}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench"}),
        select("A Side L"), plugin(approval, "edit", {"width": 800}), MEASURE,
        plugin(approval, "rebuild", {}), MEASURE])
    said = results[4]["result"]
    assert "run Base Bench again" in said.get("base", ""), said
    edited, applied = boxes(results[5]), boxes(results[7])
    front = lambda box: round(box["Bench Frame front"][3] - box["Bench Frame front"][0])
    assert front(edited) == 600 and front(applied) == 800, (edited["Bench Frame front"], applied["Bench Frame front"])
    assert applied["A Side L"][2] == 170, applied["A Side L"]


def test_the_frame_follows_a_resize_of_a_neighbour(approval):
    # #198: B beside A (its link is to A, not to the base), both on Bench. Edit makes B 800
    # wide: the reply still says to make Bench again, and Apply settings with only B picked does.
    bare = {"width": 600, "shelves": 0, "doors": 0}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", **bare}),
        select("A Side R"), plugin(approval, "cabinet", {"name": "B", "place": "right", **bare}),
        pick("A Side L", "B Side L"), plugin(approval, "base", {"name": "Bench"}),
        select("B Side L"), plugin(approval, "edit", {"width": 800}),
        plugin(approval, "rebuild", {"selection": [{"type": "body", "name": "B Side L"}]}), MEASURE])
    said = results[6]["result"]
    assert "run Base Bench again" in said.get("base", ""), said
    front = boxes(results[8])["Bench Frame front"]
    assert round(front[3] - front[0]) == 1400, front


def test_a_base_under_cabinets_along_a_line_follows_the_line(approval):
    # #215 step 2: A along a line from its right end, a base under it. The line grows from
    # 1200 to 1500 mm (its right end moves 300 to the right); Apply settings puts A back on the
    # line and makes the base again under it: both 300 further right, A still on the frame and
    # held to it.
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Wall line"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1400, 500]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "1200 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {"name": "A", "depth": 400, "place": "line", "line": line, "start_at": "right"}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE,
        {"command": "parameters.change", "params": {"name": "d1", "expression": "1500 mm"}},
        plugin(approval, "rebuild", {}), MEASURE, {"command": "joint.list", "params": {}}])
    before, after = boxes(results[7]), boxes(results[10])
    assert after["A Side R"][3] - before["A Side R"][3] == 300, (before["A Side R"], after["A Side R"])
    assert after["Bench Frame front"][3] - before["Bench Frame front"][3] == 300, after["Bench Frame front"]
    assert after["A Side L"][2] == 170, after["A Side L"]
    assert "A link" in [j["name"] for j in results[11]["joints"]], results[11]


def test_a_picked_base_board_edits_that_base_and_adds_cabinets(approval):
    # #239: Bench under A with a 100 mm frame. Then C, apart, and Base run with only its
    # pick field given (a board of Bench and C's side), as the dialog does: the hook fills the rest
    # from Bench's file (its name and its 100 mm frame), and the run adds C to Bench, both 200 up.
    from build import PKG
    face = lambda body: {"type": "face", "body": body, "index": 0}
    bare = {"width": 600, "shelves": 0, "doors": 0}
    raw = {"command": "plugin.run", "params": {"path": str(PKG), "approval": approval, "entry": "base",
           "params": {"selection": [face("Bench Frame front"), face("C Side L")]}}}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", **bare}),
        plugin(approval, "cabinet", {"name": "C", "place": "origin", **bare}),
        {"command": "occurrence.ground", "params": {"occurrence": "C:1", "grounded": False}},
        {"command": "occurrence.move", "params": {"occurrence": "C:1", "translate": [600, 0, 0]}},
        {"command": "occurrence.ground", "params": {"occurrence": "C:1", "grounded": True}},
        pick("A Side L"),
        plugin(approval, "base", {"name": "Bench", "frame_height": 100}),
        pick(),
        raw,
        MEASURE])
    summary, box = results[8]["result"], boxes(results[9])
    assert summary["cabinets"] == ["A", "C"], summary
    assert box["A Side L"][2] == 200 and box["C Side L"][2] == 200, (box["A Side L"], box["C Side L"])
    assert box["Bench Frame front"][3] - box["Bench Frame front"][0] == 1200, box["Bench Frame front"]


def test_a_base_under_eight_cabinets(approval):
    # #239: a long job, so eight cabinets in a row (past the 256 host calls of an ordinary run)
    # get their base, bolts and screws.
    bare = {"width": 600, "shelves": 0, "doors": 0}
    steps = [plugin(approval, "cabinet", {"name": "C1", **bare})]
    for i in range(2, 9):
        steps += [select(f"C{i - 1} Side R"), plugin(approval, "cabinet", {"name": f"C{i}", "place": "right", **bare})]
    steps += [pick(*[f"C{i} Side L" for i in range(1, 9)]), plugin(approval, "base", {"name": "Long"})]
    summary = designed(approval, NONE, steps)[-1]["result"]
    assert len(summary["cabinets"]) == 8 and summary["bolts"] == 28, summary


def test_cabinets_with_a_plinth_lose_it_on_the_base(approval):
    # #281: A on a plinth board, B with notched sides beside it. Base builds both again
    # with Plinth No before lifting them: no plinth board or notch is left, their bottoms rest
    # on the frame (170 mm up) and get frame screws. Apply settings with another plinth height
    # and type afterwards gives neither a plinth back; a run again changes nothing more.
    timeline = {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "plinth": 100}), select("A Side R"),
        plugin(approval, "cabinet", {"name": "B", "width": 600, "plinth": 100, "plinth_type": "notch",
                                     "place": "right"}),
        pick("A Side L", "B Side L"), plugin(approval, "base", {"name": "Bench"}),
        MEASURE, timeline,
        setting(approval, {"plinth": 120, "plinth_type": "legs"}), plugin(approval, "rebuild", {}),
        MEASURE, timeline,
        pick("A Side L", "B Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE])
    box = boxes(results[5])
    assert not [n for n in box if " Plinth" in n or " Leg " in n], sorted(box)
    names = [f["name"] for f in results[6]["timeline"]]
    assert not [n for n in names if " notch" in n], [n for n in names if " notch" in n]
    for cabinet in "AB":
        assert box[f"{cabinet} Bottom"][2] == 170 and box[f"{cabinet} Side L"][2] == 170, box[f"{cabinet} Bottom"]
        assert [n for n in names if n.startswith(f"{cabinet} Bottom frame screw ")], names
    applied = results[7]["result"]
    assert all("plinth" not in c for c in applied["changed"].values()), applied
    after, names = boxes(results[8]), [f["name"] for f in results[9]["timeline"]]
    assert not [n for n in after if " Plinth" in n or " Leg " in n], sorted(after)
    assert not [n for n in names if " notch" in n] and after["A Bottom"][2] == 170, after["A Bottom"]
    assert boxes(results[12]) == after, "a run again changes nothing"


def test_a_base_on_feet_or_a_riser_on_the_floor(approval):
    # #263: Under the frame Feet: four adjustable legs in the casters' places, 100 mm high, the
    # cabinet 170 up and the cut list counting the legs. Made again as None: a riser on the floor,
    # no blocks, legs or casters, the cabinet 70 up on the frame.
    bare = {"width": 600, "shelves": 0, "doors": 0}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", **bare}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "feet"}), MEASURE,
        plugin(approval, "cutlist", {}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "none"}), MEASURE])
    feet, riser = boxes(results[3]), boxes(results[7])
    assert sorted(n for n in feet if " Leg " in n) == [f"Bench Leg {n}" for n in range(1, 5)], list(feet)
    assert not any(" Caster " in n for n in feet), list(feet)
    assert feet["A Side L"][2] == 170 and feet["Bench Leg 1"][2] == 0, (feet["A Side L"], feet["Bench Leg 1"])
    hardware = {h["item"]: h["qty"] for h in results[4]["result"]["hardware"]}
    assert hardware.get("Adjustable leg") == 4 and "Caster, locking" not in hardware, hardware
    assert riser["Bench Frame front"][2] == 0 and riser["A Side L"][2] == 70, (riser["Bench Frame front"], riser["A Side L"])
    assert not any(w in n for n in riser for w in (" Leg ", " Caster ", " Block ")), list(riser)


def test_a_toe_recess_with_kick_boards(approval):
    # #302: A (doors, white melamine) on a Base on feet, 75 mm back at the front and 50 at the
    # left end: the frame stands back behind 6 mm kick boards in the doors' material, down to the
    # floor and up to the frame's top; the right end (at a wall) has none. The cut list lists them.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 800, "doors": 2, "material": "White melamine"}),
        pick("A Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "feet", "setback": 75, "setback_left": 50,
                                  "kick": "yes", "kick_thickness": 6}),
        MEASURE, plugin(approval, "cutlist", {})])
    box = boxes(results[3])
    side, right = box["A Side L"], box["A Side R"]
    kick, end = box["Bench Kick front"], box["Bench Kick left"]
    assert "Bench Kick right" not in box, sorted(box)
    assert kick[1] == side[1] + 75 and kick[4] == side[1] + 81, (kick, side)
    assert kick[0] == side[0] + 50 and kick[3] == right[3], (kick, side, right)
    assert kick[2] == 0 and kick[5] == 170 and end[0] == side[0] + 50 and end[3] == side[0] + 56, (kick, end)
    assert box["Bench Frame front"][1] == side[1] + 81, box["Bench Frame front"]
    assert box["A Side L"][2] == 170, box["A Side L"]
    material = {b["name"]: b.get("material") for b in results[3]["bodies"]}
    assert material["Bench Kick front"] == "White melamine" != material["Bench Frame front"], material
    parts = [n for p in results[4]["result"]["parts"] for n in p["parts"]]
    assert "Bench Kick front" in parts and "Bench Kick left" in parts, parts


def test_a_wide_turned_cabinet_at_the_end_of_back_to_back_runs(approval):
    # #296: A and B back to back (600 x 560 each), C (1120 wide) turned a quarter across their
    # end. The board along the back-to-back line carries on under C's middle, to the frame's far
    # end, in pieces between the boards across; nothing crosses.
    def place(name, matrix):
        return [{"command": "occurrence.ground", "params": {"occurrence": f"{name}:1", "grounded": False}},
                {"command": "occurrence.move", "params": {"occurrence": f"{name}:1", "to_matrix": matrix}},
                {"command": "occurrence.ground", "params": {"occurrence": f"{name}:1", "grounded": True}}]
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "shelves": 0, "doors": 0}),
        plugin(approval, "cabinet", {"name": "B", "width": 600, "shelves": 0, "doors": 0, "place": "origin"}),
        *place("B", [-1, 0, 0, 0, 0, -1, 0, 560, 0, 0, 1, 0]),
        plugin(approval, "cabinet", {"name": "C", "width": 1120, "shelves": 0, "doors": 0, "place": "origin"}),
        *place("C", [0, -1, 0, 580, 1, 0, 0, 280, 0, 0, 1, 0]),
        pick("A Side L", "B Side L", "C Side L"),
        plugin(approval, "base", {"name": "Cart"}),
        MEASURE])
    box = boxes(results[11])
    assert box["C Side L"][0] == 300 and box["C Side R"][4] == 840, (box["C Side L"], box["C Side R"])
    frame = {n: b for n, b in box.items() if n.startswith(("Cart Frame", "Cart Block"))}
    names = sorted(frame)
    crossing = [(a, b) for i, a in enumerate(names) for b in names[i + 1:]
                if all(frame[a][k] < frame[b][k + 3] - 0.01 and frame[b][k] < frame[a][k + 3] - 0.01 for k in range(3))]
    assert crossing == [], crossing
    along = sorted(b for n, b in frame.items() if " cross " in n and b[1] == 271 and b[4] == 289)
    assert along and along[0][0] == -282 and along[-1][3] == 842, along
    assert any(b[0] > 300 for b in along), along


def test_the_frame_is_joined_and_counted(approval):
    # #292, #365: under a 600 x 560 cabinet the frame's two ends go into the front and back by
    # pocket screws and each corner block into the boards beside it by dowels, two up each 70 mm
    # joint: 8 pocket screws and 16 dowels in the cut list, in boards and in timber alike.
    bare = {"width": 600, "shelves": 0, "doors": 0}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", **bare}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE, plugin(approval, "cutlist", {}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "frame_material": "timber"}),
        plugin(approval, "cutlist", {})])
    # the front: four pocket screws' pilots and four dowels; an end: two pockets with their
    # pilots at each joint and four dowels
    assert cylinders(results[3], "Bench Frame front") == 8, cylinders(results[3], "Bench Frame front")
    assert cylinders(results[3], "Bench Frame left") == 12, cylinders(results[3], "Bench Frame left")
    for i in (4, 7):
        hardware = {h["item"]: h["qty"] for h in results[i]["result"]["hardware"]}
        assert hardware.get("Pocket screw, 32 mm") == 8 and "Screw, 4 x 50 mm" not in hardware, hardware
        assert sum(q for item, q in hardware.items() if item.startswith("Dowel,")) == 16, hardware


def test_a_board_frame_shows_no_fastener_on_its_outside(approval):
    # #365: a board frame under two 600 mm cabinets is pocket-screwed from its inside: the cut
    # list has pocket screws and no screws, and every hole in Frame front, Frame left and Frame
    # right stays clear of the board's outer face: that face is whole, as big as the board.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "shelves": 0, "doors": 0}), select("A Side R"),
        plugin(approval, "cabinet", {"name": "B", "width": 600, "shelves": 0, "doors": 0, "place": "right"}),
        pick("A Side L", "B Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE,
        plugin(approval, "cutlist", {}),
        faces("Bench Frame front"), faces("Bench Frame left"), faces("Bench Frame right")])
    hardware = {h["item"]: h["qty"] for h in results[6]["result"]["hardware"]}
    assert hardware.get("Pocket screw, 32 mm", 0) > 0 and "Screw, 4 x 50 mm" not in hardware, hardware
    box = boxes(results[5])
    for i, (part, normal) in enumerate([("front", [0, -1, 0]), ("left", [-1, 0, 0]), ("right", [1, 0, 0])]):
        b = box[f"Bench Frame {part}"]
        whole = (b[3] - b[0] if part == "front" else b[4] - b[1]) * (b[5] - b[2])
        outer = [f for f in results[7 + i]["faces"] if f.get("plane_normal") == normal]
        assert len(outer) == 1 and abs(outer[0]["area"] - whole) < 0.5, (part, whole, outer)


def test_a_base_keeps_the_overall_height(approval):
    # #303: A, 900 tall, on a riser 100 mm high (Keep overall height, the default off casters):
    # its top stays at 900, the cabinet now 800; so after Apply settings, and a run again with a
    # 150 mm frame keeps it there (750). On casters, No by default: the top goes up.
    # A cabinet that is not in a run keeps a number for its height, not an expression (#332).
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "none", "frame_height": 100}),
        MEASURE, plugin(approval, "rebuild", {}), MEASURE,
        pick(), plugin(approval, "base", {"name": "Bench", "under": "none", "frame_height": 150}), MEASURE,
        plugin(approval, "cabinet", {"name": "B", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        pick("B Side L"), plugin(approval, "base", {"name": "Cart"}), MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    for i, low in ((3, 100), (5, 100), (8, 150)):
        side = boxes(results[i])["A Side L"]
        assert side[2] == low and side[5] == 900, (i, side)
    assert boxes(results[12])["B Side L"][5] == 1070, boxes(results[12])["B Side L"]
    params = {p["name"]: p.get("expression") for p in results[13]["params"]}
    assert params["A_height"] == "750 mm", params["A_height"]
    assert params["B_height"] == "900 mm", params["B_height"]


def test_a_base_keeps_the_users_own_expression(approval):
    # #346: A's height carries an expression the user wrote (`Tall - 100 mm`): a base with Keep
    # overall height lowers the height, and the expression follows it, less the lift. Tall made
    # 1200: the cabinet is 930 tall on the base, its top at 1100.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        {"command": "parameters.add", "params": {"name": "Tall", "expression": "1000 mm"}},
        {"command": "parameters.change", "params": {"name": "A_height", "expression": "Tall - 100 mm"}},
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "parameters.change", "params": {"name": "Tall", "expression": "1200 mm"}},
        plugin(approval, "rebuild", {}), MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    side = boxes(results[5])["A Side L"]
    assert side[2] == 170 and side[5] == 900, side
    params = {p["name"]: p.get("expression") for p in results[-1]["params"]}
    assert params["A_height"] == "Tall - 100 mm - 170 mm", params["A_height"]
    side = boxes(results[-2])["A Side L"]
    assert side[2] == 170 and side[5] == 1100, side


def test_a_base_keeps_the_height_of_an_expression_the_app_folded(approval):
    # #346: the expression the design has was rewritten — the terms folded into one, so
    # `Tall - 100 mm - 170 mm` came back as `Tall - 270 mm` — and the plugin's own term cannot
    # be told from the user's own. The expression is derived from the height the cabinet was
    # made with: the base lifts by 180 now, so the cabinet is 720 tall on it, its top at 900.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        {"command": "parameters.add", "params": {"name": "Tall", "expression": "1000 mm"}},
        {"command": "parameters.change", "params": {"name": "A_height", "expression": "Tall - 100 mm"}},
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        # the terms of the expression the plugin wrote, folded into one
        {"command": "parameters.change", "params": {"name": "A_height", "expression": "Tall - 270 mm"}},
        pick(), plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes",
                                          "caster_height": 110}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    side = boxes(results[5])["A Side L"]
    assert side[2] == 170 and side[5] == 900, side
    params = {p["name"]: p.get("expression") for p in results[-1]["params"]}
    assert params["A_height"] == "Tall - 100 mm - 180 mm", params["A_height"]
    side = boxes(results[-2])["A Side L"]
    assert side[2] == 180 and side[5] == 900, side


def test_a_base_keeps_an_expression_over_the_runs_parameter(approval):
    # #346: the run's vocabulary is the shared parameter's name (`Run_A_height`): that is the
    # run's, not the user's. An expression over it is the user's own, and is kept like any
    # other: B is 100 mm taller than the run, and a base with Keep overall height lowers the
    # expression, not the number. The run moves and B follows it.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right"}),
        {"command": "parameters.change",
         "params": {"name": "B_height", "expression": "Run_A_height + 100 mm"}},
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "parameters.change", "params": {"changes": {"Run_A_height": "950 mm"}}},
        plugin(approval, "rebuild", {}), MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[-1]["params"]}
    assert params["B_height"] == "Run_A_height + 100 mm - 170 mm", params["B_height"]
    assert params["A_height"] == "Run_A_height - 170 mm", params["A_height"]
    side = boxes(results[6])["B Side L"]
    assert side[2] == 170 and side[5] == 1000, side
    # the run moves: B follows it, 100 mm taller than A
    side = boxes(results[-2])["B Side L"]
    assert side[2] == 170 and side[5] == 1050, side
    assert boxes(results[-2])["A Side L"][5] == 950, boxes(results[-2])["A Side L"]


def test_height_from_a_line_on_a_base_is_floor_to_top(approval):
    # #293: Height from a 900 mm line, then a riser 100 mm high: the top at 900 (the cabinet 800,
    # its height the line less 100), after Apply settings too, and the line made 1000 takes it
    # to 1000.
    along = {"place": "line", "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
             "height_line": [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}], "depth": 400}
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Floor"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1400, 500]]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Top"}},
        {"command": "sketch.line", "params": {"points": [[0, 2000], [900, 2000]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "900 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {**along, "name": "A", "width": 600, "shelves": 0, "doors": 0}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "none", "frame_height": 100}),
        MEASURE, plugin(approval, "rebuild", {}), MEASURE,
        {"command": "parameters.change", "params": {"name": "Top_l1", "expression": "1000 mm"}},
        MEASURE])
    for i, top in ((10, 900), (12, 900), (14, 1000)):
        side = boxes(results[i])["A Side L"]
        assert side[2] == 100 and side[5] == top, (i, side)


def test_keeping_the_height_counts_the_worktop(approval):
    # #303: A, 900 tall, under a 38 mm worktop, then a 100 mm riser keeping the overall height:
    # the box is lower by the lift and the worktop's thickness (762), and the worktop is made
    # again on it, its top at 900, as typed for the finished height. Run again with No, both go
    # back up.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        pick("A Side L"), plugin(approval, "worktop", {"front_overhang": 0}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "under": "none", "frame_height": 100}),
        MEASURE,
        pick(), plugin(approval, "base", {"name": "Bench", "under": "none", "frame_height": 100, "keep_height": "no"}),
        MEASURE])
    box = boxes(results[5])
    top = box["Worktop"]
    assert box["A Side L"][2] == 100 and box["A Side L"][5] == 862, box["A Side L"]
    assert top[2] == 862 and top[5] == 900, top
    # run again with No: A gets its 900 back, its top at 1000, and the worktop goes up onto it
    box = boxes(results[8])
    assert box["A Side L"][5] == 1000 and box["Worktop"][2] == 1000, (box["A Side L"], box["Worktop"])


def test_a_turned_end_cabinet_along_a_side_stays_on_apply_settings(approval):
    # A bench: A and B back to back along a line, C turned across their end along the bottom
    # edge of A's Side L, a base under all three, then Apply settings. A cabinet built again
    # renumbers its edges, so a remembered edge index can name another edge (the user's C read
    # one inside A and B and seemed deleted): here the pick has the index of the side's front
    # bottom edge, across it, with the point on its outer bottom one, and Apply settings with
    # dowels cuts A's side again. C keeps the edge by its place on the side (the base lifted A
    # since): it stands at A's foot, across both, before and after.
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    sketch = [{"command": "sketch.create", "params": {"plane": "XY", "name": "Line"}},
              {"command": "sketch.line", "params": {"points": [[0, 0], [1400, 0]]}},
              {"command": "sketch.finish", "params": {}}]
    a = plugin(approval, "cabinet", {"name": "A", "width": 700, "place": "line", "line": line})
    edges = designed(approval, NONE, [*sketch, a, {"command": "model.edges", "params": {"body": "A Side L"}}])[-1]
    # A faces -Y, its Side L at x = 0: the outer face's bottom edge (along Y), and the front's
    floor = [e for e in edges["edges"] if e["start"][2] == e["end"][2] == 0]
    outer = next(e for e in floor if e["start"][0] == e["end"][0] == 0)
    front = min((e for e in floor if e["start"][1] == e["end"][1]), key=lambda e: e["mid"][1])
    side = [{"type": "edge", "body": "A Side L", "index": front["index"], "point": outer["mid"]}]
    results = designed(approval, NONE, [
        *sketch, a,
        plugin(approval, "cabinet", {"name": "B", "width": 700, "place": "line", "line": line,
                                     "faces": "flip", "start_at": "right"}),
        plugin(approval, "cabinet", {"name": "C", "width": 1120, "place": "line", "line": side, "start_at": "right"}),
        pick("A Side L", "B Side L", "C Side L"), plugin(approval, "base", {"name": "Bench"}), MEASURE,
        setting(approval, {"joints": "dowels"}), plugin(approval, "rebuild", {}), MEASURE])
    before, after = boxes(results[8]), boxes(results[10])
    # C faces -X, its back on x = 0, from y = -560 across both to 560, on the frame with A
    assert before["C Side R"][:3] == [-560, -560, before["A Side L"][2]] and before["C Side L"][4] == 560, (before["C Side L"], before["C Side R"])
    assert after["C Side L"] == before["C Side L"] and after["C Side R"] == before["C Side R"], (after["C Side L"], after["C Side R"])


def test_a_cabinet_along_a_side_follows_it_when_that_cabinet_moves(approval):
    # C along the bottom edge of A's Side L (its pick's index names another edge, as after a
    # rebuild); A along a dimensioned line from its right end. The line grows 200: Apply
    # settings moves A 200 along it, and C finds its edge by its place on A's side, not where it
    # was picked, so it goes the 200 with it.
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    sketch = [{"command": "sketch.create", "params": {"plane": "XY", "name": "Line"}},
              {"command": "sketch.line", "params": {"points": [[0, 0], [1400, 0]]}},
              {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "1400 mm"}},
              {"command": "sketch.finish", "params": {}}]
    a = plugin(approval, "cabinet", {"name": "A", "width": 700, "place": "line", "line": line, "start_at": "right"})
    edges = designed(approval, NONE, [*sketch, a, {"command": "model.edges", "params": {"body": "A Side L"}}])[-1]
    # A faces -Y from x = 700: its Side L's outer bottom edge (along Y), and the front's
    floor = [e for e in edges["edges"] if e["start"][2] == e["end"][2] == 0]
    outer = next(e for e in floor if e["start"][0] == e["end"][0] == 700)
    front = min((e for e in floor if e["start"][1] == e["end"][1]), key=lambda e: e["mid"][1])
    side = [{"type": "edge", "body": "A Side L", "index": front["index"], "point": outer["mid"]}]
    results = designed(approval, NONE, [
        *sketch, a,
        plugin(approval, "cabinet", {"name": "C", "width": 1120, "place": "line", "line": side, "start_at": "right"}),
        MEASURE,
        {"command": "parameters.change", "params": {"name": "d1", "expression": "1600 mm"}},
        plugin(approval, "rebuild", {}), MEASURE])
    before, after = boxes(results[6]), boxes(results[9])
    # C faces -X, its back on A's side at x = 700
    assert before["C Side R"][3] == 700 and before["C Side R"][1] == -560, before["C Side R"]
    assert after["A Side L"][0] - before["A Side L"][0] == 200, after["A Side L"]
    moved = [round(x - y) for x, y in zip(after["C Side R"], before["C Side R"])]
    assert moved == [200, 0, 0, 200, 0, 0], (before["C Side R"], after["C Side R"])


def test_a_picked_base_board_edits_the_base_under_a_worktop(approval):
    # With a worktop over the cabinets, Base run with a board of the base picked (as the dialog
    # does, Preview too) makes the worktop again from what it remembers, not from that pick.
    from build import PKG
    face = lambda body: {"type": "face", "body": body, "index": 0}
    raw = {"command": "plugin.run", "params": {"path": str(PKG), "approval": approval, "entry": "base",
           "params": {"selection": [face("Bench Frame front")], "frame_height": 120}}}
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "shelves": 0, "doors": 0}),
        pick("A Side L"), plugin(approval, "base", {"name": "Bench", "frame_height": 100}),
        pick("A Top"), plugin(approval, "worktop"),
        pick("Bench Frame front"), raw, pick(), MEASURE])
    assert results[6]["result"]["cabinets"] == ["A"], results[6]
    box = boxes(results[8])
    assert box["A Side L"][2] == 220 and box["Worktop"][2] == box["A Top"][5], (box["A Side L"], box["Worktop"])


def test_a_deleted_base_does_not_fail_apply_settings(approval):
    # #359: A on a base that keeps the overall height (the base's lift: 100 casters and 70
    # frame), then the base's component deleted: A still notes the base, and Apply settings
    # must not ask the app for the metadata of a component that is gone (the app keeps the
    # first failed command of a run and fails the whole run at the end). The run goes
    # through, and A is built as if there were no base: the base's height is not taken off
    # it, so it is 900 tall again, where it stands.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        pick("A Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "component.delete", "params": {"component": "Bench"}},
        plugin(approval, "rebuild", {}),
        MEASURE])
    assert results[5]["result"]["applied"] == ["A"], results[5]
    box = boxes(results[3])
    assert box["A Side L"][2] == 170 and box["A Side L"][5] == 900, box["A Side L"]
    box = boxes(results[6])
    assert box["A Side L"][2] == 170 and box["A Side L"][5] == 1070, box["A Side L"]


def test_a_deleted_base_does_not_fail_edit(approval):
    # #359: the same with Edit: the cabinet is edited after its base's component was deleted,
    # and the run goes through; the cabinet is built as if there were no base, so the base's
    # height is not taken off it.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "width": 600, "height": 900, "shelves": 0, "doors": 0}),
        pick("A Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "component.delete", "params": {"component": "Bench"}},
        pick("A Side L"),
        plugin(approval, "edit", {"shelves": 1}),
        MEASURE])
    assert results[6]["result"]["edited"], results[6]
    box = boxes(results[3])
    assert box["A Side L"][2] == 170 and box["A Side L"][5] == 900, box["A Side L"]
    box = boxes(results[7])
    assert box["A Side L"][2] == 170 and box["A Side L"][5] == 1070, box["A Side L"]
    assert "A Shelf 1" in box, sorted(box)
