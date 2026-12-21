"""Drawers: a cabinet's drawers changed one at a time, each its own height and kind (#393)."""
from helpers import *


def drawers(approval, pick, **params):
    """Drawers with a board picked: `action` on that drawer, or on top with a cabinet's board."""
    return (select(pick), plugin(approval, "drawers", params))


def fronts(box):
    return [box[f"Cabinet Drawer {n} Front"][2:6:3] for n in range(1, 9) if f"Cabinet Drawer {n} Front" in box]


def test_drawers_on_top_above_below_change_and_remove(approval):
    # A 600 x 720 cabinet on dado runners: 240 and 140 on top (the cabinet picked), 140 above
    # drawer 2, a 160 sled below drawer 2 (the two 140s move up 162 mm), drawer 3 removed (the
    # one above moves down), the sled changed to a 180 box drawer in place. Apply settings keeps
    # the stack.
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([setting(approval, {"slide_type": "wood"}),
                   plugin(approval, "cabinet", {"shelves": 0}),
                   *run("Cabinet Side L", action="top", front=240), *run("Cabinet Side L", action="top", front=140),
                   *run("Cabinet Drawer 2 Front", action="above", front=140),
                   *run("Cabinet Drawer 2 Left", action="below", front=160, kind="sled"), MEASURE,
                   *run("Cabinet Drawer 3 Front", action="remove"), MEASURE,
                   *run("Cabinet Drawer 2 Bottom", action="change", front=180, kind="box"), MEASURE,
                   plugin(approval, "rebuild", {"selection": [{"type": "body", "name": "Cabinet Side L"}]}), MEASURE])
    message = results[9]["result"]["message"]
    assert message == "Drawers from the bottom: 240 box, 160 sled, 140 box, 140 box; 30 mm open above.", message
    box = boxes(results[10])
    assert fronts(box) == [[2, 242], [244, 404], [406, 546], [548, 688]], fronts(box)
    # the sled: no box, its 18 mm bottom 5 mm over its front's lower edge, across into its
    # grooves (13 mm in from the outside),
    # its edges rabbeted from below to a 6 mm tongue 6 mm wide, in a 9 mm dado in the front
    assert "Cabinet Drawer 2 Left" not in box and "Cabinet Drawer 1 Left" in box, sorted(box)
    bottom = box["Cabinet Drawer 2 Bottom"]
    assert [bottom[0], bottom[2], bottom[3], bottom[5]] == [-287, 249, 287, 267], bottom
    deep = bottom[4] - bottom[1]
    assert abs(volume(results[10], "Cabinet Drawer 2 Bottom") - deep * (574 * 18 - 2 * 6 * 12)) < 1, deep
    assert abs(volume(results[10], "Cabinet Drawer 2 Front") - (596 * 18 * 160 - 574 * 9 * 18)) < 1
    assert bottom[1] == box["Cabinet Drawer 2 Front"][1] + 9, (bottom, box["Cabinet Drawer 2 Front"])
    # drawer 3 removed: the top 140 down where it was, and no fourth drawer
    assert fronts(boxes(results[13])) == [[2, 242], [244, 404], [406, 546]], fronts(boxes(results[13]))
    # the sled a 180 box drawer: the 140 above it 20 mm higher, a box behind it now
    box = boxes(results[16])
    assert fronts(box) == [[2, 242], [244, 424], [426, 566]] and "Cabinet Drawer 2 Left" in box, fronts(box)
    assert fronts(boxes(results[18])) == fronts(box), fronts(boxes(results[18]))


def test_drawers_on_metal_slides_and_on_a_cabinet_made_with_drawers(approval):
    # On metal slides a box drawer gets its slides and a sled is refused. A cabinet made with
    # Drawers 3 builds as before, from the stack its fields give; Drawers works on it.
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([plugin(approval, "cabinet", {"shelves": 0}), *run("Cabinet Side L", action="top", front=240), MEASURE])
    assert cylinders(results[3], "Cabinet Drawer 1 Left") == 2, cylinders(results[3], "Cabinet Drawer 1 Left")
    why = refused([plugin(approval, "cabinet", {"shelves": 0}), *run("Cabinet Side L", action="top", front=160, kind="sled")])
    assert "a sled has no sides for slides" in why, why
    three = cli([plugin(approval, "cabinet", {"drawers": 3}), MEASURE,
                 *run("Cabinet Drawer 2 Front", action="change", front=140), MEASURE])
    box = boxes(three[1])
    assert fronts(box) == [[2, 239.333], [241.333, 478.667], [480.667, 718]], fronts(box)
    assert len([n for n in box if " Drawer " in n]) == 3 * 6, sorted(box)
    assert fronts(boxes(three[4])) == [[2, 239.333], [241.333, 381.333], [383.333, 620.667]], fronts(boxes(three[4]))
    why = refused([plugin(approval, "cabinet", {"drawers": 3}), *run("Cabinet Side L", action="top", front=140)])
    assert "Hauteur de façade : 140 mm ne convient pas ; il reste 0 mm" in why, why


