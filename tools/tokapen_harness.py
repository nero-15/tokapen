"""Inspect the local acceptance graph and execute only reviewed checks."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
SPECS = ROOT / "docs/specs"
DOCS = ("requirements", "design", "tasks")
CHECKS = {
    "handbook": [["tools/check_suite.py", "test_handbook"], ["tools/check_handbook.py"]],
    "guard": [["tools/secret-guard", "tracked"], ["tools/check_suite.py", "test-secret-guard"]],
    "package": [["tools/check_suite.py", "test-package-tokapen"]],
    "graph": [["tools/check_suite.py", "test_harness"]],
}


def order(rows):
    jobs = {}
    if not isinstance(rows, list):
        raise ValueError("expected task array")
    for row in rows:
        if not isinstance(row, dict) or set(row) != {"id", "feature", "check", "requires"}:
            raise ValueError("invalid task fields")
        key, deps = row["id"], row["requires"]
        if (not re.fullmatch(r"[A-Z]+-[0-9]{2,}", key) or key in jobs
                or not re.fullmatch(r"[a-z][a-z0-9-]*", row["feature"])
                or row["check"] not in (*CHECKS, "manual")
                or not isinstance(deps, list) or len(set(deps)) != len(deps)):
            raise ValueError("invalid task")
        jobs[key] = row
    for key, check, deps in (("BASE-01", "guard", []), ("BASE-02", "graph", ["BASE-01"])):
        if key not in jobs or jobs[key]["check"] != check or jobs[key]["requires"] != deps:
            raise ValueError("invalid baseline")
    result = {}
    while jobs:
        batch = [k for k, v in jobs.items() if set(v["requires"]) <= result.keys()]
        if not batch:
            raise ValueError("unknown dependency or cycle")
        for key in batch:
            result[key] = jobs.pop(key)
    return result


def sections(text, expected):
    parts = re.split(r"^## +(.+)$", text, flags=re.M)
    if sorted(parts[1::2]) != sorted(expected) or any(not s.strip() for s in parts[2::2]):
        raise ValueError("missing, duplicate or empty spec section")


def validate():
    jobs = order(json.loads((SPECS / "data/graph.json").read_text(encoding="utf8")))
    features = {job["feature"] for job in jobs.values()}
    if features != {p.name for p in SPECS.iterdir() if p.is_dir() and p.name != "data"}:
        raise ValueError("unregistered spec directory")
    for feature in features:
        expected = [k for k, v in jobs.items() if v["feature"] == feature]
        for doc in DOCS:
            sections((SPECS / feature / (doc + ".md")).read_text(encoding="utf8"), expected)
    return jobs


def impact(jobs, key):
    found = {key}
    for name, job in jobs.items():
        if found.intersection(job["requires"]):
            found.add(name)
    return [k for k in jobs if k in found and k != key]


def ready(jobs):
    runnable = []
    for key, job in jobs.items():
        if job["check"] != "manual" and set(job["requires"]) <= set(runnable):
            runnable.append(key)
    return runnable


def run(check):
    for args in CHECKS[check]:
        code = subprocess.run([sys.executable, "-B", *args], cwd=ROOT).returncode
        if code:
            return code
    return 0


def loop(jobs, limit, execute=run):
    selected = ready(jobs)[:limit]
    for key in selected:
        code = execute(jobs[key]["check"])
        print(key, "failed" if code else "review_pending", code, flush=True)
        if code:
            return False
    print("unchecked:", *(k for k in jobs if k not in selected))
    return True


def main():
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ["validate", "graph", "ready", "verify"]:
        commands.add_parser(name)
    for name in ["show", "impact"]:
        commands.add_parser(name).add_argument("id")
    commands.add_parser("loop").add_argument("--limit", type=int, required=True)
    args = parser.parse_args()
    jobs = validate()
    if hasattr(args, "id") and args.id not in jobs:
        parser.error("unknown task")
    if args.command == "validate":
        print(len(jobs), "tasks validated")
    elif args.command == "graph":
        print("flowchart LR")
        for key, job in jobs.items():
            print(f'  {key}["{key} / {job["check"]}"]')
            for dep in job["requires"]:
                print(f"  {dep} --> {key}")
    elif args.command == "show":
        job = jobs[args.id]
        print(json.dumps(job))
        for doc in DOCS:
            print(f'docs/specs/{job["feature"]}/{doc}.md#{args.id.lower()}')
    elif args.command == "impact":
        print(*impact(jobs, args.id))
    elif args.command == "ready":
        print(*ready(jobs))
    else:
        limit = getattr(args, "limit", len(jobs))
        if limit < 1:
            parser.error("positive limit required")
        if not loop(jobs, limit):
            return 1
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError):
        sys.exit("Invalid graph, missing specification or unavailable check. Inspect locally.")
