"""The sample kitchen: a whole design, where things go wrong that a cabinet or two do not show."""
import csv
import subprocess
import sys

from helpers import *


def cutting_rows(path):
    # Identical panels may be returned in a different order after a rebuild.
    # Keep duplicates, the quantities, and the stock, banding and clash lines.
    rows = []
    with path.open(encoding="utf-8", newline="") as stream:
        for row in csv.reader(stream):
            if len(row) == 8 and row[0].isdigit():
                names = row.pop().split(", ")
                assert len(names) == int(row[0]), row
                row.extend(sorted(names))
            rows.append(row)
    return sorted(rows)


def test_the_kitchen_builds_and_survives_a_rebuild(approval):
    # examples/kitchen.py uses every function, Edit on a drilled, turned wall unit among them. Edit
    # deletes the cabinet, which builds the history again; so does deleting one here. Holes
    # drilled with solid.hole did not survive that in a design this size: joints cut cylinders.
    out = ROOT / "dist" / "kitchen-test.sc"
    subprocess.run([sys.executable, str(ROOT / "examples" / "kitchen.py"), str(out)], check=True, stdout=subprocess.DEVNULL)
    actual = cutting_rows(out.with_name(out.stem + "-cutlist.csv"))
    expected = cutting_rows(ROOT / "examples" / "kitchen-cutlist.csv")
    assert actual == expected, [(a, b) for a, b in zip(actual, expected) if a != b][:3] or (len(actual), len(expected))
    results = cli([{"command": "component.delete", "params": {"component": "Base 2"}}, MEASURE], "--in", str(out))
    box = boxes(results[1])
    assert "Base 2 Top" not in box and len([n for n in box if n.startswith("Wall 4 Shelf")]) == 3, sorted(box)
    # the dowel holes are still in the wall units' boards: 2 at each end of a top (a row: a cut
    # and a pattern), 2 more for each of Wall 3's two dividers, as in Wall 4's (edited, turned)
    assert cylinders(results[1], "Wall 2 Top") == 4 and cylinders(results[1], "Wall 3 Top") == 8
    assert cylinders(results[1], "Wall 4 Top") == 4
    # the units on the return show their fasteners: Wall 4's dowels, the last cabinet edited
    names = [b["name"] for b in results[1]["bodies"]]
    assert any(n.startswith("Wall 4 joint") and model(n) for n in names), names
    assert not any(n.startswith("Wall 3 joint") for n in names)


def test_kitchen_motion_and_slide_drilling(approval):
    # Drive a copy in memory. The audit must use the original open poses, even
    # though the following kernel checks move two doors and a drawer.
    a, b = "Wall 1 Door R", "Wall 2 Door"
    drawer, door = "Base 2 Drawer 2", "Base 1 Door R"
    def interference(first, second):
        return {"command": "inspect.interference", "params": {"bodies": [first, second]}}

    steps = [plugin(approval, "cutlist")]
    for angle in (0, 90, 110):
        steps.extend([drive(a + " hinge", angle), drive(b + " hinge", angle), interference(a, b)])
    steps.extend([drive(door + " hinge", 110), drive(drawer + " slide", 300),
                  interference(drawer + " Front", door)])
    results = cli(steps, "--in", str(ROOT / "examples" / "kitchen.sc"))
    report = results[0]["result"]["fabrication"]
    assert report["unchecked"] == [], report
    assert sum(m["unit"] == "deg" for m in report["motions"]) == 16
    assert sum(m["unit"] == "mm" for m in report["motions"]) == 4
    assert len(report["slides"]) == 4
    for slide in report["slides"]:
        assert slide["matched_sides"] == 2 and slide["required_mm"] == 12.7, slide
        assert all(abs(g - 12.7) < 0.01 for g in slide["side_gaps_mm"]), slide
    assert report["drilled_panels"] == 80 and report["holes"] == 734, report
    checks = report["edge_checks"]
    assert report["edge_holes"] == len(checks) == 144
    assert all(c["mate"] and c["error"] is None for c in checks)
    assert len({(c["part"], tuple(c["centre_mm"])) for c in checks}) == 144
    assert report["min_front_gap_mm"] == 3
    assert len(report["handles"]) == 19 and report["fixed_bodies"] == 103
    from collections import Counter
    assert Counter(i["kind"] for i in report["issues"]) == {
        "collision": 21, "clearance": 7, "handle": 26, "obstacle": 3,
    }
    assert any(i["parts"] == [a + " / poignée", b] and i["at"] == [90, 90]
               for i in report["issues"])
    collisions = [i for i in report["issues"] if i["kind"] == "collision"]
    pairs = [set(v["parts"]) for v in collisions]
    assert {a, b} in pairs and {drawer + " Front", door} in pairs
    assert len(results) == 13
    for check, count in zip(results[3::3], (0, 0, 1, 1)):
        assert check["count"] == count and not check["unchecked"] and not check["truncated"], check

    # Replay every reported pair with the CAD kernel, not just bounding boxes.
    # The return panel of this kitchen folds through 90° as its parent turns 110°.
    replay = []
    assert len(pairs) == 21
    for issue in collisions:
        for name, value in zip(issue["parts"], issue["at"]):
            if name == "Corner Door return":
                replay.append(drive("Corner Door hinge", value * 110 / 90))
                joint = name + " fold"
            elif name.endswith(" Front"):
                joint = name.removesuffix(" Front") + " slide"
            else:
                joint = name + " hinge"
            replay.append(drive(joint, value))
        replay.append(interference(*issue["parts"]))
    for issue in report["issues"]:
        if issue["kind"] == "obstacle":
            first, second = issue["parts"]
            replay.extend([drive(first + " hinge", issue["at"][0]), interference(first, second)])
            pairs.append({first, second})
    # Envelope at the fixing hole with both doors at 90 degrees.
    replay.extend([drive(a + " hinge", 90), drive(b + " hinge", 90),
                   {"command": "solid.box", "params": {
                       "body_name": "Knob", "name": "Knob", "corner": [1098, -422, 1487],
                       "length": "35 mm", "width": "30 mm", "height": "30 mm"}},
                   interference("Knob", b)])
    pairs.append({"Knob", b})
    results = cli(replay, "--in", str(ROOT / "examples" / "kitchen.sc"))
    checked = [r for r in results if "interferences" in r]
    assert len(checked) == len(pairs)
    for check, pair in zip(checked, pairs):
        assert check["count"] == 1 and not check["unchecked"] and not check["truncated"], check
        overlap = check["interferences"][0]
        assert {overlap["a"], overlap["b"]} == pair and overlap["volume_mm3"] > 0, overlap