def test_drawers_on_the_runner_pitch(approval):
    # #259 with the stack: the worked example (pitch 64, 706 mm: fronts 254, 254, 190), drawer 2
    # removed (the 190 down a slot of 4 pitches), a 130 added on top rounded up to 3 pitches
    # (190), then changed to a 126 sled whose tongue runs in the grid's grooves: still 11 a side.
    run = lambda pick, **p: drawers(approval, pick, **p)
    timeline = {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}
    results = designed(approval, {"slide_type": "wood", "runner_pitch": 64}, [
        plugin(approval, "cabinet", {"drawers": 3, "height": 706, "plinth": "no", "shelves": 0}), MEASURE,
        *run("Cabinet Drawer 2 Front", action="remove"), MEASURE,
        *run("Cabinet Side L", action="top", front=130), MEASURE,
        *run("Cabinet Drawer 3 Front", action="change", front=126, kind="sled"), MEASURE, timeline,
        faces("Cabinet Side L")])
    assert fronts(boxes(results[1])) == [[2, 256], [258, 512], [514, 704]], fronts(boxes(results[1]))
    assert fronts(boxes(results[4])) == [[2, 256], [258, 448]], fronts(boxes(results[4]))
    message = results[6]["result"]["message"]
    assert message.endswith("; 64 mm open above. Front height: 130 mm rounded to 3 pitches, 190 + 2 mm reveal."), message
    assert fronts(boxes(results[7])) == [[2, 256], [258, 448], [450, 640]], fronts(boxes(results[7]))
    box = boxes(results[10])
    assert fronts(box) == [[2, 256], [258, 448], [450, 576]], fronts(box)
    # the sled's bottom 12 mm lower than a box drawer's (18 less 6): its tongue's top at the
    # top of a box bottom in slot 8, so in the grid's groove (450 + 26 + 6 = 482)
    bottom = box["Cabinet Drawer 3 Bottom"]
    assert [bottom[2], bottom[5]] == [464, 482], bottom
    names = [f["name"] for f in results[11]["timeline"]]
    assert "Cabinet Side L runners" in names and "Cabinet Side L runner 3" not in names, names
    grooves = [f for f in results[12]["faces"] if abs(f["centroid"][0] + 288) < 0.01]
    assert len(grooves) == 11, [f["centroid"] for f in grooves]


def no_overlaps(box):
    """The drawer fronts' z ranges, bottom up, none over another; and a box (or a sled's
    bottom) for each front."""
    spans = sorted(fronts(box))
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), spans
    drawers = {n.split(" ")[2] for n in box if n.startswith("Cabinet Drawer ")}
    assert len(drawers) == len(spans), (sorted(drawers), spans)
    return spans


def test_a_cabinet_edit_of_drawers_changes_the_stack(approval):
    # Drawers adds two to a cabinet; Cabinet's Edit then sets Drawers to 3: one set of drawers,
    # the stack's, with a third box drawer on top sharing out the open space; Drawers 1 removes
    # the top ones; with no room left, more is refused.
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([plugin(approval, "cabinet", {"shelves": 0}),
                   *run("Cabinet Side L", action="top", front=240), *run("Cabinet Side L", action="top", front=140),
                   select("Cabinet Side L"), plugin(approval, "edit", {"drawers": 3, "shelves": 0}), MEASURE,
                   select("Cabinet Side L"), plugin(approval, "edit", {"drawers": 1, "shelves": 0}), MEASURE])
    spans = no_overlaps(boxes(results[7]))
    assert spans == [[2, 242], [244, 384], [386, 718]], spans
    assert no_overlaps(boxes(results[10])) == [[2, 242]]


