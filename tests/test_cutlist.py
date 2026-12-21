"""Saving the cut list as a file, in a folder approved at install."""
import zipfile

from helpers import *


def test_a_board_turned_in_its_sketch(approval):
    # issue 39: a 150 x 800 rectangle drawn at 15 degrees and extruded 18 mm, listed as its
    # bounding box. The board is named as a cabinet's shelf, so it is one of ours (#334).
    board = [{"command": "sketch.create", "params": {"plane": "XY"}},
             {"command": "sketch.rectangle.three_point",
              "params": {"p0": [0, 0], "p1": [772.741, 207.055], "p2": [733.918, 351.944]}},
             {"command": "sketch.finish", "params": {}},
             {"command": "solid.extrude", "params": {"distance": "18 mm", "name": "Cabinet Shelf 1",
                                                    "body_name": "Cabinet Shelf 1"}}]
    parts = cli([plugin(approval, "cabinet", {"shelves": 0})] + board + [plugin(approval, "cutlist")])[-1]["result"]["parts"]
    # the cabinet's boards and the turned one, and nothing else
    assert sorted(n for p in parts for n in p["parts"]) == ["Cabinet Back", "Cabinet Bottom",
                                                             "Cabinet Shelf 1", "Cabinet Side L",
                                                             "Cabinet Side R", "Cabinet Top"], parts
    shelf = next(p for p in parts if "Cabinet Shelf 1" in p["parts"])
    assert (shelf["length"], shelf["width"], shelf["thickness"]) == (800.0, 150.0, 18.0), shelf


def test_only_our_own_parts_are_boards(approval):
    # #334: a plain box body, not made by Woodwork (a stand-in for a table saw), is not listed.
    # A cabinet's parts and a base's boards are.
    saw = {"command": "solid.box", "params": {"length": "300 mm", "width": "200 mm", "height": "18 mm",
           "corner": [1000, 0, 0], "name": "Table saw", "body_name": "Table saw"}}
    # a worktop you drew yourself is in the list when its name starts with `Worktop` (#340):
    # the same rule brings back the worktops made under v0.6.0 or earlier, which the plugin
    # wrote no file for.
    top = {"command": "solid.box", "params": {"length": "1000 mm", "width": "600 mm", "height": "38 mm",
           "corner": [2000, 0, 0], "name": "Worktop", "body_name": "Worktop"}}
    results = cli([plugin(approval, "cabinet", {"name": "A"}),
                   pick("A Side L"), plugin(approval, "base", {"name": "Bench"}),
                   saw, top,
                   plugin(approval, "cutlist")])
    listed = results[-1]["result"]
    parts = [n for p in listed["parts"] for n in p["parts"]]
    assert "Table saw" not in parts, parts
    assert "A Side L" in parts and "Bench Frame front" in parts, parts
    assert "Table saw" not in listed["csv"], listed["csv"]
    assert listed["boards"] == len(parts), listed["boards"]
    # the worktop you drew is a board, and bought to length
    assert "Worktop" in parts, parts
    assert [w["part"] for w in listed["worktops"]] == ["Worktop"], listed["worktops"]
    # and the body left out is named, so nothing disappears without notice (#340)
    assert listed["left_out"] == ["Table saw"], listed["left_out"]
    assert "Table saw" in listed["message"], listed["message"]


