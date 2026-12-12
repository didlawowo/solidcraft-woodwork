"""Check a translation of plugin.json against the English manifest it starts from.

    python scripts/check_translation.py                      every entry
    python scripts/check_translation.py --entries cabinet    only these entries may change

Only the texts a user reads may differ: `title`, `description`, a slot's `name`,
`x-solidcraft-section` and the ribbon group's `label`. Everything else (field keys, `const`,
`default`, `required`, visibility rules, help links, icons, commands) must stay byte for byte the
English one, or old cabinets and scripts stop working. Exit 1 on the first difference found.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXT_KEYS = {"title", "description", "x-solidcraft-section", "label"}


def texts_out(node, key=None, parent=None):
    """`node` with every translatable text replaced by a marker."""
    if isinstance(node, dict):
        return {k: texts_out(v, k, key) for k, v in node.items()}
    if isinstance(node, list):
        return [texts_out(v, key, parent) for v in node]
    if isinstance(node, str) and (key in TEXT_KEYS or (key == "name" and parent == "slots")):
        return "<text>"
    return node


def walk_texts(node, path="", key=None, parent=None):
    """(path, text) of every translatable text."""
    if isinstance(node, dict):
        for k, v in node.items():
            yield from walk_texts(v, f"{path}/{k}", k, key)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            yield from walk_texts(v, f"{path}[{i}]", key, parent)
    elif isinstance(node, str) and (key in TEXT_KEYS or (key == "name" and parent == "slots")):
        yield path, node


def first_difference(a, b, path=""):
    if type(a) is not type(b):
        return path or "/"
    if isinstance(a, dict):
        if list(a) != list(b):
            return f"{path} (keys or their order)"
        for k in a:
            found = first_difference(a[k], b[k], f"{path}/{k}")
            if found:
                return found
        return None
    if isinstance(a, list):
        if len(a) != len(b):
            return f"{path} (length)"
        for i, (x, y) in enumerate(zip(a, b)):
            found = first_difference(x, y, f"{path}[{i}]")
            if found:
                return found
        return None
    return None if a == b else path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--entries", nargs="*", help="the entries this change may translate")
    parser.add_argument("--manifest", default=str(ROOT / "plugin.json"))
    parser.add_argument("--english", default=str(ROOT / "fr" / "plugin.en.json"))
    parser.add_argument("--base", default="origin/develop",
                        help="git ref of the base branch: with --entries, what lies outside the lot must equal it")
    args = parser.parse_args()
    fr = json.loads(Path(args.manifest).read_text(encoding="utf-8"))
    en = json.loads(Path(args.english).read_text(encoding="utf-8"))
    where = first_difference(texts_out(en), texts_out(fr))
    if where:
        print(f"ERREUR: plugin.json differs outside the texts at {where}")
        return 1
    if args.entries is not None:
        # outside the lot, nothing changes from the base branch (earlier lots included)
        shown = subprocess.run(["git", "-C", str(ROOT), "show", f"{args.base}:plugin.json"],
                               capture_output=True, text=True)
        if shown.returncode != 0:
            print(f"ERREUR: cannot read plugin.json at {args.base}: {shown.stderr.strip()}")
            return 1
        base = json.loads(shown.stdout)
        allowed = set(args.entries)
        for e_base, e_fr in zip(base["runtime"]["entries"], fr["runtime"]["entries"]):
            if e_base["name"] not in allowed and e_base != e_fr:
                print(f"ERREUR: entry {e_base['name']} changed, outside this lot's entries")
                return 1
        if {k: v for k, v in base.items() if k != "runtime"} != {k: v for k, v in fr.items() if k != "runtime"} \
                or base["runtime"].get("ribbon_groups") != fr["runtime"].get("ribbon_groups"):
            print("ERREUR: the manifest's header or ribbon group changed, outside this lot")
            return 1
    english = dict(walk_texts(en))
    left = [p for p, t in walk_texts(fr) if english.get(p) == t and any(c.isalpha() for c in t)
            and (args.entries is None or any(f"/entries[{i}]" in p for i, e in enumerate(en["runtime"]["entries"])
                                             if e["name"] in args.entries))]
    print(f"OK: structure unchanged; {len(left)} text(s) still identical to English")
    for path in left[:40]:
        print(f"  {path}: {english[path]!r}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