def test_a_stack_is_fitted_when_its_room_shrinks(approval):
    # A stack filling the cabinet with overlay fronts (240 and 140 from Drawers, a third from
    # Cabinet's Drawers sharing the rest: 332), then Apply settings to inset fronts: 36 mm less
    # room, taken from the top drawer (332 to 296), not refused, and nothing overlaps. Back to
    # overlay, the full stack's top drawer grows again.
    run = lambda pick, **p: drawers(approval, pick, **p)
    again = plugin(approval, "rebuild", {"with": "settings"})
    results = cli([plugin(approval, "cabinet", {"shelves": 0}),
                   *run("Cabinet Side L", action="top", front=240), *run("Cabinet Side L", action="top", front=140),
                   select("Cabinet Side L"), plugin(approval, "edit", {"drawers": 3, "shelves": 0}), MEASURE,
                   setting(approval, {"fronts": "inset"}), again, MEASURE,
                   setting(approval, {"fronts": "overlay"}), again, MEASURE])
    measures = [r for r in results if isinstance(r, dict) and "bodies" in r]
    assert no_overlaps(boxes(measures[0])) == [[2, 242], [244, 384], [386, 718]]
    spans = no_overlaps(boxes(measures[1]))
    assert spans == [[20, 260], [262, 402], [404, 700]], spans
    assert no_overlaps(boxes(measures[2])) == [[2, 242], [244, 384], [386, 718]]


def test_apply_settings_puts_an_existing_cabinet_on_a_pitch_it_does_not_fit(approval):
    # The user's case (#259): a 720 mm cabinet on dado runners, no drawers yet, then Runner
    # pitch 40 and Apply settings. 720 is not whole pitches of 40: 17 of them from the bottom,
    # the rest open at the top, not refused; the 17 grooves are there before any drawer. Then
    # Add on top 140 rounds up to 4 pitches (158).
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([setting(approval, {"slide_type": "wood"}),
                   plugin(approval, "cabinet", {"shelves": 0}),
                   setting(approval, {"slide_type": "wood", "runner_pitch": 40}),
                   plugin(approval, "rebuild", {"with": "settings"}),
                   faces("Cabinet Side L"),
                   *run("Cabinet Side L", action="top", front=140), MEASURE,
                   *run("Cabinet Side L", action="top", front=20, kind="sled"), MEASURE])
    replies = [r for r in results if isinstance(r, dict)]
    # a 1-pitch sled on top (38 mm): its tongue (188 to 194) in slot 5's groove (187 to 195)
    box = boxes(replies[-1])
    assert fronts(box) == [[2, 160], [162, 200]], fronts(box)
    bottom = box["Cabinet Drawer 2 Bottom"]
    assert [bottom[2], bottom[5]] == [176, 194], bottom
    side = next(r for r in replies if "faces" in r)
    grooves = sorted(f["centroid"][2] for f in side["faces"] if abs(f["centroid"][0] + 288) < 0.01)
    assert [round(z - 4, 3) for z in grooves] == [27 + 40 * i for i in range(17)], grooves
    message = next(r["result"]["message"] for r in replies if "result" in r and "Drawers from" in str(r["result"].get("message", "")))
    assert message.endswith("Front height: 140 mm rounded to 4 pitches, 158 + 2 mm reveal."), message
    first = next(r for r in replies if "bodies" in r)
    assert fronts(boxes(first)) == [[2, 160]], fronts(boxes(first))


def test_a_front_that_does_not_fit_rounded_up_is_rounded_down(approval):
    # The user's design (#259): 720 mm on a 100 mm plinth, the cabinet's pitch 50 (built so),
    # 198 and 248 from Drawers (4 and 5 pitches), 168 mm open. 151 and its reveal round up to 4
    # pitches (198), more than is left: 3 that fit (148), filling the stack, its top drawer
    # taking the 18 mm over the whole pitches; not refused.
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([setting(approval, {"slide_type": "wood", "runner_pitch": 50}),
                   plugin(approval, "cabinet", {"shelves": 0, "plinth": 100}),
                   *run("Cabinet Side L", action="top", front=198), *run("Cabinet Side L", action="top", front=248),
                   *run("Cabinet Drawer 2 Front", action="above", front=151), MEASURE])
    replies = [r for r in results if isinstance(r, dict)]
    message = replies[-2]["result"]["message"]
    assert message.endswith("Front height: 151 mm rounded down to fit to 3 pitches, 148 + 2 mm reveal."), message
    spans = no_overlaps(boxes(replies[-1]))
    assert spans == [[102, 300], [302, 550], [552, 718]], spans
