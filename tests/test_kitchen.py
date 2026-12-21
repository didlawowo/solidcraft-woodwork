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