def test_a_handle_of_your_own_is_not_hardware(approval):
    # #334: the hardware list is Woodwork's own. With no cabinet named, the old fallback kept
    # every feature, so a body you drew beside a worktop alone still bought a pull.
    front = [{"command": "solid.box", "params": {"length": "596 mm", "width": "18 mm", "height": "318 mm",
              "corner": [1000, 0, 0], "name": "Fridge Front handle 1", "body_name": "Fridge Front"}},
             {"command": "solid.box", "params": {"length": "596 mm", "width": "18 mm", "height": "318 mm",
              "corner": [1000, 400, 0], "name": "Fridge Front handle 2", "body_name": "Fridge Front 2"}}]
    top = {"command": "solid.box", "params": {"length": "1000 mm", "width": "600 mm", "height": "38 mm",
           "corner": [2000, 0, 0], "name": "Worktop", "body_name": "Worktop"}}
    pulls = lambda listed: next((h for h in listed["hardware"] if h["item"] == "Pull, 128 mm"), None)
    # a worktop alone: the body you drew is not one of ours, so its two handles buy nothing
    listed = cli([top, *front, plugin(approval, "cutlist")])[-1]["result"]
    assert listed["left_out"] == ["Fridge Front", "Fridge Front 2"], listed["left_out"]
    assert pulls(listed) is None, listed["hardware"]
    # beside a cabinet, whose own pull is counted, the body you drew adds none
    listed = cli([plugin(approval, "cabinet", {"name": "A", "doors": 1, "door_handles": "pull"}),
                  *front, plugin(approval, "cutlist")])[-1]["result"]
    assert pulls(listed)["qty"] == 1, listed["hardware"]


def test_a_design_with_only_the_users_own_bodies_names_them(approval):
    # #340: a design with none of Woodwork's own boards has no boards to list, but the reply
    # names the bodies it left out, so that nothing disappears without notice.
    saw = {"command": "solid.box", "params": {"length": "300 mm", "width": "200 mm", "height": "18 mm",
           "corner": [1000, 0, 0], "name": "Table saw", "body_name": "Table saw"}}
    listed = cli([saw, plugin(approval, "cutlist")])[-1]["result"]
    assert listed["boards"] == 0, listed
    assert listed["parts"] == [], listed["parts"]
    assert listed["left_out"] == ["Table saw"], listed["left_out"]
    assert "Table saw" in listed["message"], listed["message"]


def test_an_old_worktop_without_its_file_is_still_a_board(approval):
    # #340: the plugin writes a file for a worktop, so a worktop made under v0.6.0 or earlier
    # has none, and it dropped out of the cut list, of the bought-to-length list and of the
    # cost. A body whose name starts with `Worktop` is a worktop board all the same.
    saved = ROOT / "dist" / "old-worktop.sc"
    cli([plugin(approval, "cabinet", {"name": "A"}), pick("A Top"), plugin(approval, "worktop", {})],
        "--save", str(saved))
    # the same design without the file the plugin wrote for the worktop: a worktop of v0.6.0
    # or before
    old = ROOT / "dist" / "old-worktop-no-file.sc"
    with zipfile.ZipFile(saved) as src, zipfile.ZipFile(old, "w") as dst:
        for item in src.infolist():
            if "blobs/worktop/" not in item.filename:
                dst.writestr(item, src.read(item.filename))
    with zipfile.ZipFile(old) as z:
        assert not [n for n in z.namelist() if "blobs/worktop/" in n], z.namelist()
    # the worktop is in the list with the file the plugin wrote for it and without it (#340):
    # the one without it first, as that is the case the fix is about
    for design in (old, saved):
        listed = cli([plugin(approval, "cutlist")], "--in", str(design))[-1]["result"]
        parts = [n for p in listed["parts"] for n in p["parts"]]
        assert "Worktop" in parts, parts
        assert [w["part"] for w in listed["worktops"]] == ["Worktop"], listed["worktops"]
        assert listed["worktop_stock"], listed["worktop_stock"]
        assert listed["left_out"] == [], listed["left_out"]


