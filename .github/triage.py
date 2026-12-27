#!/usr/bin/env python3
"""Labels a new or edited issue, or a pull request, by what it says or touches.

Issues: the forms' Volume and Area answers, a volume named in the title
("[Quarantine]", ".hack//Mutation"), and the launcher's old body-only
report (the System section) as a bug. Pull requests: the paths they change.
Only adds labels, never takes one off: a maintainer's relabel stands.
Run by .github/workflows/triage.yml; reads the event, never runs PR code.
"""

import json
import os
import re
import sys
import urllib.request

VOLUMES = ("Infection", "Mutation", "Outbreak", "Quarantine")

# The forms' Area answers, as the repository's labels.
AREAS = {
    "Battle": "battle",
    "Party AI": "party AI",
    "Graphics": "graphics",
    "Menus, HUD, desktop": "ui",
    "Sound and music": "audio",
    "Fields, dungeons, towns, events": "world",
    "Saves": "saves",
    "Controls and gamepads": "controls",
    "Performance": "performance",
    "Steam Deck": "steam deck",
    "Launcher": "launcher",
    "Rules and options": "rules",
    "Console (F1)": "console",
}

# A pull request's changed paths, by prefix, as labels (first match wins).
PATHS = (
    ("crates/piney-game/src/extra/console", "console"),
    ("crates/piney-battle/", "battle"),
    ("crates/piney-world/", "world"),
    ("crates/piney-event/", "world"),
    ("crates/piney-render-classic/", "graphics"),
    ("crates/piney-render-modern/", "graphics"),
    ("crates/piney-render/", "graphics"),
    ("crates/piney-effect/", "graphics"),
    ("crates/piney-viewer/", "graphics"),
    ("crates/piney-fieldui/", "ui"),
    ("crates/piney-desktop/", "ui"),
    ("crates/piney-demo/", "ui"),
    ("crates/piney-toppage/", "ui"),
    ("crates/piney-sound/", "audio"),
    ("crates/piney-sound-classic/", "audio"),
    ("crates/piney-sound-modern/", "audio"),
    ("crates/piney-launcher/", "launcher"),
    ("crates/piney-build/", "launcher"),
    ("crates/piney-controls/", "controls"),
    ("crates/piney-input/", "controls"),
    ("crates/piney-rules/", "rules"),
    ("docs/", "documentation"),
    ("worklog/", "documentation"),
    ("README.md", "documentation"),
    ("CONTRIBUTING.md", "documentation"),
    (".github/", "ci"),
)

TITLE_VOLUME = re.compile(r"\[(infection|mutation|outbreak|quarantine)\]|\.hack//\s*(infection|mutation|outbreak|quarantine)", re.I)


def sections(body):
    """An issue form's answers: each `### Label` heading and the text under it."""
    out = {}
    for part in re.split(r"^### ", body or "", flags=re.M)[1:]:
        head, _, text = part.partition("\n")
        out[head.strip()] = text.strip()
    return out


def answers(text):
    """A multiple-choice answer as its choices ("_No response_" is none)."""
    if not text or text == "_No response_":
        return []
    return [a.strip() for a in text.split(",") if a.strip()]


def issue_labels(issue):
    labels = set()
    form = sections(issue.get("body"))
    for v in answers(form.get("Volume")):
        if v in VOLUMES:
            labels.add(v)
    for a in answers(form.get("Area")):
        if a in AREAS:
            labels.add(AREAS[a])
    for m in TITLE_VOLUME.finditer(issue.get("title") or ""):
        labels.add((m.group(1) or m.group(2)).capitalize())
    body = issue.get("body") or ""
    # The launcher's report sent as a blank issue (0.1.14 and before).
    if "**System**" in body and "- piney-apples " in body:
        labels.add("bug")
    return labels


def pr_labels(paths):
    labels = set()
    for path in paths:
        for prefix, label in PATHS:
            if path.startswith(prefix):
                labels.add(label)
                break
    return labels


def api(method, url, data=None):
    req = urllib.request.Request(
        f"https://api.github.com/repos/{os.environ['GITHUB_REPOSITORY']}/{url}",
        method=method,
        data=None if data is None else json.dumps(data).encode(),
        headers={
            "Authorization": f"Bearer {os.environ['GITHUB_TOKEN']}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    with urllib.request.urlopen(req) as r:
        return json.load(r)


def changed_paths(number):
    paths, page = [], 1
    while True:
        files = api("GET", f"pulls/{number}/files?per_page=100&page={page}")
        paths += [f["filename"] for f in files]
        if len(files) < 100:
            return paths
        page += 1


def main():
    with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as f:
        event = json.load(f)
    if "pull_request" in event:
        number = event["pull_request"]["number"]
        labels = pr_labels(changed_paths(number))
    else:
        number = event["issue"]["number"]
        labels = issue_labels(event["issue"])
    if labels:
        api("POST", f"issues/{number}/labels", {"labels": sorted(labels)})
    print(f"#{number}: {', '.join(sorted(labels)) or 'no labels'}")


if __name__ == "__main__":
    sys.exit(main())