def test_shared_reveal_and_concealed_hinge(approval):
    # Synthetic pin coordinates, not a manufacturer's hardware preset.
    pins = '{"*":[[35,22],[28,43],[12,10],[7,12]]}'
    steps = [plugin(approval, "cabinet", {"doors": 2, "width": 800, "shared_reveal": True,
                                           "reveal": 3, "handles": "knob"}), MEASURE,
             plugin(approval, "cutlist", {"hinge_paths": pins})]
    result = cli(steps)
    bounds = boxes(result[-2])
    left, right = bounds["Cabinet Door L"], bounds["Cabinet Door R"]
    assert (left[0], right[3], right[0] - left[3]) == (-398.5, 398.5, 3)
    report = result[-1]["result"]["fabrication"]
    assert len(report["handles"]) == 2 and not report["unchecked"]
    paths = {m["part"]: m["offsets_mm"] for m in report["motions"]}
    assert len(paths) == 2
    for path in paths.values():
        assert len(path) == 111 and max(map(abs, path[0])) < 1e-6
    assert 9 < paths["Cabinet Door L"][90][0] < 10
    assert -10 < paths["Cabinet Door R"][90][0] < -9


def test_the_reference_kitchen_saves_despite_motion_warnings(approval):
    # Sampled collisions and clearances are warnings: the file is still written.
    folder = ROOT / "dist" / "kitchen-saved"
    with own_profile(folder) as install:
        install["params"]["approve"]["folders"].append(
            {"name": "cutlists", "path": str(folder), "read": False, "write": True})
        listed = cli([install, plugin(approval, "cutlist", {"file": "Kitchen", "format": "csv"})],
                     "--in", str(ROOT / "examples" / "kitchen.sc"))[-1]["result"]
        assert listed["saved"] == "Kitchen.csv" and (folder / "Kitchen.csv").exists(), listed.get("saved")
        assert any(v["kind"] == "collision" for v in listed["fabrication"]["issues"])


def test_a_frame_door_swings_whole(approval):
    # A shaker door's body named like it is only its hinge stile: the sweep covers the whole
    # door, and its other stile, rails and panel are not obstacles it swings into.
    steps = [plugin(approval, "cabinet", {"doors": 2, "front_style": "shaker", "handles": "knob"}),
             plugin(approval, "cutlist")]
    report = cli(steps)[-1]["result"]["fabrication"]
    assert {m["part"] for m in report["motions"]} == {"Cabinet Door L", "Cabinet Door R"}, report["motions"]
    assert not [v for v in report["issues"] if v["kind"] == "obstacle"], report["issues"]
    # the two whole doors meet in the middle as they open, which a stile alone never would
    assert any(v["kind"] == "clearance" for v in report["issues"]), report["issues"]