def test_saved_as_a_file(approval):
    # A profile of its own, so installing with an approved folder leaves the user's SolidCraft alone.
    folder = ROOT / "dist" / "cutlists"
    with own_profile(folder) as install:
        grant = {"name": "cutlists", "path": str(folder), "read": False, "write": True}
        install["params"]["approve"]["folders"].append(grant)
        cabinet = plugin(approval, "cabinet", {})
        # a worktop over it, bought to length: not laid out on sheets
        worktop = [pick("Cabinet Top"), plugin(approval, "worktop", {})]
        results = cli([install, cabinet, *worktop, plugin(approval, "cutlist", {"file": "My kitchen", "format": "csv"}), plugin(approval, "cutlist"),
                       plugin(approval, "cutlist", {"file": "My kitchen"}), plugin(approval, "cutlist", {"file": "Plain", "diagrams": "no"}),
                       plugin(approval, "cutlist", {"file": "Stickers", "format": "labels"})])
        saved, shown = results[4]["result"], results[5]["result"]
        assert saved["saved"] == "My kitchen.csv" and "saved" not in shown, (saved.get("saved"), shown.get("saved"))
        assert results[6]["result"]["saved"] == "My kitchen.pdf"
        assert sorted(p.name for p in folder.iterdir()) == ["My kitchen.csv", "My kitchen.pdf", "Plain.pdf", "Stickers.pdf"]
        pdf = (folder / "My kitchen.pdf").read_bytes()
        assert pdf.startswith(b"%PDF-") and pdf.endswith(b"%%EOF\n") and b"Cabinet Side L" in pdf
        assert (folder / "My kitchen.csv").read_text(encoding="utf-8") == saved["csv"] == shown["csv"]
        # The sheets to buy are the cutting layouts', and the PDF draws them on a page of their own.
        assert sum(s["sheets"] for s in shown["sheets"]) == len(shown["layouts"]) >= 2, shown["sheets"]
        assert shown["layout_units"] == "mm" and shown["oversize"] == [] and shown["sheet_mm"] == [2440, 1220]
        assert [(w["part"], w["length"], w["width"], w["thickness"]) for w in shown["worktops"]] == [("Worktop", 600, 600, 38)], shown["worktops"]
        assert all(p["part"] != "Worktop" for layout in shown["layouts"] for p in layout["parts"])
        assert all(s["thickness"] != 38 for s in shown["sheets"]), shown["sheets"]
        side = next(p for layout in shown["layouts"] for p in layout["parts"] if p["part"] == "Cabinet Side L")
        assert {side["w"], side["h"]} == {720, 560} and side["x"] >= shown["trim_mm"] and side["y"] >= shown["trim_mm"], side
        plain = (folder / "Plain.pdf").read_bytes()
        pages = lambda pdf: pdf.count(b"/Type /Page ")
        assert b"(Plans de travail, achet\xe9s \xe0 la longueur)" in pdf and b"(Plans de d\xe9coupe)" in pdf and b"panneau 1 sur 1" in pdf and b"Plans de d\xe9coupe" not in plain
        assert pages(pdf) > pages(plain), (pages(pdf), pages(plain))
        # The furniture drawn first: the overview, then the exploded view numbered as the list.
        assert pdf.index(b"Vue d'ensemble") < pdf.index(b"Vue \xe9clat\xe9e") < pdf.index(b"Liste de d\xe9bit"), pdf[:200]
        # Labels: one per board, in the order of the cutting diagrams, then the worktop on no sheet.
        labels = (folder / "Stickers.pdf").read_bytes()
        assert results[8]["result"]["saved"] == "Stickers.pdf" and labels.endswith(b"%%EOF\n")
        on_sheets = [p["part"] for layout in shown["layouts"] for p in layout["parts"]]
        assert labels.count(b", panneau ") == len(on_sheets) and b"(achet\xe9 \xe0 la longueur)" in labels
        assert labels.count(b"0.6 w ") == shown["boards"] == len(on_sheets) + 1, shown["boards"]
        assert pages(labels) == -(-shown["boards"] // 24)
        assert labels.index(f"({on_sheets[0]})".encode()) < labels.index(b"(Worktop)")


def test_banding_and_grain(approval):
    # Birch plywood (grained), lower than deep, with an open door; and a narrow cabinet turned a
    # quarter, whose shelf's grain still runs along the cabinet's width.
    birch = {"height": 500, "plinth": 100, "doors": 1, "shelves": 1}
    turn = {"position": [2000, 0, 0], "axis": [0, 0, 1], "angle": "90 deg"}
    results = cli([plugin(approval, "cabinet", birch), drive("Cabinet Door hinge", 70),
                   plugin(approval, "cabinet", {"width": 400, "shelves": 1, "name": "T"}),
                   {"command": "occurrence.ground", "params": {"occurrence": "T:1", "grounded": False}},
                   {"command": "occurrence.move", "params": {"occurrence": "T:1", "to": turn}},
                   plugin(approval, "cutlist"), plugin(approval, "cutlist", {"banding": "2", "size": "cut"})])
    finished, cut = results[-2]["result"], results[-1]["result"]

    def row(listed, part):
        return next(p for p in listed["parts"] if part in p["parts"])

    door, side, shelf = (row(finished, p) for p in ("Cabinet Door", "Cabinet Side L", "T Shelf 1"))
    assert door["banding"] == {"length": 2, "width": 2} and door["grain"], door
    assert door["length"] < door["width"], door  # grain up: the length is the door's height
    assert side["banding"] == {"length": 1, "width": 0} and (side["length"], side["width"]) == (500, 560), side
    assert shelf["banding"] == {"length": 1, "width": 0} and shelf["length"] == 364, shelf
    assert finished["size"] == "finished" and finished["banding_mm"] == 1
    birch = next(b for b in finished["banding"] if b["thickness"] == 18)
    # fronts of sides, top, bottom, shelf, the door all round: 4.68 m and 2.53 m (T), plus 10 %
    assert abs(birch["metres"] - 7.93) < 0.05, finished["banding"]
    assert "Banding,Parts" in finished["csv"] and "Edge banding 1 mm" in finished["csv"]
    cut_door = row(cut, "Cabinet Door")
    assert (cut_door["length"], cut_door["width"]) == (door["length"] - 4, door["width"] - 4), cut_door
    assert row(cut, "Cabinet Side L")["width"] == 558 and cut["size"] == "cut"


def dxf_entities(path):
    """A DXF's entities as (type, {group code: value}), and its layer table."""
    lines = path.read_text(encoding="ascii").splitlines()
    pairs = list(zip(lines[::2], lines[1::2]))
    assert pairs[:4] == [("0", "SECTION"), ("2", "HEADER"), ("9", "$ACADVER"), ("1", "AC1009")] and pairs[-1] == ("0", "EOF")
    table = [b[1] for a, b in zip(pairs, pairs[1:]) if a == ("0", "LAYER")]
    start = pairs.index(("2", "ENTITIES"))
    entities = []
    for code, value in pairs[start + 1:]:
        if code == "0":
            entities.append((value, {}))
        else:
            entities[-1][1].setdefault(code, value)
    return entities, table


def test_saved_as_dxf(approval):
    # A cabinet with shelves on pins, two doors with hinge cups and knobs, moved off the origin:
    # one DXF per sheet, with every hole on the part it is drilled in.
    folder = ROOT / "dist" / "cutlists"
    with own_profile(folder) as install:
        grant = {"name": "cutlists", "path": str(folder), "read": False, "write": True}
        install["params"]["approve"]["folders"].append(grant)
        cabinet = plugin(approval, "cabinet", {"shelves": 2, "shelf_pins": True, "doors": 2, "handles": "knob", "reveal": 4})
        moved = [{"command": "occurrence.ground", "params": {"occurrence": "Cabinet:1", "grounded": False}},
                 {"command": "occurrence.move", "params": {"occurrence": "Cabinet:1", "translate": [1000, 500, 300]}}]
        # a 10 mm trim, so the 18 mm boards take two sheets and the second DXF is numbered
        results = cli([install, plugin(approval, "settings", NONE | {"trim": 10}), cabinet, *moved, MEASURE, plugin(approval, "cutlist", {"file": "Box.pdf", "format": "dxf"})])
        measure, listed = results[-2], results[-1]["result"]
        names = listed["saved"]
        assert sorted(names) == sorted(p.name for p in folder.iterdir()) and len(names) == len(listed["layouts"]) >= 2, names
        assert names == ["Box-Birch plywood-6-1.dxf", "Box-Birch plywood-18-1.dxf", "Box-Birch plywood-18-2.dxf"], names
        circles, layers = [], set()
        for name, layout in zip(names, listed["layouts"]):
            entities, table = dxf_entities(folder / name)
            used = {e[1]["8"] for e in entities if e[0] in ("POLYLINE", "CIRCLE", "TEXT")}
            assert set(table) == used and {"SHEET", "OUTLINE", "TEXT"} <= used, (table, used)
            kinds = lambda layer, kind: sum(1 for e in entities if e[0] == kind and e[1]["8"] == layer)
            assert kinds("OUTLINE", "POLYLINE") == kinds("TEXT", "TEXT") == len(layout["parts"])
            assert kinds("SHEET", "POLYLINE") == 2  # the sheet and its trim
            for e in entities:
                if e[0] == "CIRCLE":
                    x, y, r = float(e[1]["10"]), float(e[1]["20"]), float(e[1]["40"])
                    part = next(p for p in layout["parts"] if p["x"] < x < p["x"] + p["w"] and p["y"] < y < p["y"] + p["h"])
                    circles.append((e[1]["8"], part, x, y, r))
            layers |= used
        # Every hole the model has is drawn, or counted as drilled into an edge.
        holes = sum(b["face_types"].get("cylinder", 0) for b in boards(measure))
        assert len(circles) + listed["dxf_edge_holes"] == holes and "dxf_holes_skipped" not in listed, (len(circles), holes)
        hardware = {h["item"]: h["qty"] for h in listed["hardware"]}
        cups = [c for c in circles if c[0] == "DRILL_35_D13"]
        assert len(cups) == hardware["Hinge, cup"] == 4, layers
        # a cup's middle is 22.5 mm in from the door's hinge edge
        for _, p, x, y, _ in cups:
            assert "Door" in p["part"] and abs(min(x - p["x"], p["x"] + p["w"] - x, y - p["y"], p["y"] + p["h"] - y) - 22.5) < 0.1, (p, x, y)
        # The pins, and the hinge plates' screw holes: on the pins' grid, so here all of them are
        # pin holes.
        sides = [c for c in circles if c[0].startswith("DRILL_5_D1")]
        assert {c[0] for c in sides} == {"DRILL_5_D12"} and all("Side" in c[1]["part"] for c in sides), sides
        assert len(sides) == cylinders(measure, "Cabinet Side L") + cylinders(measure, "Cabinet Side R"), len(sides)
        knobs = [c for c in circles if c[0] == "DRILL_5_THRU"]
        assert len(knobs) == hardware["Knob"] == 2 and all("Door" in c[1]["part"] for c in knobs)
        # The sheet drawing reads back into a sketch.
        back = cli([{"command": "sketch.insert_dxf", "params": {"path": str(folder / names[0])}}])[0]
        assert back["curves"] >= 4 * (len(listed["layouts"][0]["parts"]) + 2), back


def test_corner_l_boards_show_their_outline(approval):
    # A one-piece L-shaped corner (900 x 900, 560 deep): its bottom, top and shelf are laid out
    # as their 864 mm square but carry their open corner, 322 x 322, which the PDF and DXF draw;
    # nothing else goes there. Split boards and the diagonal's have none.
    results = cli([plugin(approval, "corner", {"name": "C"}), plugin(approval, "cutlist"),
                   plugin(approval, "corner", {"name": "D", "shape": "diagonal", "place": "origin"}),
                   plugin(approval, "cutlist")])
    laid = {p["part"]: p for layout in results[1]["result"]["layouts"] for p in layout["parts"]}
    for name in ("C Bottom", "C Top", "C Shelf 1"):
        assert [round(v) for v in laid[name].get("corner", [])] == [322, 322], laid[name]
    assert not [n for n, p in laid.items() if "corner" in p and n.split()[1] in ("Side", "Back")], laid
    laid = {p["part"]: p for layout in results[3]["result"]["layouts"] for p in layout["parts"]}
    assert "corner" not in laid["D Bottom"], laid["D Bottom"]


def test_a_cost_estimate_from_the_prices_in_the_settings(approval):
    # Prices in Woodwork settings (#56): the cut list prices its sheets per material and
    # thickness, the banding a metre and the hardware a piece (`Hinge` prices every hinge
    # line), says what has no price yet, and adds the estimate to its CSV.
    prices = "Birch plywood 18 = 80; Banding = 0.5; Hinge = 3"
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"doors": 2, "handles": "knob"}),
                                        setting(approval, {"prices": prices}),
                                        plugin(approval, "cutlist", {})])
    list_ = results[1]["result"]
    cost, sheets = list_["cost"], {(s["material"], s["thickness_mm"]): s["sheets"] for s in list_["sheets"]}
    lines = {l["item"]: l for l in cost["lines"]}
    birch = lines["Birch plywood 18"]
    assert birch["price"] == 80 and birch["total"] == 80 * sheets[("Birch plywood", 18.0)], birch
    hinges = [l for name, l in lines.items() if name.startswith("Hinge")]
    assert hinges and all(l["price"] == 3 for l in hinges), hinges
    # the back is another sheet, and the knobs have no price yet: asked for, ready to copy
    assert any(m.endswith(" 6 = ?") for m in cost["missing"]), cost["missing"]
    assert any(m.startswith("Knob") for m in cost["missing"]), cost["missing"]
    priced = sum(l.get("total", 0) for l in cost["lines"])
    assert abs(cost["total"] - priced) < 0.01 and cost["total"] > 0, cost
    assert "\nCost,Qty,Unit,Price,Total\n" in list_["csv"], list_["csv"][-400:]


