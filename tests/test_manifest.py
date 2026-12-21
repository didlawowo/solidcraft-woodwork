"""The dialogs in plugin.json: only what SolidCraft 0.46 can draw, and every choice with a title."""
import json
import re

from helpers import *

DRAWN = {"type", "title", "description", "default", "minimum", "maximum", "minLength", "maxLength", "oneOf", "maxItems", "x-solidcraft-visible-when",
         "x-solidcraft-enabled-when",
         "x-solidcraft-defaults", "x-solidcraft-selection", "x-solidcraft-help", "x-solidcraft-section"}
WHEN = "x-solidcraft-visible-when"
PICKS = "x-solidcraft-selection"  # a pick field of another name (Cabinet's Line): exactly version 1 and accept
# The Cabinet's selection may be left empty (#335): a new cabinet needs none, so an agent may
# call the tool without it. Every other entry's selection may be left out too, except Apply
# settings': an empty one there means every cabinet. The cut list's Reply came after scripts
# called it without one: left out, the reply is full. Every other field is required, as the
# dialog's order needs; the entries with a field a call may leave out draw them as declared.
MAY_BE_EMPTY = {("cabinet", "selection"), ("material", "selection"), ("panel", "selection"),
                ("base", "selection"), ("bolts", "selection"), ("worktop", "selection"),
                ("drawing", "selection"), ("drawers", "selection"), ("cutlist", "reply"),
                ("cabinet", "shared_reveal"), ("cutlist", "hinge_paths"), ("cutlist", "handle_projection"), ("cutlist", "handle_width"),
                # Prefilled, and emptied to fall back on the sheet size or the generic check.
                ("settings-cutlist", "sheets"), ("settings-cutlist", "thicknesses")}


def conditions(condition):
    """The `{field, eq}` and `{field, in}` leaves of a condition, each with whether a `not` is over it."""
    if "field" in condition:
        assert set(condition) in ({"field", "eq"}, {"field", "in"}), condition
        return [(condition, False)]
    (key, inner), = condition.items()
    if key == "not":
        return [(leaf, not negated) for leaf, negated in conditions(inner)]
    assert key in ("all", "any") and isinstance(inner, list), condition
    return [leaf for c in inner for leaf in conditions(c)]


def fits(field, value):
    """Whether a value is one the field can have, so a condition on it can come true."""
    if "oneOf" in field:
        return value in [o["const"] for o in field["oneOf"]]
    kind = {"string": str, "boolean": bool, "integer": int, "number": (int, float)}[field["type"]]
    if not isinstance(value, kind) or (field["type"] != "boolean" and isinstance(value, bool)):
        return False
    if field["type"] == "string":
        return field.get("minLength", 0) <= len(value) <= field.get("maxLength", len(value))
    return field["type"] == "boolean" or field.get("minimum", value) <= value <= field.get("maximum", value)


