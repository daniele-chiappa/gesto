#!/usr/bin/env python3
"""List the crates in Cargo.lock published less than N days ago (default 14).

    python3 -I tools/crate-age.py [Cargo.lock] [--days 14] [--cache FILE]

The two-week rule: a dependency is taken at a version at least 14 days old.
Asks crates.io one version a second (their crawler policy) and caches the
dates, which never change, in ~/.cache/gesto/crate-dates.json. Exit 1 when a
crate is too young, with `cargo update --precise` hints to look into.

tools/crate-age.allow lists the exceptions, one `name@version` a line with a
comment that says why (a fix whose older versions are yanked, say); a line
drops out once the version is old enough.
"""
import argparse
import datetime as dt
import json
import os
import sys
import time
import tomllib
import urllib.request

UA = "gesto-crate-age (private build check)"


def fetch_date(name, version):
    url = f"https://crates.io/api/v1/crates/{name}/{version}"
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)["version"]["created_at"][:10]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("lock", nargs="?", default="Cargo.lock")
    ap.add_argument("--days", type=int, default=14)
    ap.add_argument("--cache", default=os.path.expanduser("~/.cache/gesto/crate-dates.json"))
    ap.add_argument("--allow", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "crate-age.allow"))
    args = ap.parse_args()

    allowed = set()
    if os.path.exists(args.allow):
        with open(args.allow) as f:
            for line in f:
                entry = line.split("#", 1)[0].strip()
                if entry:
                    allowed.add(entry)

    with open(args.lock, "rb") as f:
        lock = tomllib.load(f)
    cache = {}
    if os.path.exists(args.cache):
        with open(args.cache) as f:
            cache = json.load(f)

    today = dt.date.today()
    young, asked = [], 0
    for pkg in lock.get("package", []):
        if not pkg.get("source", "").startswith("registry+"):
            continue
        key = f"{pkg['name']}@{pkg['version']}"
        if key not in cache:
            if asked:
                time.sleep(1.0)
            cache[key] = fetch_date(pkg["name"], pkg["version"])
            asked += 1
        age = (today - dt.date.fromisoformat(cache[key])).days
        if age < args.days:
            if key in allowed:
                print(f"  allowed: {key} published {cache[key]} ({age} days)")
            else:
                young.append((age, key, cache[key]))

    os.makedirs(os.path.dirname(args.cache), exist_ok=True)
    with open(args.cache, "w") as f:
        json.dump(cache, f, indent=0, sort_keys=True)

    total = sum(1 for p in lock.get("package", []) if p.get("source", "").startswith("registry+"))
    print(f"{total} crates from the registry, {asked} dates asked, {len(young)} younger than {args.days} days")
    for age, key, date in sorted(young):
        name, version = key.split("@")
        print(f"  {key} published {date} ({age} days): cargo update -p {key} --precise <older version>")
    return 1 if young else 0


if __name__ == "__main__":
    sys.exit(main())
