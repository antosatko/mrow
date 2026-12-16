#!/usr/bin/env python3
"""Find and fix the strings a translation is missing or has out of date.

English (assets/strings/en.json) is the source of every string. A translation
needs work where it lacks a key, where English changed after the key was
translated, or where it keeps a key English no longer has. This tool lists
only those strings, lets you fill them in (by editing a diff file or at a
prompt), and merges the result back. See assets/strings/README.md.

To know whether English changed since a string was translated, each
translation has a snapshot of the English it was translated from:
assets/strings/sources/<id>.json. The tool keeps it up to date; commit it with
the translation. The game does not read it.

Commands (run from the repository root):

  diff ENGLISH TRANSLATION [-o FILE] [--fix] [--prune]
      Print (or write to FILE) a diff file with only the strings that need
      work. --fix asks for each one at the prompt and saves the answers.
      --prune removes keys English no longer has.
  apply DIFF [--prune] [--force]
      Merge the translations filled in DIFF into its translation file.
  status ENGLISH [TRANSLATION ...] [--check]
      Count what each translation needs. --check exits 1 if anything does.
  compare OLD NEW
      Strings added, removed, or changed between two files of one language,
      such as English before and after an edit. A file can be read from git
      as git:REV:PATH, for example git:HEAD:assets/strings/en.json.
  baseline ENGLISH TRANSLATION
      Record that every string the translation has matches current English.
      Use once for a translation made before snapshots, or after reviewing
      it by hand.

Uses only the Python standard library.
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ARG = re.compile(r"(?<!\{)\{([A-Za-z_][A-Za-z0-9_]*)\}(?!\})")
GATE = re.compile(r"(?<!\{)\{(censor|hide) ([A-Za-z0-9_-]+): ")
DIFF_FORMAT = "mrow-strings-diff/1"


# Reading and writing strings files


def read_text(spec):
    """File contents; `git:REV:PATH` reads PATH at revision REV."""
    if spec.startswith("git:"):
        rev, _, path = spec[4:].partition(":")
        result = subprocess.run(
            ["git", "show", f"{rev}:{path}"], capture_output=True, check=False
        )
        if result.returncode != 0:
            sys.exit(f"git show {rev}:{path} failed: {result.stderr.decode().strip()}")
        return result.stdout.decode("utf-8")
    return Path(spec).read_text(encoding="utf-8")


def flatten(tree, prefix="", out=None):
    """Dotted keys to values; `$` keys are metadata and left out."""
    out = {} if out is None else out
    for key, value in tree.items():
        if key.startswith("$"):
            continue
        path = f"{prefix}{key}"
        if isinstance(value, dict):
            flatten(value, f"{path}.", out)
        else:
            out[path] = value
    return out


def load_table(spec):
    """(metadata, flat strings) of a strings file; a missing file is empty."""
    if not spec.startswith("git:") and not Path(spec).exists():
        return {}, {}
    tree = json.loads(read_text(spec))
    meta = {key: value for key, value in tree.items() if key.startswith("$")}
    return meta, flatten(tree)


def newline_of(path):
    try:
        return "\r\n" if b"\r\n" in Path(path).read_bytes()[:4096] else "\n"
    except FileNotFoundError:
        return "\n"


def write_json(path, data, newline=None):
    newline = newline or newline_of(path)
    text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_bytes(text.replace("\n", newline).encode("utf-8"))


def nest(flat, order):
    """Nested object of `flat`, keys in `order` first (English order)."""
    tree = {}
    keys = [key for key in order if key in flat]
    keys += [key for key in flat if key not in order]
    for key in keys:
        node = tree
        *parents, leaf = key.split(".")
        for part in parents:
            node = node.setdefault(part, {})
        node[leaf] = flat[key]
    return tree


def write_translation(path, meta, strings, english_order):
    data = {"$schema": meta.get("$schema", "./strings.schema.json")}
    data["$language"] = meta.get("$language", Path(path).stem)
    data.update({key: value for key, value in meta.items() if key not in data})
    data.update(nest(strings, english_order))
    write_json(path, data)


def source_path(translation):
    """The snapshot of English a translation was translated from."""
    path = Path(translation)
    return path.parent / "sources" / path.name


def load_sources(translation):
    path = source_path(translation)
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


def write_sources(translation, sources):
    write_json(source_path(translation), dict(sorted(sources.items())), newline_of(translation))


# Comparing


def structure(value):
    """Arguments and gates a string uses, which a translation must keep."""
    texts = value if isinstance(value, list) else [value]
    args = sorted({name for text in texts for name in ARG.findall(text)})
    gates = sorted({f"{kind} {fact}" for text in texts for kind, fact in GATE.findall(text)})
    return args, gates


def structure_problem(english, translation):
    if isinstance(english, list) != isinstance(translation, list):
        return "English is a list of paragraphs; so must the translation be" if isinstance(
            english, list
        ) else "English is one string; so must the translation be"
    want, have = structure(english), structure(translation)
    if want[0] != have[0]:
        return f"arguments {have[0]} differ from English {want[0]}"
    if want[1] != have[1]:
        return f"gates {have[1]} differ from English {want[1]}"
    return None


def outstanding(english, translation, sources):
    """Entries that need work: (key, status, English, previous English, current)."""
    entries = []
    for key, value in english.items():
        if key not in translation:
            entries.append((key, "missing", value, None, None))
        elif key in sources and sources[key] != value:
            entries.append((key, "changed", value, sources[key], translation[key]))
    excess = [key for key in translation if key not in english]
    return entries, excess


def empty_like(value):
    return ["" for _ in value] if isinstance(value, list) else ""


def is_filled(value):
    if isinstance(value, list):
        return bool(value) and all(isinstance(text, str) and text.strip() for text in value)
    return isinstance(value, str) and bool(value.strip())


def build_diff(english_path, translation_path, entries, excess, language):
    strings = {}
    for key, status, value, previous, current in entries:
        entry = {"status": status, "english": value}
        if previous is not None:
            entry["previous_english"] = previous
            entry["current_translation"] = current
        entry["translation"] = empty_like(value)
        strings[key] = entry
    return {
        "$format": DIFF_FORMAT,
        "$about": (
            "Fill in each \"translation\" (keep {arguments}, gates, and link ids; "
            "copy current_translation if it still fits), then run: "
            f"python tools/strings_diff.py apply <this file>. Empty ones are skipped."
        ),
        "$english": str(english_path),
        "$translation": str(translation_path),
        "$language": language,
        "strings": strings,
        "excess": excess,
    }


# Commands


def merge(english_path, translation_path, filled, prune, force):
    """Writes `filled` (key -> translation) into the translation file and its
    snapshot. Returns (applied, rejected)."""
    _, english = load_table(english_path)
    meta, translation = load_table(translation_path)
    sources = load_sources(translation_path)
    if not sources and translation:
        # A translation made before snapshots: its untouched strings are taken
        # to match current English, so they are not all reported as changed.
        sources = {key: english[key] for key in translation if key in english}
    applied, rejected = [], []
    for key, value in filled.items():
        if key not in english:
            rejected.append((key, "English has no such key"))
            continue
        problem = structure_problem(english[key], value)
        if problem and not force:
            rejected.append((key, problem))
            continue
        translation[key] = value
        sources[key] = english[key]
        applied.append(key)
    if prune:
        for key in [key for key in translation if key not in english]:
            del translation[key]
            sources.pop(key, None)
    sources = {key: value for key, value in sources.items() if key in translation}
    write_translation(translation_path, meta, translation, list(english))
    write_sources(translation_path, sources)
    return applied, rejected


def report(applied, rejected, translation_path):
    print(f"{translation_path}: applied {len(applied)} string(s).")
    for key, problem in rejected:
        print(f"  not applied: {key}: {problem} (fix it, or use --force)")


def ask(entry_key, status, english, previous, current):
    """Prompts for one string. Returns the translation, or None to skip."""
    print(f"\n[{status}] {entry_key}")
    if previous is not None:
        print(f"  English was: {previous!r}")
    print(f"  English:     {english!r}")
    if current is not None:
        print(f"  Current:     {current!r}")
    hint = "Enter skips" + (", = keeps the current translation" if current is not None else "")
    if isinstance(english, list):
        answer = []
        for index, paragraph in enumerate(english):
            line = input(f"  paragraph {index + 1}/{len(english)} ({hint}): {paragraph!r}\n  > ")
            if line == "=" and current is not None:
                return current
            if not line.strip():
                return None
            answer.append(line)
        return answer
    line = input(f"  ({hint}) > ")
    if line == "=" and current is not None:
        return current
    return line if line.strip() else None


def cmd_diff(args):
    _, english = load_table(args.english)
    meta, translation = load_table(args.translation)
    sources = load_sources(args.translation)
    entries, excess = outstanding(english, translation, sources)
    if args.fix:
        filled = {}
        try:
            for entry in entries:
                answer = ask(*entry)
                if answer is not None:
                    filled[entry[0]] = answer
        except (EOFError, KeyboardInterrupt):
            print("\nStopped; saving the answers given so far.")
        applied, rejected = merge(args.english, args.translation, filled, args.prune, False)
        report(applied, rejected, args.translation)
        return
    if args.prune and excess:
        applied, _ = merge(args.english, args.translation, {}, True, False)
        print(f"Removed {len(excess)} key(s) English no longer has.", file=sys.stderr)
        excess = []
    diff = build_diff(args.english, args.translation, entries, excess, meta.get("$language", ""))
    if args.output:
        write_json(args.output, diff, "\n")
        print(
            f"{len(entries)} string(s) need work, {len(excess)} excess; wrote {args.output}",
            file=sys.stderr,
        )
    else:
        print(json.dumps(diff, ensure_ascii=False, indent=2))


def cmd_apply(args):
    diff = json.loads(Path(args.diff).read_text(encoding="utf-8"))
    if diff.get("$format") != DIFF_FORMAT:
        sys.exit(f"{args.diff} is not a strings diff ({DIFF_FORMAT})")
    english_path = args.english or diff["$english"]
    translation_path = args.translation or diff["$translation"]
    filled = {}
    for key, entry in diff.get("strings", {}).items():
        value = entry.get("translation") if isinstance(entry, dict) else entry
        if is_filled(value):
            filled[key] = value
    if not Path(translation_path).exists() and diff.get("$language"):
        write_json(translation_path, {"$language": diff["$language"]}, "\n")
    applied, rejected = merge(english_path, translation_path, filled, args.prune, args.force)
    report(applied, rejected, translation_path)
    skipped = len(diff.get("strings", {})) - len(applied) - len(rejected)
    if skipped:
        print(f"  {skipped} string(s) left empty; they still need translating.")


def cmd_status(args):
    _, english = load_table(args.english)
    translations = args.translations or sorted(
        str(path)
        for path in Path(args.english).parent.glob("*.json")
        if path.name != Path(args.english).name and not path.name.endswith(".schema.json")
    )
    needs_work = False
    for path in translations:
        _, translation = load_table(path)
        entries, excess = outstanding(english, translation, load_sources(path))
        missing = sum(1 for entry in entries if entry[1] == "missing")
        changed = len(entries) - missing
        bad = [
            key
            for key, value in translation.items()
            if key in english and structure_problem(english[key], value)
        ]
        snapshot = "" if source_path(path).exists() else " (no snapshot: run baseline)"
        print(
            f"{path}: {missing} missing, {changed} changed in English, "
            f"{len(excess)} excess, {len(bad)} with wrong arguments{snapshot}"
        )
        for key in bad:
            print(f"  {key}: {structure_problem(english[key], translation[key])}")
        needs_work |= bool(entries or excess or bad)
    if args.check and needs_work:
        sys.exit(1)


def cmd_compare(args):
    _, old = load_table(args.old)
    _, new = load_table(args.new)
    result = {
        "added": {key: new[key] for key in new if key not in old},
        "removed": {key: old[key] for key in old if key not in new},
        "changed": {
            key: {"old": old[key], "new": new[key]}
            for key in new
            if key in old and old[key] != new[key]
        },
    }
    print(json.dumps(result, ensure_ascii=False, indent=2))


def cmd_baseline(args):
    _, english = load_table(args.english)
    _, translation = load_table(args.translation)
    sources = {key: english[key] for key in translation if key in english}
    write_sources(args.translation, sources)
    print(f"Recorded {len(sources)} string(s) as translated from current English in {source_path(args.translation)}.")


def main():
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter
    )
    commands = parser.add_subparsers(dest="command", required=True)

    diff = commands.add_parser("diff", help="list the strings a translation needs")
    diff.add_argument("english")
    diff.add_argument("translation")
    diff.add_argument("-o", "--output", help="write the diff file here instead of printing it")
    diff.add_argument("--fix", action="store_true", help="ask for each string at the prompt")
    diff.add_argument("--prune", action="store_true", help="remove keys English no longer has")
    diff.set_defaults(run=cmd_diff)

    apply = commands.add_parser("apply", help="merge a filled-in diff file")
    apply.add_argument("diff")
    apply.add_argument("--english", help="override the diff's English file")
    apply.add_argument("--translation", help="override the diff's translation file")
    apply.add_argument("--prune", action="store_true", help="remove keys English no longer has")
    apply.add_argument("--force", action="store_true", help="apply strings whose arguments differ")
    apply.set_defaults(run=cmd_apply)

    status = commands.add_parser("status", help="count what each translation needs")
    status.add_argument("english")
    status.add_argument("translations", nargs="*")
    status.add_argument("--check", action="store_true", help="exit 1 if anything needs work")
    status.set_defaults(run=cmd_status)

    compare = commands.add_parser("compare", help="strings changed between two files")
    compare.add_argument("old")
    compare.add_argument("new")
    compare.set_defaults(run=cmd_compare)

    baseline = commands.add_parser("baseline", help="mark a translation as up to date")
    baseline.add_argument("english")
    baseline.add_argument("translation")
    baseline.set_defaults(run=cmd_baseline)

    # Strings are not ASCII; pipes on Windows default to the locale encoding.
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