def test_choices_have_titles(approval):
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    choices = 0
    for entry in manifest["runtime"]["entries"]:
        # The dialog shows the fields in the order `required` names them, and the rest by name:
        # so every field is listed, in the order it is written here. A required field cannot be
        # left empty, so a field that may be empty (it has no default, or an empty one) is not.
        # A selection a call may leave out is not listed: the Cabinet's and six other entries'
        # (#335). The other selections are listed: with nothing in them, they send an empty list.
        schema = entry["input_schema"]
        filled = [name for name, field in schema["properties"].items()
                  if (field.get("default", "") != "" or field["type"] == "array")
                  and (entry["name"], name) not in MAY_BE_EMPTY]
        assert schema.get("required", []) == filled, entry["name"]
        for name, field in schema["properties"].items():
            at = (entry["name"], name)
            # A keyword the dialog cannot draw leaves the entry with Run turned off.
            assert set(field) <= DRAWN, (at, set(field) - DRAWN)
            # A selection field with any other keyword, `default` too, has no dialog (0.49:
            # "This entry needs to be run from the agent or CLI").
            if field["type"] == "array":
                assert set(field) <= {"type", "title", "description", "maxItems", WHEN, PICKS}, at
            # A field shown only when it applies (0.46). Hidden, it is left out of Run and not
            # required; it still has a default for when it shows, as `required` orders it.
            # Its controllers are sibling scalar fields, and each value one they can have. A
            # hidden controller matches neither `eq` nor `in`, so `not` over a controller that
            # can hide comes true when it hides: write such a test as an `in` list instead.
            if WHEN in field:
                assert name not in schema["required"] or "default" in field or field["type"] == "array", at
                for leaf, negated in conditions(field[WHEN]):
                    controller = schema["properties"][leaf["field"]]
                    assert leaf["field"] != name and controller["type"] in ("string", "boolean", "number", "integer"), at
                    values = [leaf["eq"]] if "eq" in leaf else leaf["in"]
                    assert values and all(fits(controller, v) for v in values), (at, leaf)
                    assert not (negated and WHEN in controller), (at, leaf)
            # Greyed while a condition is false (0.49, `x-solidcraft-enabled-when`): still sent,
            # over sibling scalar fields with values they can have.
            for leaf, _ in conditions(field.get("x-solidcraft-enabled-when", {"all": []})):
                controller = schema["properties"][leaf["field"]]
                values = [leaf["eq"]] if "eq" in leaf else leaf["in"]
                assert leaf["field"] != name and all(fits(controller, v) for v in values), (at, leaf)
            # A conditional default (0.46): a size's inch default when Units is Inches, a corner
            # cabinet's when Shape is a corner, or a base's Keep overall height by Under the
            # frame, until the field is changed. Each rule a sound condition over sibling fields,
            # and a value the field can have.
            for rule in field.get("x-solidcraft-defaults", []):
                for leaf, _ in conditions(rule["when"]):
                    assert leaf["field"] in ("units", "shape", "under", "construction") and leaf["field"] in schema["properties"], (at, rule)
                assert fits(field, rule["value"]), (at, rule)
            # Its description is the field's hover tooltip: every field explains itself.
            assert field.get("description", "").strip(), at
            # The lists the dialog draws: `selection`, picked in the viewport (0.44). The app
            # reserves that name for bodies, faces and edges, which costs the manifest nothing;
            # faces matter, as a click on a board selects one. Another array needs
            # `x-solidcraft-selection` (Cabinet's Line, which takes sketch lines too); any other
            # keyword leaves Run turned off.
            assert (field["type"] == "array") == (name == "selection" or PICKS in field), at
            if PICKS in field:
                assert field[PICKS]["version"] == 1 and set(field[PICKS]) == {"version", "accept"}, at
                assert set(field[PICKS]["accept"]) <= {"edge", "face", "sketch_curve", "sketch_point", "body", "profile"}, at
            # The dialog keeps a number within its bounds; a value the plugin refuses past them
            # only stops the preview, with no message. The reveal is 0.5 to 6 mm in every unit.
            if name == "reveal":
                assert (field["minimum"], field["maximum"]) == (0.5, 6), at
            if "oneOf" not in field:
                continue
            choices += 1
            options = field["oneOf"]
            values = [o["const"] for o in options]
            assert field["type"] == "string" and options and len(set(values)) == len(values), at
            assert field["default"] in values, at
            for o in options:
                assert set(o) <= {"const", "title", "description"} and isinstance(o["const"], str) and o.get("title", o["const"]), at
    assert choices == 84, choices
    # SolidCraft 0.59 refuses a manifest over 128 KiB (0.45 to 0.58: 64 KiB); the package carries it without white space.
    packed = (PKG / "plugin.json").read_bytes()
    # The one difference: General's About shows the version, filled by build.py (#336).
    general = next(e for e in manifest["runtime"]["entries"] if e["name"] == "settings-general")
    about = general["input_schema"]["properties"]["about"]
    assert about["x-solidcraft-help"] == "https://github.com/TomasDJo/solidcraft-woodwork/blob/main/README.md#solidcraft-woodwork"
    # A nightly build's version has a suffix (WOODWORK_VERSION_SUFFIX in build.py).
    manifest["version"] += os.environ.get("WOODWORK_VERSION_SUFFIX", "")
    about["oneOf"][0]["title"] = f"Woodwork {manifest['version']}"
    assert json.loads(packed) == manifest and len(packed) < 128 * 1024, len(packed)
    # The settings dropdown (`runtime.ribbon_groups`, SolidCraft 0.50): one Model-tab button
    # listing exactly the settings' section entries, each with a menu slot of its own.
    sections = [e["name"] for e in manifest["runtime"]["entries"] if e["name"].startswith("settings-")]
    assert sections == [f"settings-{s}" for s in ("general", "fronts", "doors", "drawers", "plinth", "joinery", "cutlist", "display")]
    assert manifest["runtime"]["ribbon_groups"] == [
        {"label": "Réglages Woodwork", "icon": "icons/settings.svg", "entries": sections}], manifest["runtime"]["ribbon_groups"]
    # the French fork's menu names (plugin.json)
    titles = ["Réglages généraux", "Réglages des façades", "Réglages des portes", "Réglages des tiroirs",
              "Réglages du socle et de la fixation murale", "Réglages des assemblages",
              "Réglages de la liste de débit", "Réglages d'affichage"]
    slots = {e["name"]: e.get("slots") for e in manifest["runtime"]["entries"] if e["name"].startswith("settings")}
    assert slots == {s: [{"kind": "menu", "name": t}] for s, t in zip(sections, titles)}, slots
    # Settings only store values, so their dialogs have no Preview box: a job has none. Display
    # keeps it, as its preview shows See-through boards.
    jobs = {e["name"] for e in manifest["runtime"]["entries"] if e["name"].startswith("settings-") and e.get("job")}
    assert jobs == set(sections) - {"settings-display"}, jobs
    # Cut list is a job too: a preview runs without folder grants, so with Save as filled in it
    # only showed "permission denied: files.write:cutlists".
    cutlist = next(e for e in manifest["runtime"]["entries"] if e["name"] == "cutlist")
    assert cutlist.get("job") is True
    # Each function names its icon, and the package has it (the settings' dialogs share one).
    for entry in manifest["runtime"]["entries"]:
        icon = entry["input_schema"]["x-solidcraft-icon"]
        own = "settings" if entry["name"].startswith("settings") else entry["name"]
        assert icon == f"icons/{own}.svg" and (PKG / icon).is_file(), icon
    # The plugin still gets the value, not the title.
    results = cli([plugin(approval, "corner", {"shape": "diagonal", "doors": "hinged right"}), MEASURE])
    assert "Cabinet Door" in boxes(results[1]), boxes(results[1])


