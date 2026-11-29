"""Check the M2 specimen index against the compiled fence and host declarations."""

import argparse
import csv
from html.parser import HTMLParser
import re
import shlex
import subprocess
import sys
from collections import Counter
from pathlib import Path

CATALOG = Path(__file__).resolve().parent
ROOT = CATALOG.parents[1]
FAMILIES = set("SLPTIACHE")
REGISTRY_STATES = {"keep", "add", "remove"}


def rows(name):
    with (CATALOG / name).open(encoding="utf-8", newline="") as file:
        yield from csv.DictReader(file, delimiter="\t")


def read(path):
    return (ROOT / path).read_text(encoding="utf-8-sig")


def names(source, pattern):
    matches = re.findall(pattern, source, re.MULTILINE)
    if not matches:
        raise ValueError(f"source inventory matched nothing: {pattern}")
    return matches


def section(source, pattern):
    match = re.search(pattern, source, re.DOTALL)
    if not match:
        raise ValueError(f"source inventory missing section: {pattern}")
    return match.group(1)


def public_node_members(source):
    owner = None
    for line in source.splitlines():
        if re.match(r"^    \S", line) and not line.startswith(("    {", "    [")):
            declaration = re.match(r"^    public (?:\w+ )*(?:class|struct) (\w+)", line)
            owner = declaration.group(1) if declaration else None
        if owner is None or not line.startswith("        public "):
            continue
        signature = re.split(r"=>|\{|\(|;", line.strip(), 1)[0]
        signature = re.sub(r"<[^<>]*(?:<[^<>]*>[^<>]*)*>", "", signature)
        signature = signature.rstrip()
        fields = signature.split()
        if len(fields) < 3 or fields[-1] == owner:
            continue
        for name in re.split(r",\s*", re.sub(r"^.*?\s(\w+(?:,\s*\w+)*)$", r"\1", signature)):
            if not name.isidentifier():
                raise ValueError(f"unrecognized public member of {owner}: {line}")
            yield "api-member", f"{owner}.{name}"


def diagnostic_inventory():
    enum = section(read("crates/fence/src/diagnostic.rs"), r"pub enum DiagnosticCode\s*\{(.*?)\n\}")
    for item in names(enum, r"^\s*([A-Z]\w*),"):
        yield "diagnostic", item
    for item in names(read("crates/compiler/src/diag.rs"), r'^\s*pub const \w+: &str = "([\w]+)";'):
        yield "pack-diagnostic", item


