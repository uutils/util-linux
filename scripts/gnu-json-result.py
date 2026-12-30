#!/usr/bin/env python3
"""Turn the log of the GNU util-linux testsuite into a JSON report.

The testsuite has to be run with --parsable, which prints one line per test
and per sub-test:

      cal: year                                        ... OK
      cal: color: [02] cal-color-week                  ... FAILED (cal/color-cal-color-week)
     look: separator                                   ... SKIPPED (missing in PATH: look)

The report maps each component to its tests, with sub-tests keyed
"<test>: <sub-test>", and each test to PASS, FAIL or SKIP:

    {"cal": {"year": "PASS", "color: cal-color-week": "FAIL"}, ...}

A test made of sub-tests also prints a line of its own once they have run; it
only repeats their outcome, so it is not counted.

With --counts, print the totals as shell assignments instead:
TOTAL=... PASS=... FAIL=... SKIP=... ERROR=0
"""

import argparse
import json
import re
import sys

STATUSES = {
    "OK": "PASS",
    "FAILED": "FAIL",
    "KNOWN FAILED": "FAIL",
    "SKIPPED": "SKIP",
}

# "<component>: <description> ...<status>[ (<detail>)]". The description is
# padded and may itself contain "...", so match up to the last one.
LINE_RE = re.compile(r"^\s*(\S+): (.*)\.\.\. ?(OK|KNOWN FAILED|FAILED|SKIPPED)\b")
SUBTEST_RE = re.compile(r"^(.*): \[\d+\] (.*)$")


def parse(lines):
    results = {}
    with_subtests = set()
    for line in lines:
        match = LINE_RE.match(line)
        if not match:
            continue
        component, description, status = match.groups()
        description = description.strip()
        subtest = SUBTEST_RE.match(description)
        if subtest:
            test, name = subtest.groups()
            with_subtests.add((component, test))
            key = f"{test}: {name}"
        elif (component, description) in with_subtests:
            continue
        else:
            key = description
        results.setdefault(component, {})[key] = STATUSES[status]
    return results


def counts(results):
    totals = {"PASS": 0, "FAIL": 0, "SKIP": 0}
    for tests in results.values():
        for status in tests.values():
            totals[status] += 1
    totals["TOTAL"] = sum(totals.values())
    totals["ERROR"] = 0
    return totals


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("log", help="output of tests/run.sh --parsable")
    parser.add_argument(
        "--counts", action="store_true", help="print the totals as shell variables"
    )
    args = parser.parse_args()

    with open(args.log, encoding="utf-8", errors="replace") as f:
        results = parse(f)
    if not results:
        sys.exit(f"No test results found in {args.log}")

    if args.counts:
        totals = counts(results)
        for key in ("TOTAL", "PASS", "FAIL", "SKIP", "ERROR"):
            print(f"{key}={totals[key]}")
    else:
        json.dump(results, sys.stdout, indent=2, sort_keys=True)
        print()


if __name__ == "__main__":
    main()