def test_the_cabinet_needs_no_selection(approval):
    """#335: an AI tool may call the Cabinet entry without a selection: a new cabinet needs
    none. The app checks the fields after the dialog hook has filled in what is missing, and a
    selection field has no default to fill it with (the app refuses one on a pick field), so the
    Cabinet's selection is not required. The dialog then draws the fields in the order they are
    declared, so the pick control stays where it is."""
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    schema = next(e["input_schema"] for e in manifest["runtime"]["entries"] if e["name"] == "cabinet")
    assert "selection" not in schema["required"], schema["required"]
    assert schema.get("x-solidcraft-field-order") == "declared", schema.keys()
    # the pick control stays between Material and Place, as the dialog draws it
    fields = list(schema["properties"])
    assert fields.index("selection") == fields.index("material") + 1, fields
    assert fields.index("place") == fields.index("selection") + 1, fields
    # only Apply settings' selection is still required: an empty one there means every cabinet
    for entry in manifest["runtime"]["entries"]:
        if "selection" in entry["input_schema"]["properties"]:
            required = entry["input_schema"].get("required", [])
            assert ("selection" in required) == (entry["name"] == "rebuild"), entry["name"]


def test_the_other_entries_need_no_selection(approval):
    """#335: an AI tool may call the other entries without a selection too: each says what is
    missing instead of the host refusing the call with "Woodwork: is required" (a message with
    no field name, as the app writes it). Their selection is the first field they declare, so
    their schemas ask for the order the fields are declared in: the pick control stays first in
    the dialog."""
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    entries = {e["name"]: e["input_schema"] for e in manifest["runtime"]["entries"]}
    # the cut list's Reply may be left out too: its fields stay in the order they are declared
    assert entries["cutlist"].get("x-solidcraft-field-order") == "declared"
    for name in ("material", "panel", "base", "bolts", "worktop", "drawing", "drawers"):
        schema = entries[name]
        assert "selection" not in schema.get("required", []), name
        assert list(schema["properties"])[0] == "selection", name
        assert schema.get("x-solidcraft-field-order") == "declared", schema.keys()


def anchors(markdown):
    """The heading anchors GitHub makes for a Markdown file: lowercase, punctuation removed,
    spaces to hyphens, and -1, -2... after a repeated one."""
    seen, found, fenced = {}, set(), False
    for line in markdown.splitlines():
        if line.lstrip().startswith(("```", "~~~")):
            fenced = not fenced
        match = not fenced and re.match(r"#{1,6}\s+(.*?)\s*#*\s*$", line)
        if not match:
            continue
        slug = re.sub(r"[^\w\- ]", "", match.group(1).lower()).replace(" ", "-")
        n = seen.get(slug, 0)
        seen[slug] = n + 1
        found.add(slug if n == 0 else f"{slug}-{n}")
    return found