def test_a_door_beside_a_drawer_clashes(approval):
    # #140: A's door hinged on its right, with B's drawers placed right of it: opened past 90
    # degrees the door swings in front of B's drawer fronts. Hinged left, away from B: nothing.
    def listed(hinge, settings=NONE):
        results = designed(approval, settings, [plugin(approval, "cabinet", {"name": "A", "doors": 1, "door_hinge": hinge}),
                                            select("A Top"), plugin(approval, "cabinet", {"name": "B", "drawers": 2, "place": "right"}),
                                            plugin(approval, "cutlist")])
        return results[-1]["result"]
    right = listed("right")
    assert right["clashes"] == ["A Door (open) meets B Drawer 1 Front (open)", "A Door (open) meets B Drawer 2 Front (open)"], right["clashes"]
    assert "Clash,\"A Door (open) meets B Drawer 1 Front (open)\"" in right["csv"]
    assert listed("left")["clashes"] == []
    # integrated drawer fronts: the box's own front is the front
    integrated = listed("right", {**NONE, "drawer_front": "integrated"})["clashes"]
    assert integrated == ["A Door (open) meets B Drawer 1 Box front (open)", "A Door (open) meets B Drawer 2 Box front (open)"], integrated


def test_a_front_of_your_own_beside_a_door_clashes(approval):
    # #334: the cut list lists Woodwork's own boards, but the clash check sees every body: the
    # front beside a cabinet is often a panel of your own, and that is what the door swings into.
    front = {"command": "solid.box", "params": {"length": "596 mm", "width": "18 mm", "height": "318 mm",
            "corner": [302, -300, 400], "name": "Fridge Front", "body_name": "Fridge Front"}}
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "doors": 1, "door_hinge": "right"}),
                                        front, plugin(approval, "cutlist")])
    listed = results[-1]["result"]
    assert listed["clashes"] == ["A Door (open) meets Fridge Front (open)"], listed["clashes"]
    assert "Clash,\"A Door (open) meets Fridge Front (open)\"" in listed["csv"], listed["csv"][-300:]
    # the panel is not a board of ours, so it is in no list
    assert "Fridge Front" not in [n for p in listed["parts"] for n in p["parts"]], listed["parts"]


