#!/usr/bin/env python3
"""Fail before compiling a preview if a prepared scene is absent from the
independent same-App menu contract. No game artifacts/assets are needed."""
from pathlib import Path
import argparse
import re
import sys

SLUG = r"qa-[a-z0-9-]+"
PREPARER = re.compile(r"prepare-geral(\d+)-scenes\.ps1$")


def rust_slugs(text):
    return re.findall(r'"(' + SLUG + r')"', text)


def prepared_slugs(text):
    # Old groups declare executable, slug and required marker as a tuple;
    # signed groups use structured stage records with an explicit Slug.
    pairs = re.findall(r"@\(\s*'dot_qa_[^']+'\s*,\s*'(" + SLUG + r")'", text)
    signed = re.findall(r"\bSlug\s*=\s*'(" + SLUG + r")'", text)
    return pairs + signed


def expected_slugs(text, version):
    # Preserve the separately maintained expected-world QA contract. Merely
    # mentioning a slug somewhere in a test is insufficient: both its list
    # and conditional append must exist.
    flag = f"has_geral{version}"
    env = f"TECHCRAFT_TEST_GENERAL{version}_ROOT"
    match = re.search(r"let\s+" + flag + r"\s*=([^;]+);", text)
    if not match or env not in match.group(1) or "root.as_os_str()" not in match.group(1):
        raise ValueError(f"Geral {version}: missing exact-root conditional {flag}")
    inline = re.search(r"if\s+" + flag + r"\s*\{\s*expected\.extend\s*\(\s*\[(.*?)\]\s*\)\s*;?\s*\}", text, re.S)
    if inline:
        return rust_slugs(inline.group(1))
    name = f"scenes{version}"
    array = re.search(r"let\s+" + name + r"\s*=\s*\[(.*?)\]\s*;", text, re.S)
    append = re.search(r"if\s+" + flag + r"\s*\{\s*expected\.extend\s*\(\s*" + name + r"\s*\)\s*;?\s*\}", text)
    if not array or not append:
        raise ValueError(f"Geral {version}: missing expected-list append")
    return rust_slugs(array.group(1))


def validate(groups, rust, assembly):
    errors = []
    seen = set()
    total = 0
    for version, content in groups:
        prepared = prepared_slugs(content)
        if not prepared:
            errors.append(f"Geral {version}: preparer has no recognized scene declarations")
            continue
        try:
            expected = expected_slugs(rust, version)
        except ValueError as exc:
            errors.append(str(exc))
            continue
        total += len(prepared)
        if len(set(prepared)) != len(prepared) or len(set(expected)) != len(expected):
            errors.append(f"Geral {version}: duplicate slug")
        added = sorted(set(prepared) - set(expected))
        phantom = sorted(set(expected) - set(prepared))
        if added or phantom:
            errors.append(f"Geral {version}: menu mismatch; missing={added} extra={phantom}")
        overlap = sorted(seen.intersection(prepared))
        if overlap:
            errors.append(f"Geral {version}: reused slug from older group: {overlap}")
        seen.update(prepared)
        if f"TECHCRAFT_TEST_GENERAL{version}_ROOT" not in assembly:
            errors.append(f"Geral {version}: no environment handoff to App test")
    if errors:
        raise ValueError("\n".join(errors))
    return total


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--self-test", action="store_true")
    options = args.parse_args()
    here = Path(__file__).resolve().parent
    rust = (here.parent.parent / "src/render/qa_end_native.rs").read_text(encoding="utf-8")
    assembly = (here / "monta-previa-geral.ps1").read_text(encoding="utf-8")
    groups = sorted((int(PREPARER.fullmatch(p.name).group(1)), p.read_text(encoding="utf-8"))
                    for p in here.glob("prepare-geral*-scenes.ps1") if PREPARER.fullmatch(p.name))
    if not groups:
        raise ValueError("No staged scene groups")
    total = validate(groups, rust, assembly)
    if options.self_test:
        # Recreate the actual Geral25 failure (prepared scenes but no
        # matching independent expected-list append), plus duplicate and
        # missing env handoff. Refuse each before a Rust/Windows build.
        version, last = groups[-1]
        slug = prepared_slugs(last)[0]
        invalid = [
            (groups, re.sub(r"let\s+has_geral" + str(version) + r"\s*=", f"let missing_geral{version}=", rust, count=1), assembly),
            (groups, rust.replace(f'"{slug}"', '"qa-ghost-fixture"', 1), assembly),
            (groups[:-1] + [(version, last + f"\n@{{Slug='{slug}';RootMarker='fixture'}}")], rust, assembly),
            (groups, rust, assembly.replace(f"TECHCRAFT_TEST_GENERAL{version}_ROOT", "TECHCRAFT_TEST_MISSING_ROOT")),
        ]
        for case in invalid:
            try:
                validate(*case)
            except ValueError:
                continue
            raise ValueError("Invalid fixture unexpectedly passed")
        print("GENERAL_MENU_PREFLIGHT_NEGATIVE_OK missing_group=1 wrong_slug=1 duplicate=1 missing_root=1")
    print(f"GENERAL_MENU_PREFLIGHT_OK groups={len(groups)} staged_worlds={total}")


if __name__ == "__main__":
    try:
        main()
    except ValueError as exc:
        print(exc, file=sys.stderr)
        sys.exit(1)