def test_help_links_point_to_existing_headings(approval):
    # `x-solidcraft-help` (SolidCraft 0.50) opens a page: one into this repo's docs must name a
    # file that exists and a heading in it, so a renamed heading cannot leave a dead link.
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    ours = re.compile(r"https://github\.com/TomasDJo/solidcraft-woodwork/blob/main/([^#?]+)(?:#(.+))?$")
    for entry in manifest["runtime"]["entries"]:
        for name, field in entry["input_schema"]["properties"].items():
            link = field.get("x-solidcraft-help")
            match = link and ours.match(link)
            if not match:
                continue
            path, anchor = ROOT / match.group(1), match.group(2)
            at = f"{entry['name']}.{name}: {link}"
            assert path.is_file(), at
            assert anchor is None or anchor in anchors(path.read_text(encoding="utf-8")), at
    # GitHub's anchors, as the links will use them
    assert anchors("## Plinth / toe kick\n### Size by, drawer inside\n## Size by, drawer inside") == {
        "plinth--toe-kick", "size-by-drawer-inside", "size-by-drawer-inside-1"}
    assert anchors("```\n## Removed\n```\n## Kept") == {"kept"}


def test_workshop_listing_matches_the_plugin(approval):
    # solidcraft-workshop.json lists the release in the SolidCraft Workshop: its version and
    # package must be this release's, and its command groups the ones plugin.json may call.
    workshop = json.loads((ROOT / "solidcraft-workshop.json").read_text(encoding="utf-8"))
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    version = manifest["version"]
    assert workshop["version"] == version and workshop["id"] == manifest["id"], workshop["version"]
    assert {"asset": f"woodwork-{version}.zip", "role": "package"} in workshop["files"]
    groups = {c.split(".")[0] for c in manifest["runtime"]["commands"]}
    listed = {p.split(":")[1] for p in workshop["permissions"] if p.startswith("commands:")}
    assert listed >= groups, sorted(groups - listed)
    for f in workshop["files"]:
        assert "asset" in f or (ROOT / f["path"]).is_file(), f
    # SolidCraft offers the next release on the plugin's card, however it was installed: the
    # French fork's, so an upstream release does not replace it
    assert manifest["updates"] == {"github": "didlawowo/solidcraft-woodwork"}, manifest.get("updates")


def test_fuel_covers_apply_settings_on_a_bench(approval):
    """Apply settings rebuilds every cabinet and then runs Base and Worktop again, which used up
    500 million fuel on a back-to-back bench. Ask for 20 billion, well under SolidCraft's default
    host ceiling of 100 billion, so no user has to raise a preference."""
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    fuel = manifest["runtime"]["limits"]["fuel"]
    assert 10_000_000_000 <= fuel <= 100_000_000_000, fuel


def test_a_torsion_box_shows_nothing_it_refuses(approval):
    """With Construction Torsion box the Worktop dialog hides what a torsion box refuses or
    ignores (a side wing, the corner joint's mitre, a solid top's thickness, worktop stock), the
    torsion box's fields hide for Solid, and Material starts at Birch plywood (#380)."""
    from build import holds
    manifest = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    fields = next(e for e in manifest["runtime"]["entries"] if e["name"] == "worktop")["input_schema"]["properties"]
    shown = lambda key, values: holds(fields[key].get(WHEN, {"all": []}), values)
    torsion = {"construction": "torsion", "layout": "runs", "material": "Oak", "wing": "none"}
    for key in ("joint", "thickness", "stock_depth", "stock_length", "wing"):
        assert not shown(key, torsion), key
    # Side wing hidden matches nothing: its length and support hide with it
    for key in ("wing_length", "wing_support"):
        assert not shown(key, {**torsion, "wing": None}), key
    solid = {**torsion, "construction": "solid"}
    for key in ("box_height", "compartments", "compartments_y", "openings", "opening_margin"):
        assert shown(key, torsion) and not shown(key, solid), key
    rule = fields["material"]["x-solidcraft-defaults"][0]
    assert holds(rule["when"], torsion) and rule["value"] == "Birch plywood"
    assert not holds(rule["when"], solid) and fields["material"]["default"] == "Oak"
