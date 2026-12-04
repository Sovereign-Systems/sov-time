#!/usr/bin/env python3
"""Authenticate before inspecting/extracting one admitted external tool binary.

This helper performs no download and never learns its expected digest from the
downloaded archive. The expected digest comes from reviewed committed policy.
"""
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import sys
import tarfile


def verify_and_extract(policy_path, tool_id, archive_path, destination):
    policy = json.loads(Path(policy_path).read_text())
    record = next(item for item in policy["tools"] if item["id"] == tool_id)
    expected = record.get("sha256")
    if not isinstance(expected, str) or len(expected) != 64 or any(c not in "0123456789abcdef" for c in expected):
        raise ValueError("tool archive digest is unresolved; extraction prohibited")
    archive = Path(archive_path)
    limit = 64 * 1024 * 1024
    with archive.open("rb") as handle:
        archive_bytes = handle.read(limit + 1)
    if len(archive_bytes) > limit:
        raise ValueError("tool archive exceeds the 64 MiB admission cap")
    if hashlib.sha256(archive_bytes).hexdigest() != expected:
        raise ValueError("tool archive SHA-256 mismatch")
    member_name = record["binary_member"]
    with tarfile.open(fileobj=io.BytesIO(archive_bytes), mode="r:gz") as bundle:
        selected = []
        for member_count, item in enumerate(bundle, 1):
            if member_count > 32 or item.size > limit:
                raise ValueError("unexpected tool archive inventory")
            path = PurePosixPath(item.name)
            if path.is_absolute() or ".." in path.parts or item.issym() or item.islnk() or not (item.isfile() or item.isdir()):
                raise ValueError("unsafe or unsupported archive entry")
            if item.name == member_name:
                selected.append(item)
        if len(selected) != 1 or not selected[0].isfile() or not 0 < selected[0].size <= 64 * 1024 * 1024:
            raise ValueError("expected unique executable member missing or invalid")
        stream = bundle.extractfile(selected[0])
        if stream is None:
            raise ValueError("executable member unavailable")
        payload = stream.read(selected[0].size + 1)
        if len(payload) != selected[0].size:
            raise ValueError("archive member length mismatch")
    out = Path(destination)
    with out.open("xb") as handle:
        handle.write(payload)
    out.chmod(0o755)
    return {"tool_id": tool_id, "archive_sha256": expected,
            "binary_sha256": hashlib.sha256(payload).hexdigest(), "binary_bytes": len(payload)}


if __name__ == "__main__":
    try:
        if len(sys.argv) != 5:
            raise ValueError("usage: verify-tool-archive.py POLICY TOOL_ID ARCHIVE DESTINATION")
        print(json.dumps(verify_and_extract(*sys.argv[1:]), sort_keys=True))
    except (OSError, ValueError, KeyError, StopIteration, tarfile.TarError) as error:
        print(str(error), file=sys.stderr)
        raise SystemExit(1)