def test_a_board_with_hundreds_of_holes_is_still_listed(approval):
    # #392: 500 holes of 20 mm in a 1000 x 1000 x 38 top make a mesh over
    # SolidCraft's 16384-triangle budget for a plugin at the old tolerance of 1 mm (18242
    # here). At the cut list's coarser 5 mm it fits (10090), so the board is listed at its
    # size and the run goes on; a plain cabinet's own rows do not change. The top is named
    # under the cabinet, so it is one of Woodwork's boards (#334).
    holes = ["Hole 1"] + [f"Hole 1 ({n})" for n in range(2, 501)]
    board = [
        {"command": "solid.box", "params": {"length": "1000 mm", "width": "1000 mm", "height": "38 mm",
                                            "corner": [2000, 0, 0], "name": "Cabinet Desk Top", "body_name": "Cabinet Desk Top"}},
        {"command": "solid.cylinder", "params": {"diameter": "20 mm", "height": "38 mm", "base": [2080, 80, 0],
                  "axis": "Z", "operation": "new", "name": "Hole 1", "body_name": "Hole 1"}},
        {"command": "solid.pattern.rectangular", "params": {"bodies": ["Hole 1"], "dir1": [1, 0, 0],
                  "count1": 20, "spacing1": "35 mm", "dir2": [0, 1, 0], "count2": 25, "spacing2": "35 mm"}},
        {"command": "solid.combine", "params": {"target": "Cabinet Desk Top", "tools": holes, "operation": "cut"}}]
    results = cli([plugin(approval, "cabinet", {}), plugin(approval, "cutlist"),
                   *board, plugin(approval, "cutlist")])
    plain, listed = results[1]["result"], results[-1]["result"]
    desk = next(p for p in listed["parts"] if "Cabinet Desk Top" in p["parts"])
    assert (desk["length"], desk["width"], desk["thickness"]) == (1000, 1000, 38), desk
    assert "Cabinet Desk Top" not in str(plain["parts"]), plain.get("message")
    for row in plain["parts"]:
        again = next(p for p in listed["parts"] if row["parts"][0] in p["parts"])
        assert (again["length"], again["width"], again["thickness"], again["qty"]) == \
            (row["length"], row["width"], row["thickness"], row["qty"]), (row, again)


