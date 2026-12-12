"""Compare the locally registered Draft 2020-12 schema with Rust portable DTOs."""
import base64
from collections import defaultdict
import copy
import json
from pathlib import Path
from runpy import run_path
import subprocess
import sys

qa = run_path("tools/check_spec.py")
schemas = qa["schemas"]
registry = qa["registry"]
name = "export-bundle.v1.schema.json"
root = schemas[name]
validator = qa["validators"][name].evolve(schema={"$ref": root["$id"] + "#/$defs/record"})
fixture = qa["strict_json"](Path(sys.argv[2]))
qa["validators"][name].validate(fixture)
records = fixture["part"]["records"]
chunks = defaultdict(dict)
for row in records:
    if row["type"] == "record_chunk":
        chunk = row["data"]
        encoded = chunk["bytes_base64url"]
        chunks[chunk["owner_type"], chunk["owner_id"]][chunk["index"]] = base64.urlsafe_b64decode(
            encoded + "=" * (-len(encoded) % 4)
        )
records.extend(json.loads(b"".join(parts[key] for key in sorted(parts))) for parts in chunks.values())


def paths(item, parent=()):
    if isinstance(item, dict):
        yield parent
        for name, value in item.items():
            yield from paths(value, parent + (name,))
    elif isinstance(item, list):
        for index, value in enumerate(item[:1]):
            yield from paths(value, parent + (index,))


def locate(item, path):
    for step in path:
        item = item[step]
    return item


def encode(item):
    return json.dumps(item, ensure_ascii=False, separators=(",", ":"))


required_kinds = {
    "profile", "game", "active_game", "analysis_tree", "study", "puzzle", "fsrs_event",
    "fsrs_schedule", "review_report", "review_checkpoint", "setting", "bot_roster",
    "bot_reference", "favorite", "server_receipt", "record_chunk",
}
assert {record["type"] for record in records} == required_kinds
cases = []
for record in records:
    validator.validate(record)
    cases.append((encode(record), True))
    for path in paths(record):
        modified = copy.deepcopy(record)
        locate(modified, path)["unknown_field"] = "rejected"
        cases.append((encode(modified), False))
        assert not validator.is_valid(modified), (record["type"], path)
        for field in locate(record, path):
            modified = copy.deepcopy(record)
            del locate(modified, path)[field]
            cases.append((encode(modified), False))
            assert not validator.is_valid(modified), (record["type"], path, field)
        nested = locate(record, path)
        if nested:
            first, value = next(iter(nested.items()))
            duplicate = "{" + encode(first) + ":" + encode(value) + "," + encode(nested)[1:]
            wire = encode(record).replace(encode(nested), duplicate, 1)
            cases.append((wire, False))
study = copy.deepcopy(next(record for record in records if record["type"] == "study"))
study["data"].update(tags=["variation", "opening"], created_at_ms=1, updated_at_ms=2)
validator.validate(study)
cases.append((encode(study), True))
for field, value in [("tags", [""]), ("tags", ["opening"] * 33),
                     ("created_at_ms", None), ("updated_at_ms", -1)]:
    invalid = copy.deepcopy(study)
    invalid["data"][field] = value
    assert not validator.is_valid(invalid), field
    cases.append((encode(invalid), False))
invalid = copy.deepcopy(study)
del invalid["data"]["updated_at_ms"]
assert not validator.is_valid(invalid)
cases.append((encode(invalid), False))
assert validator.is_valid(study)
study["data"]["updated_at_ms"] = 0
cases.append((encode(study), False))  # Date ordering is a Rust semantic rule.
display = next(record for record in records
               if record["type"] == "setting" and record["data"]["key"] == "display_preferences")
for field, value in [("theme", "remote"), ("pieces", "unknown"), ("coordinates", 1)]:
    modified = copy.deepcopy(display)
    modified["data"]["value"][field] = value
    assert not validator.is_valid(modified), field
    cases.append((encode(modified), False))
for kind in ("peer_session", "peer_envelope"):
    placeholder = {"type": kind, "id": "future", "revision": 0, "record_version": 1, "data": {}}
    cases.append((encode(placeholder), False))
completed = subprocess.run(
    [sys.argv[1], "--dto"], input="".join(f"{line}\n" for line, _ in cases),
    text=True, capture_output=True, check=True,
)
answers = completed.stdout.splitlines()
assert len(answers) == len(cases)
for (line, expected), actual in zip(cases, answers, strict=True):
    assert actual == str(expected).lower(), (line[:250], expected, actual)
print(f"Rust and local schema parity checked for {len(required_kinds)} DTO kinds and {len(cases)} vectors.")