def source_inventory():
    selector = section(read("crates/fence/src/css_rules.rs"),
                       r"else if let Some\(r\) = rest\.strip_prefix\(':'\).*?match name \{(.*?)\n\s*other =>")
    candidates = names(selector, r'^\s*"([\w-]+)"\s*=>')
    command = ["cargo", "run", "--locked", "--quiet", "-p", "yio-fence", "--example", "catalog_schema"]
    result = subprocess.run([*command, "--", *candidates], cwd=ROOT, check=True, stdout=subprocess.PIPE,
                            encoding="utf-8")
    for line in result.stdout.splitlines():
        family, item = line.split("\t")
        yield family, item

    # These registries are private to their Rust module or live in the managed host.
    def entries(family, source, pattern):
        return ((family, item) for item in names(source, pattern))

    attr = section(read("crates/fence/src/schema/attr.rs"), r"fn is_global_attr\b[^\{]+\{(.*?)\n\}")
    for item in names(attr, r'"([\w-]+)"'):
        yield "global", item + "*" if item.endswith("-") else item

    value_check = read("crates/fence/src/value_check.rs")
    sizes = section(value_check, r"const SIZE_UNITS:.*?=\s*&\[(.*?)\];")
    yield from entries("length-unit", sizes, r'"([^"]+)"')
    for item in sorted(set(names(value_check, r'"env\((safe-area-inset-[a-z]+)\)"'))):
        yield "environment", item
    mapping = read("crates/runtime/src/style/mapping.rs")
    for family, function in (("gradient", "parse_gradient"), ("shape", "parse_clip_path")):
        body = section(mapping, rf"pub fn {function}\b.*?\{{(.*?)\n\}}")
        yield from entries(family, body, r'strip_prefix\("([\w-]+)\("\)')
    extent = section(mapping, r"fn radial_size_keyword\b.*?\{(.*?)\n\}")
    yield from entries("radial-extent", extent, r'^\s*"([\w-]+)"\s*=>')
    for family, array in [("filter", "FILTER_FNS"), ("transform", "TRANSFORM_FNS")]:
        values = section(value_check, rf"const {array}:.*?=\s*&\[(.*?)\];")
        yield from entries(family, values, r'"([\w-]+)"')
    ease = section(mapping, r"fn css_ease_keyword\b.*?\{(.*?)\n\}")
    yield from entries("ease", ease, r'^\s*"([\w-]+)"\s*=>')
    yield from diagnostic_inventory()
    bridge = read("crates/compiler/src/bridge.rs").split("#[cfg(test)]", 1)[0]
    runtime_attrs = read("crates/fence/src/selector.rs").split("pub(crate) fn", 1)[0]
    idrefs = section(read("crates/fence/src/structural.rs"), r"const ARIA_IDREF_ATTRS:.*?=\s*&\[(.*?)\];")
    for item in sorted(set(names(bridge + runtime_attrs + idrefs, r'"((?:aria|data)-[\w-]+)"'))):
        yield "control-attr", item

    events = read("bindings/dotnet/core/Public/Yio.EventType.cs")
    yield from entries("event", events, r"^\s+([A-Z]\w*)\s*=\s*\d+,?")
    nodes = read("bindings/dotnet/core/Public/Yio.Nodes.cs")
    yield from entries("api-type", nodes,
                       r"^    public (?:[\w]+ )*(?:class|struct) ([A-Z]\w*)")
    yield from public_node_members(nodes)
    driver = "public partial class GodotStageDriver"
    for path in sorted((ROOT / "hosts/godot/dotnet").glob("*.cs")):
        source = path.read_text(encoding="utf-8-sig")
        if driver not in source:
            continue
        prefix, host = source.split(driver, 1)
        yield from (("api-type", name) for name in re.findall(r"public sealed class (\w+)", prefix))
        yield from public_node_members(prefix)
        yield from entries("host", host, r"^        (?:\[Export\] )?public "
                           r"(?:(?:virtual|override) )?[\w.,<>\[\]]+ (\w+)\s*(?=[(;={])")

    cli = read("crates/cli/src/main.rs")
    resources = read("crates/cli/src/resources.rs")
    for prefix, code, enum in [("", cli, "Command"), ("package/", cli, "PackageEdit"),
                               ("atlas/", resources, "AtlasCommand"), ("font/", resources, "FontCommand")]:
        variants = section(code, rf"enum {enum}\s*\{{(.*?)\n\}}")
        for variant in names(variants, r"^    ([A-Z]\w*)\s*[,({]"):
            yield "cli", prefix + variant.lower()


def check_legacy(directory, legacy):
    if not (directory / "lab.html").is_file():
        raise ValueError(f"legacy catalog not found: {directory}/lab.html")
    pages = {p.stem for p in directory.glob("*.html") if p.stem != "lab"}
    pages.update(f"components/{p.stem}" for p in (directory / "components").glob("*.html"))
    lab = (directory / "lab.html").read_text(encoding="utf-8-sig")
    chapters = names(lab, r'class="section-title">\s*(\d+)\s*·')
    pages.update(f"lab#{chapter}" for chapter in chapters)
    return [f"legacy chapter/page {item}: missing from one side of the crosswalk"
            for item in sorted(legacy ^ pages)]


class CatalogLinks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.targets = []

    def handle_starttag(self, tag, attrs):
        ident = dict(attrs).get("id", "")
        if tag == "button" and re.fullmatch(r"open-[A-Z]\d\d(?:_[a-z0-9_]+)?", ident):
            self.targets.append(ident[5:])


