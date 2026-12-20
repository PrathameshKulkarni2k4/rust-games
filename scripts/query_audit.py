#!/usr/bin/env python3
"""Find systems whose queries provably conflict.

Bevy validates queries at *runtime*, so two queries over one component with no
filter separating them compiles fine and then panics at startup with B0001. The
compiler cannot help; this can.

A query implicitly requires every component in its data section, so `&Car` counts
as `With<Car>` for the purpose of proving two queries touch different entities.

Usage:  python3 scripts/query_audit.py
Exit code 1 if anything conflicts, so CI can use it.
"""
import glob
import re
import sys

def balanced(text, start, opening, closing):
    depth = 0
    for i in range(start, len(text)):
        if text[i] == opening:
            depth += 1
        elif text[i] == closing:
            depth -= 1
            if depth == 0:
                return text[start:i + 1], i
    return None, start

def queries_in(params):
    found, i = [], 0
    while True:
        k = params.find("Query<", i)
        if k < 0:
            return found
        query, _ = balanced(params, k + 5, "<", ">")
        if query:
            found.append(query)
        i = k + 6

def split_query(query):
    body = query[1:-1]
    depth, cut = 0, None
    for i, ch in enumerate(body):
        if ch in "<(":
            depth += 1
        elif ch in ">)":
            depth -= 1
        elif ch == "," and depth == 0:
            cut = i
            break
    if cut is None:
        return body, ""
    return body[:cut], body[cut + 1:]

def audit(paths):
    conflicts = []
    for path in paths:
        text = open(path).read()
        for match in re.finditer(r'pub fn (\w+)\(', text):
            name = match.group(1)
            start = text.index("(", match.start())
            params, _ = balanced(text, start, "(", ")")
            if not params:
                continue
            queries = queries_in(params)
            if len(queries) < 2:
                continue

            info = []
            for query in queries:
                data, filters = split_query(query)
                touched = set(re.findall(r'&(?:mut )?(\w+)', data))
                required = touched | set(re.findall(r'With<(\w+)>', filters))
                forbidden = set(re.findall(r'Without<(\w+)>', filters))
                info.append((touched, required, forbidden))

            for a in range(len(info)):
                for b in range(a + 1, len(info)):
                    ta, ra, fa = info[a]
                    tb, rb, fb = info[b]
                    shared = ta & tb
                    if not shared:
                        continue
                    if (ra & fb) or (rb & fa):
                        continue
                    conflicts.append((path, name, shared))

    return conflicts

def main():
    paths = sorted(glob.glob("*/src/*.rs"))
    if not paths:
        print("no crates found - run from the repo root")
        return 1

    conflicts = audit(paths)
    for path, name, shared in conflicts:
        print(f"CONFLICT {path}::{name}  shared={sorted(shared)}")

    print(f"checked {len(paths)} files, {len(conflicts)} conflicts")
    return 1 if conflicts else 0

if __name__ == "__main__":
    sys.exit(main())
