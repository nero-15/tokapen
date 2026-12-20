"""Inspect the local acceptance graph and execute only reviewed checks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SPECS = ROOT / "docs/specs"
DOCS = ("requirements", "design", "tasks")
CHECKS = {
    "handbook": [["tools/check_suite.py", "test_handbook"], ["tools/check_handbook.py"]],
    "guard": [["tools/secret-guard", "tracked"], ["tools/check_suite.py", "test-secret-guard"]],
    "package": [["tools/check_suite.py", "test-package-tokapen"], ["tools/check_suite.py", "test_collect_licenses"]],
    "icons": [["tools/test_app_icons.py"]],
    "mac_package": [["tools/check_suite.py", "test_package_macos"]],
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


CONTRAST = "theme::tests::every_palette_holds_text_contrast"
APP_TESTS = (
    ("drawing", ["-p", "photocraft-ui-egui", "--lib", "--", "tokapen", CONTRAST, "--test-threads=1"]),
    ("workflow", ["-p", "photocraft-ui-egui", "--test", "tokapen_workflow"]),
    ("controls", ["-p", "photocraft-ui-egui", "--test", "tokapen_ids"]),
    ("launch", ["-p", "photocraft", "--bin", "photocraft", "tokapen"]),
)

if sys.platform == "darwin":
    APP_TESTS += (("mac_print", ["-p", "photocraft-engine-core", "--lib", "--", "tokapen_macos", "--test-threads=1"]),)


def app_result(name, output):
    # A successful Cargo exit can mean a stale filter selected no tests.
    if not re.search(r"^test result: ok[.] [1-9][0-9]* passed\b", output, re.M):
        return False
    if name == "drawing":
        passed = re.findall(r"^test (\S+) \.\.\. ok$", output, re.M)
        return CONTRAST in passed and any(test.startswith("tokapen::") for test in passed)
    return True


def bounded(args, timeout_seconds, env=None):
    """Keep tool logs out of JSON. On POSIX stop the test descendants with Cargo."""
    with subprocess.Popen(args, cwd=ROOT, env=env, start_new_session=os.name == "posix",
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          text=True, errors="replace") as process:
        try:
            output, _ = process.communicate(timeout=timeout_seconds)
        except subprocess.TimeoutExpired:
            if os.name == "posix":
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            else:
                process.kill()
            raise
    return subprocess.CompletedProcess(args, process.returncode, stdout=output)


def report(check, status, **fields):
    print(json.dumps(dict(check=check, status=status, **fields)), flush=True)


def app_step(name, args, catalog, timeout):
    if name == "verify":
        if not all(shutil.which(tool) for tool in ("git", "gitleaks")):
            return "environment_missing"
        result = bounded([sys.executable, "-B", str(ROOT / "tools/tokapen_harness.py"), "verify"], timeout)
    elif name == "catalog":
        expected = (ROOT / "craft-i18n.rev").read_text(encoding="ascii").strip()
        result = bounded(["git", "-C", str(catalog), "rev-parse", "HEAD"], timeout)
        if result.returncode or not re.fullmatch(r"[0-9a-f]{40}", expected) or result.stdout.strip() != expected:
            return "environment_missing"
    else:
        with tempfile.TemporaryDirectory(prefix="tokapen-") as profile:
            env = dict(os.environ, CRAFT_I18N_DIR=str(catalog), CRAFT_I18N_REQUIRED="1",
                       PHOTOCRAFT_NO_PRINT="1", CARGO_TERM_COLOR="never",
                       TOKAPEN_CONFIG_DIR=str(Path(profile).resolve()))
            env.pop("TOKAPEN_WORKFLOW_CHILD", None)
            env.pop("TOKAPEN_IDS_CHILD", None)
            result = bounded(["cargo", "test", "--locked", *args], timeout, env)
        if not result.returncode and not app_result(name, result.stdout):
            return "not_run"
    return "failed" if result.returncode else "review_pending"


def verify_app(jobs, timeout):
    automatic = set(ready(jobs))
    for key, job in jobs.items():
        if job["check"] == "manual":
            report(key, "manual_pending")
        elif key not in automatic:
            report(key, "not_run")
    catalog = ROOT / (os.environ.get("CRAFT_I18N_DIR") or "target/tokapen-build/i18n")
    status = "review_pending"
    for name, args in (("verify", []), ("catalog", []), *APP_TESTS):
        if status != "review_pending":
            report(name, "not_run")
            continue
        report(name, "running")
        try:
            status = app_step(name, args, catalog, timeout)
        except subprocess.TimeoutExpired:
            status = "timeout"
        except (OSError, UnicodeError):
            status = "environment_missing"
        report(name, status)
    code = {"review_pending": 0, "environment_missing": 2, "timeout": 124}.get(status, 1)
    report("verify-app", status, exit_code=code)
    return code


def fingerprint(job):
    """Only digests leave this function. Do not read ignored working files."""
    import platform
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, stderr=subprocess.DEVNULL)
    check = job["check"]
    digest = hashlib.sha256()
    for part in (sys.version, platform.platform(), sys.executable, os.environ.get("LANG"),
                 os.environ.get("RUSTUP_TOOLCHAIN"), CHECKS[check]):
        digest.update(repr(part).encode())
    digest.update(git("rev-parse", "--abbrev-ref", "HEAD"))
    digest.update(git("rev-parse", "HEAD"))
    inputs = {"graph": ["docs/specs", "tools/test_harness.py"],
              "handbook": ["docs", "README.md", "tools/test_handbook.py", "tools/check_handbook.py"],
              "icons": ["assets/app-icon", "packaging/icons.sh", "tools/test_app_icons.py"],
              "mac_package": ["tools/package_macos.py", "tools/test_package_macos.py", "tools/package_notices.py",
                              "TOKAPEN_VERSION", "Cargo.toml", "docs/manual", "assets/app-icon"],
              "package": ["tools/package_notices.py", "tools/package-tokapen.py", "tools/test-package-tokapen.py",
                          "docs/manual/windows.md", "tools/test_collect_licenses.py", "tools/collect_licenses.py",
                          "TOKAPEN_VERSION", "Cargo.lock", "licenses", "assets/app-icon"],
              "guard": ["tools/secret-guard", "tools/test-secret-guard.py", ".gitignore", ".gitleaks.toml"]}
    if check == "guard":
        digest.update(git("ls-files", "--stage", "-z"))
        for tool in ("git", "gitleaks"):
            digest.update(subprocess.check_output([tool, "version"], cwd=ROOT))
    for pattern in ["tools/tokapen_harness.py", "tools/check_suite.py", *inputs[check]]:
        entry = ROOT / pattern
        for path in sorted(entry.rglob("*")) if entry.is_dir() else [entry]:
            if path.is_symlink():
                raise ValueError("linked input")
            if path.is_file():
                digest.update(str(path.relative_to(ROOT)).encode())
                digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def resume_loop(jobs, limit, path, execute=run, stamp=fingerprint):
    try:
        previous = json.loads(path.read_text(encoding="utf8"))
        if not isinstance(previous, dict):
            previous = {}
    except (OSError, ValueError):
        previous = {}
    done = {}
    ok = True
    for key in ready(jobs):
        job = jobs[key]
        if not all(dep in done for dep in job["requires"]):
            report(key, "not_run")
            continue
        data = [job, stamp(job), [done[dep] for dep in job["requires"]]]
        token = hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()
        if previous.get(key) == token:
            done[key] = token
            report(key, "review_pending", reused=True)
        elif limit and ok:
            limit -= 1
            result = execute(job["check"])
            ok = not result
            if ok:
                done[key] = token
            report(key, "review_pending" if ok else "failed", exit_code=result)
        else:
            report(key, "not_run")
    path.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.NamedTemporaryFile("w", dir=path.parent, delete=False) as out:
        json.dump(done, out)
    os.replace(out.name, path)
    for key in jobs.keys() - set(ready(jobs)):
        report(key, "manual_pending" if jobs[key]["check"] == "manual" else "not_run")
    return ok


def main():
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ["validate", "graph", "ready", "verify"]:
        commands.add_parser(name)
    commands.add_parser("verify-app").add_argument("--timeout", type=int, default=1800, help="seconds per step")
    for name in ["show", "impact"]:
        commands.add_parser(name).add_argument("id")
    step = commands.add_parser("loop")
    step.add_argument("--resume", action="store_true")
    step.add_argument("--limit", type=int, required=True)
    args = parser.parse_args()
    if args.command == "verify-app":
        if args.timeout < 1:
            parser.error("positive timeout required")
        try:
            jobs = validate()
        except (KeyError, TypeError, ValueError, OSError):
            report("verify-app", "failed", exit_code=1)
            return 1
        return verify_app(jobs, args.timeout)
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
        if getattr(args, "resume", False):
            return 0 if resume_loop(jobs, limit, ROOT / "target/tokapen-loop.json") else 1
        if not loop(jobs, limit):
            return 1
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError):
        sys.exit("Invalid graph, missing specification or unavailable check. Inspect locally.")
