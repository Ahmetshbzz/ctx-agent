"""Compare the same external behavior checks across a PR update and a straight port.

Only run on trusted local code. Each JSON file maps check names to bools.
No source code or commands are executed by this comparison step.
"""
import argparse
import json
from pathlib import Path


def classify(before, previous, upstream, port, candidate):
    if before and previous and upstream and not port:
        return "port regression avoided" if candidate else "port regression"
    if upstream and not candidate:
        return "regression"
    if not upstream and candidate:
        return "fixed" if not before else "upstream regression repaired"
    if not upstream:
        return "lost fix" if previous and not before else "still failing"
    if not before:
        return "already passes upstream"
    if not previous:
        return "previous regression removed"
    return "preserved"


def load_checks(path):
    def unique_checks(pairs):
        checks = {}
        for name, result in pairs:
            if name in checks:
                raise ValueError(f"{path}: Duplicate check name {name!r}")
            checks[name] = result
        return checks

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_checks)


def compare(rows):
    if len(rows) != 5:
        raise ValueError("Expected original base, previous PR, upstream, port and candidate")
    for row in rows:
        if not isinstance(row, dict) or not row or any(type(v) is not bool for v in row.values()):
            raise ValueError("Invalid or incomplete check results")
        if row.keys() != rows[0].keys():
            raise ValueError("Check names differ across revisions")
    report = []
    for name in sorted(rows[0]):
        checks = [row[name] for row in rows]
        report.append({"check": name, "results": checks, "outcome": classify(*checks)})
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("base", "previous", "upstream", "port", "candidate"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    paths = [args.base, args.previous, args.upstream, args.port, args.candidate]
    try:
        report = compare([load_checks(p) for p in paths])
    except (ValueError, OSError) as exc:
        parser.error(str(exc))
    print(json.dumps(report, indent=2))
    raise SystemExit(int(any(not row["results"][-1] for row in report)))
