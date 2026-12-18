"""Build the French package of this fork and publish it as a GitHub release, in one command.

    python scripts/release_fork.py --dry-run        what would be built and published, nothing done
    python scripts/release_fork.py                  build woodwork-<version>-fr.<N>.zip, then release it
    python scripts/release_fork.py --number 8       that number instead of the last release's plus one
    python scripts/release_fork.py --test           also run the end-to-end tests before publishing
    python scripts/release_fork.py --notes notes.md the release notes from a file (default: the
                                                    commits since the last -fr release)

The release is built from origin/develop, with a clean working tree: what is published is what
the repository holds. The tag is v<version>-fr.<N>, <version> from plugin.json; the zip is the
release's only asset, the one Preferences > Plugins > Install plugin... takes.

Needs what build.py needs, and gh signed in with the right to create releases on origin.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COLOUR = sys.stdout.isatty() and not os.environ.get("NO_COLOR")


def say(kind, text):
    colours = {"OK": "32", "ERREUR": "31", "WARN": "33", "==>": "36"}
    prefix = f"{kind}:" if kind != "==>" else kind
    print(f"\033[{colours[kind]}m{prefix}\033[0m {text}" if COLOUR else f"{prefix} {text}", flush=True)


def fail(text):
    say("ERREUR", text)
    sys.exit(1)


def run(*args, env=None):
    done = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, env=env)
    if done.returncode:
        fail(f"{' '.join(args)}: {(done.stderr or done.stdout).strip()}")
    return done.stdout.strip()


def option(args, name):
    if name not in args:
        return None
    i = args.index(name)
    if i + 1 >= len(args) or args[i + 1].startswith("-"):
        fail(f"{name} needs a value.\n{__doc__}")
    value = args[i + 1]
    del args[i:i + 2]
    return value


def repository():
    url = run("git", "remote", "get-url", "origin")
    found = re.search(r"github\.com[:/](.+?/.+?)(?:\.git)?$", url)
    if not found:
        # Without the user:token@ a URL may carry.
        fail(f"origin is not a GitHub repository: {re.sub(r'//[^/@]*@', '//', url)}")
    return found.group(1)


def released(repo, version):
    """The -fr numbers already taken for this version: by a tag, or by a release (a draft has none)."""
    tags = run("gh", "api", f"repos/{repo}/tags", "--paginate", "--jq", ".[].name").split()
    tags += run("gh", "api", f"repos/{repo}/releases", "--paginate", "--jq", ".[].tag_name").split()
    pattern = re.compile(rf"^v{re.escape(version)}-fr\.(\d+)$")
    return sorted({int(found.group(1)) for tag in tags if (found := pattern.match(tag))})


def notes(since, version, number):
    log = run("git", "log", "--no-merges", "--format=- %s", f"{since}..origin/develop") if since else ""
    return "\n".join([
        f"Woodwork {version} with a French interface, built from this fork's `develop`.",
        "",
        f"**Install:** download `woodwork-{version}-fr.{number}.zip` below (under Assets), then in "
        "SolidCraft open **Preferences > Plugins > Install plugin...** and choose it, replacing the "
        "installed Woodwork.",
        "",
        *([f"Since `{since}`:", "", log] if log else []),
    ]) + "\n"


def main(argv):
    args = list(argv)
    dry = "--dry-run" in args
    test = "--test" in args
    args = [a for a in args if a not in ("--dry-run", "--test")]
    number, notes_file = option(args, "--number"), option(args, "--notes")
    if args:
        fail(f"unknown arguments: {' '.join(args)}\n{__doc__}")
    if number is not None and not number.isdigit():
        fail(f"--number takes a whole number, not {number}")
    if notes_file and not Path(notes_file).is_file():
        fail(f"no notes file {notes_file}")

    say("==>", "Checking the working tree")
    repo = repository()
    run("git", "fetch", "-q", "origin", "develop", "--tags")
    head, develop = run("git", "rev-parse", "HEAD"), run("git", "rev-parse", "origin/develop")
    # A dry run says what stops the release and goes on, to show the rest.
    stop = (lambda text: say("WARN", text + " (would stop the release)")) if dry else fail
    if head != develop:
        stop(f"HEAD is {head[:9]}, not origin/develop ({develop[:9]}): check out origin/develop first")
    dirty = [line for line in run("git", "status", "--porcelain").splitlines() if line]
    if dirty:
        stop("the working tree has changes; a release holds only what is committed:\n" + "\n".join(dirty))

    try:
        version = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))["version"]
    except (OSError, ValueError, KeyError) as error:
        fail(f"no version in plugin.json: {error!r}")
    numbers = released(repo, version)
    n = int(number) if number is not None else (numbers[-1] + 1 if numbers else 1)
    if n in numbers:
        stop(f"v{version}-fr.{n} is already released on {repo}")
    tag, zip_name = f"v{version}-fr.{n}", f"woodwork-{version}-fr.{n}.zip"
    since = f"v{version}-fr.{numbers[-1]}" if numbers else None
    body = Path(notes_file).read_text(encoding="utf-8") if notes_file else notes(since, version, n)
    say("OK", f"{repo}, develop at {develop[:9]}: release {tag} with {zip_name}"
        + (f" (last: {since})" if since else " (the first for this version)"))

    if dry:
        say("WARN", "dry run: nothing built, nothing published. The release notes would be:")
        print(body)
        say("==>", f"would run: WOODWORK_VERSION_SUFFIX=-fr.{n} python build.py {'' if test else '--no-test'}")
        say("==>", f"would run: gh release create {tag} dist/{zip_name} --repo {repo} --target {develop[:9]}")
        return

    say("==>", f"Building {zip_name}" + (" and running the end-to-end tests" if test else ""))
    env = {**os.environ, "WOODWORK_VERSION_SUFFIX": f"-fr.{n}"}
    built = subprocess.run([sys.executable, "build.py", *([] if test else ["--no-test"])], cwd=ROOT, env=env)
    if built.returncode:
        fail("build.py failed: nothing published")
    archive = ROOT / "dist" / zip_name
    if not archive.is_file():
        fail(f"build.py made no {archive.relative_to(ROOT)}")
    # build.py brings the Workshop listing up to date; a release must not leave the tree changed.
    if run("git", "status", "--porcelain", "--untracked-files=no"):
        fail("the build changed tracked files (git status): commit them on develop first, nothing published")

    say("==>", f"Publishing {tag}")
    with tempfile.NamedTemporaryFile("w", suffix=".md", delete=False, encoding="utf-8") as f:
        f.write(body)
    try:
        url = run("gh", "release", "create", tag, str(archive), "--repo", repo, "--target", develop,
                  "--title", f"Woodwork {version}-fr.{n}", "--notes-file", f.name)
    finally:
        os.unlink(f.name)
    say("OK", f"released: {url}")


if __name__ == "__main__":
    main(sys.argv[1:])
