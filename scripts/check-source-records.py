#!/usr/bin/env python3
"""Check the physical Rust inventory and its cross-references against the worktree."""

import hashlib
import json
from pathlib import Path
import subprocess
import tomllib


def table(path, section):
    return tomllib.loads(Path(path).read_text())[section]


def index(records, field):
    result = {}
    for row in records:
        value = row[field]
        if value in result:
            raise ValueError(f"Duplicate {field}: {value}")
        result[value] = row
    return result


def verify():
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "*.rs"]).decode().split("\0")
    paths = sorted(set(filter(None, tracked)))
    identities = tomllib.loads(Path("governance/source-identities.toml").read_text())
    sources = index(identities["source"], "path")
    ids = index(identities["source"], "file_id")
    records = [
        *Path("crates").glob("*/structure.toml"),
        *Path("apps").glob("*/structure.toml"),
        *Path("verification").glob("*/structure.toml"),
    ]
    structure = [tomllib.loads(path.read_text()) for path in records]
    units = index([unit for crate in structure for unit in crate["unit"]], "path")
    owners = index(table("governance/ownership.toml", "owner"), "id")
    invariants = index(table("governance/invariants.toml", "invariant"), "id")
    profiles = index(table("governance/contexts.toml", "profile"), "id")
    tuples = index(table("governance/contexts.toml", "tuple_ref"), "id")
    security = index(table("governance/contexts.toml", "security_class"), "id")
    controls = index(table("governance/verification-controls.toml", "control"), "id")
    retired = index(table("governance/retired-paths.toml", "retired_path"), "path")
    if set(paths) != sources.keys() or set(paths) != units.keys() or set(paths) & retired.keys():
        raise ValueError("Active source, component or retired path sets disagree")
    for path in paths:
        raw = Path(path).read_bytes()
        marker = json.loads(raw.splitlines()[0].decode().removeprefix("// sovereign-rust/v1 "))
        expected = sources[path]
        blob = subprocess.check_output(["git", "hash-object", "--", path], text=True).strip()
        unit = units[path]
        if (hashlib.sha256(raw).hexdigest(), blob, len(raw), len(raw.splitlines()), marker["id"]) != (
            expected["sha256"], expected["git_blob_sha"], expected["bytes"], expected["lines"], expected["file_id"]
        ) or unit["file_id"] != marker["id"] or unit["content_identity_ref"] != marker["id"]:
            raise ValueError(f"Source identity drift: {path}")
        for field, catalog in (
            ("invariant_refs", invariants), ("profile_refs", profiles), ("tuple_refs", tuples),
            ("verification_control_refs", controls), ("additional_crate_refs", owners),
        ):
            missing = set(unit.get(field, [])) - catalog.keys()
            if missing:
                raise ValueError(f"Unresolved {field} references in {path}: {sorted(missing)}")
        if unit["semantic_owner_ref"] not in owners or unit["security_class_ref"] not in security:
            raise ValueError(f"Unresolved owner or security class for {path}")
    for crate in structure:
        for unit in crate.get("inline_unit", []):
            if unit["parent_file_ref"] not in ids:
                raise ValueError(f"Unresolved inline parent: {unit['unit_id']}")
    for invariant_id, invariant in invariants.items():
        if invariant["current_owner_ref"] not in owners or set(invariant.get("supporting_owner_refs", [])) - owners.keys():
            raise ValueError(f"Unresolved invariant ownership: {invariant_id}")
    pairs = [[path, sources[path]["sha256"]] for path in paths]
    digest = hashlib.sha256((json.dumps(pairs, separators=(",", ":")) + "\n").encode()).hexdigest()
    if digest != identities["source_set_sha256"]:
        raise ValueError("Source-set digest mismatch")
    print(f"{len(paths)} physical Rust sources; {len(invariants)} invariants; combined SHA-256 {digest}")


if __name__ == "__main__":
    verify()