def test_the_users_own_side_bar_foot_and_drawer_box(approval):
    # Bodies drawn by hand in a material: a side longer than the dialog's sheet, a batten, a
    # turned foot and a drawer box shelled from a block. The side is laid out on its material's
    # own sheet size, the batten bought by the metre, the foot is hardware, and the drawer box is
    # named as a hollow body to draw as separate parts.
    box = lambda name, size, corner: {"command": "solid.box", "params": {
        "length": f"{size[0]} mm", "width": f"{size[1]} mm", "height": f"{size[2]} mm",
        "corner": corner, "name": name, "body_name": name}}
    bodies = [box("Side", (2450, 620, 19), [0, 0, 0]),
              box("Batten", (600, 15, 15), [0, 1000, 0]),
              {"command": "solid.cylinder", "params": {"diameter": "40 mm", "height": "100 mm",
               "base": [0, 2000, 0], "name": "Foot", "body_name": "Foot"}},
              box("Drawer box", (600, 300, 890), [0, 3000, 0]),
              {"command": "solid.shell", "params": {"body": "Drawer box", "thickness": "19 mm",
                                                    "faces": [[300, 3150, 890]]}},
              {"command": "material.assign", "params": {
                  "bodies": ["Side", "Batten", "Foot", "Drawer box"], "material": "Oak"}}]
    plain, sized = (r["result"] for r in designed(
        approval, {}, [*bodies, plugin(approval, "cutlist"),
                       setting(approval, {"sheets": "Oak = 2500x1250"}),
                       plugin(approval, "cutlist")])[-2:])
    # on the dialog's sheet the side does not fit, and heads the CSV
    assert [p["part"] for p in plain["oversize"]] == ["Side"], plain["oversize"]
    assert plain["csv"].startswith("Not laid out"), plain["csv"][:200]
    # on its material's sheet it does
    assert sized["oversize"] == [], sized["oversize"]
    assert [(s["material"], s["size_mm"]) for s in sized["sheets"]] == [("Oak", [2500.0, 1250.0])], sized["sheets"]
    for listed in (plain, sized):
        parts = [n for p in listed["parts"] for n in p["parts"]]
        assert "Side" in parts and "Batten" in parts, parts
        assert [(t["material"], t["thickness_mm"], t["width_mm"]) for t in listed["timber_metres"]] == [("Oak", 15.0, 15.0)], listed["timber_metres"]
        assert {"item": "Round part, Ø40 x 100 mm, Oak", "qty": 1} in listed["hardware"], listed["hardware"]
        assert listed["hollow"] == ["Drawer box"], listed["hollow"]
        assert listed["left_out"] == [], listed["left_out"]
        assert "Drawer box" in listed["message"], listed["message"]
        assert "Hollow bodies" in listed["csv"], listed["csv"]