def check_museum(specimens, require_all):
    directory = ROOT / "examples/museum/ui/museum"
    pages = {path.stem for path in directory.glob("[A-Z][0-9][0-9].html")}
    details = {path.stem for path in directory.glob("[A-Z][0-9][0-9]_*.html")}
    destinations = {}
    for key in pages | details:
        links = CatalogLinks()
        links.feed((directory / (key + ".html")).read_text(encoding="utf-8"))
        destinations[key] = set(links.targets)
    links = CatalogLinks()
    links.feed((directory / "home.html").read_text(encoding="utf-8-sig"))
    navigation = Counter(links.targets)
    errors = [f"{key}: unknown museum specimen" for key in sorted(pages - specimens.keys())]
    for key, targets in sorted(destinations.items()):
        for missing in sorted(targets - destinations.keys()):
            errors.append(f"{key}: navigation target {missing} has no page")
    for detail in sorted(details):
        parent = detail.partition("_")[0]
        if detail not in destinations.get(parent, set()) or parent not in destinations[detail]:
            errors.append(f"{detail}: missing navigation to or from {parent}")
    from home import render
    if (directory / "home.html").read_text(encoding="utf-8") != render():
        errors.append("museum directory or search terms are stale; run python tools/catalog/home.py")
    for key in sorted(pages | navigation.keys()):
        if key not in pages or navigation[key] != 1:
            errors.append(f"{key}: page present={key in pages}, catalog links={navigation[key]}")
    missing = sorted(specimens.keys() - pages)
    if require_all:
        errors.extend(f"{key}: missing museum page" for key in missing)
    print(f"{len(pages)} catalog pages, {len(details)} detail pages, {len(missing)} planned pages missing.")
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", action="store_true",
                        help="also fail until every M2 registry addition/removal has landed")
    parser.add_argument("--legacy", type=Path, metavar="PAGE_DIRECTORY",
                        help="compare with pages and chapters of the original showcase checkout")
    parser.add_argument("--museum", action="store_true",
                        help="require a real navigable museum page for every planned specimen, including engineering")
    args = parser.parse_args()

    errors = []
    specimens = {}
    legacy = set()
    for row in rows("specimens.tsv"):
        key = row["id"]
        if not re.fullmatch(r"[SLPTIACHE][0-9]{2}", key) or key in specimens:
            errors.append(f"invalid or duplicate ID: {key}")
        if not all(row.values()):
            errors.append(f"incomplete specimen: {key}")
        specimens[key] = row
        legacy.update(set(row["legacy"].split()) - {"—"})
    if set(key[0] for key in specimens) != FAMILIES:
        errors.append("the eight categories and engineering must all have specimens")

    mapping = {}
    for row in rows("coverage.tsv"):
        key, state, family = row["id"], row["state"], row["family"]
        if key not in specimens or state not in REGISTRY_STATES or not row["members"]:
            errors.append(f"invalid coverage row: {row}")
        for member in shlex.split(row["members"]):
            entry = (family, member)
            if entry in mapping:
                errors.append(f"duplicate primary registration: {entry} ({mapping[entry][0]}, {key})")
            mapping[entry] = (key, state)

    actual = set(source_inventory())
    pending = []
    for family, item in sorted(actual - mapping.keys()):
        errors.append(f"unassigned registry entry: {family} {item}")
    for entry, (key, state) in mapping.items():
        if entry not in actual and state == "keep":
            errors.append(f"{key}: obsolete registration: {' '.join(entry)}")
        if (state == "add" and entry not in actual) or (state == "remove" and entry in actual):
            pending.append(f"{key}: {state} {' '.join(entry)}")

    if args.legacy:
        errors.extend(check_legacy(args.legacy, legacy))
    errors.extend(check_museum(specimens, args.museum))
    if args.target:
        errors.extend(pending)
    for error in errors:
        print(error, file=sys.stderr)
    counts = Counter(key[0] for key in specimens)
    print(f"{len(specimens)} specimen definitions {dict(counts)}; {len(actual)} current registry "
          f"entries; {len(pending)} pending M2 registry changes; {len(errors)} errors.")
    print("Registration only. Visual, input, runtime and device outcomes need execution evidence.")
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