def test_a_design_with_a_hundred_bodies_of_your_own_is_listed(approval):
    # #441: the cut list's message names the bodies it left out, and the app stops a plugin whose
    # log message passes 1024 bytes: 100 bodies with ordinary names did. The reply has them all.
    names = [f"Laundry hardware {n}" for n in range(1, 101)]
    blocks = [{"command": "solid.box", "params": {"length": "10 mm", "width": "10 mm", "height": "10 mm",
               "corner": [2000 + 20 * n, 0, 0], "name": name, "body_name": name}} for n, name in enumerate(names)]
    listed = cli([plugin(approval, "cabinet", {}), *blocks, plugin(approval, "cutlist")])[-1]["result"]
    assert listed["boards"] > 0 and sorted(listed["left_out"]) == sorted(names), listed["left_out"]


def test_front_gap_during_opening_is_a_warning(approval):
    # A nominal 3 mm reveal leaves only 2.10 mm as both leaves turn 5 degrees.
    cabinet = plugin(approval, "cabinet", {"doors": 2, "reveal": 3, "handles": "knob"})
    report = cli([cabinet, plugin(approval, "cutlist")])[-1]["result"]["fabrication"]
    assert any(v["kind"] == "clearance" for v in report["issues"]), report["issues"]


def test_a_notch_in_your_own_board_does_not_block_saving(approval):
    # Only Woodwork's boards are checked for bores: a cable notch cut with a cylinder on the
    # edge of a board you drew is not a hole out of its part.
    folder = ROOT / "dist" / "notched"
    with own_profile(folder) as install:
        install["params"]["approve"]["folders"].append(
            {"name": "cutlists", "path": str(folder), "read": False, "write": True})
        notched = [{"command": "solid.box", "params": {"length": "800 mm", "width": "400 mm", "height": "19 mm",
                    "corner": [0, 0, 0], "name": "Desk", "body_name": "Desk"}},
                   {"command": "solid.cylinder", "params": {"diameter": "60 mm", "height": "19 mm", "base": [400, 400, 0],
                    "axis": "Z", "operation": "new", "name": "Notch", "body_name": "Notch"}},
                   {"command": "solid.combine", "params": {"target": "Desk", "tools": ["Notch"], "operation": "cut"}},
                   {"command": "material.assign", "params": {"bodies": ["Desk"], "material": "Oak"}}]
        listed = cli([install, *notched, plugin(approval, "cutlist", {"file": "Desk", "format": "csv"})])[-1]["result"]
        assert listed.get("saved") == "Desk.csv", listed.get("message")
        assert not any(v["kind"] in ("bore", "bores") for v in listed["fabrication"]["issues"])
