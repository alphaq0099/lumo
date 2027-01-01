"""One-time follow-up for Lumo's first WinGet submission."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

UP = "repos/microsoft/winget-pkgs"
FORK = "repos/alphaq0099/winget-pkgs"
APP = "repos/alphaq0099/lumo"
PACKAGE = "alphaq0099.lumo"
ROOT = "manifests/a/alphaq0099/lumo"
OUTPUT = Path("winget-update.json")


def api(endpoint, **payload):
    args = ["gh", "api", endpoint]
    if payload:
        args.extend(["--input", "-"])
    result = subprocess.check_output(args, input=json.dumps(payload).encode() if payload else None)
    return json.loads(result)


def report(message):
    print(message)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as f:
            print(message, file=f)


def latest():
    release = api(f"{APP}/releases/latest")
    tag = release["tag_name"]
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag) or release["prerelease"] or release["draft"]:
        raise ValueError("Expected stable vX.Y.Z release")
    return tag[1:], release["assets"]


def check():
    if (os.getenv("GITHUB_EVENT_NAME") == "schedule" and
            datetime.datetime.now(datetime.timezone.utc).date() < datetime.date(2027, 1, 10)):
        return "waiting"
    pr = api(f"{UP}/pulls/519066")
    if not pr["merged"]:
        reviews = {}
        for review in api(f"{UP}/pulls/519066/reviews?per_page=100"):
            if review["state"] != "COMMENTED":
                reviews[review["user"]["login"]] = review["state"]
        if pr["state"] == "closed" or "CHANGES_REQUESTED" in reviews.values():
            return "review"
        return "pending"
    version, _ = latest()
    for item in api(f"{UP}/contents/{ROOT}"):
        if re.fullmatch(r"\d+\.\d+\.\d+", item["name"]):
            if tuple(map(int, item["name"].split("."))) >= tuple(map(int, version.split("."))):
                return "current"
    matches = api(f"search/issues?q=repo:microsoft/winget-pkgs+is:pr+is:open+in:title+{PACKAGE}")
    if matches["incomplete_results"]:
        raise RuntimeError("Incomplete PR search")
    for item in matches["items"]:
        if PACKAGE.lower() in item["title"].lower():
            report(item["html_url"])
            return "current" if version in item["title"].split() else "review"
    return "ready"


def prepare():
    import jsonschema
    import yaml

    version, assets = latest()
    url = f"https://github.com/alphaq0099/lumo/releases/download/v{version}/lumo-setup-x64.exe"
    asset, = [a for a in assets if a["browser_download_url"] == url]
    with urllib.request.urlopen(url, timeout=90) as response:
        data = response.read()
    digest = hashlib.sha256(data).hexdigest()
    if not data.startswith(b"MZ") or asset["digest"] != "sha256:" + digest:
        raise ValueError("Windows installer verification failed")
    files = {}
    for path in sorted(Path("winget/alphaq0099/lumo/0.3.9").glob("*.yaml")):
        content = path.read_text(encoding="utf-8-sig").replace("0.3.9", version)
        content = re.sub(r"InstallerSha256: [A-F0-9]{64}", "InstallerSha256: " + digest.upper(), content)
        doc = yaml.safe_load(content)
        kind = doc["ManifestType"]
        if doc["PackageVersion"] != version or doc["PackageIdentifier"] != PACKAGE:
            raise ValueError(path)
        if kind == "installer":
            installer, = doc["Installers"]
            if (doc["InstallerType"] != "nullsoft" or installer["InstallerUrl"] != url
                    or installer["InstallerSha256"] != digest.upper()):
                raise ValueError(path)
        schema = ("https://raw.githubusercontent.com/microsoft/winget-cli/master/"
                  f"schemas/JSON/manifests/v1.10.0/manifest.{kind}.1.10.0.json")
        with urllib.request.urlopen(schema, timeout=30) as response:
            jsonschema.validate(doc, json.load(response))
        files[path.name] = content
    if len(files) != 3:
        raise ValueError("Expected three manifests")
    OUTPUT.write_text(json.dumps([version, files]))
    report(f"Validated {PACKAGE} {version} manifests and installer SHA-256 {digest}")


def submit():
    if not os.getenv("GH_TOKEN"):
        raise RuntimeError("Configure WINGET_TOKEN in Actions secrets")
    version, files = json.loads(OUTPUT.read_text())
    if check() != "ready" or latest()[0] != version:
        raise RuntimeError("Submission state changed, retry tomorrow")
    branch = f"lumo-{version}-automated"
    head = f"alphaq0099:{branch}"
    base = api(f"{UP}/commits/master")
    refs = api(f"{FORK}/git/matching-refs/heads/{branch}")
    existing = next((r for r in refs if r["ref"] == f"refs/heads/{branch}"), None)
    if existing:
        changes = api(f"{FORK}/commits/{existing['object']['sha']}")["files"]
        if {c["filename"]: c["sha"] for c in changes} != {
            f"{ROOT}/{version}/{name}": hashlib.sha1(
                f"blob {len(text.encode())}\0".encode() + text.encode()
            ).hexdigest() for name, text in files.items()
        }:
            raise RuntimeError("Existing branch differs from validated manifests")
    else:
        entries = [dict(path=f"{ROOT}/{version}/{name}", mode="100644", type="blob", content=text)
                   for name, text in files.items()]
        tree = api(f"{FORK}/git/trees", base_tree=base["commit"]["tree"]["sha"], tree=entries)
        commit = api(f"{FORK}/git/commits", message=f"Update {PACKAGE} to {version}",
                     tree=tree["sha"], parents=[base["sha"]])
        api(f"{FORK}/git/refs", ref=f"refs/heads/{branch}", sha=commit["sha"])
    pr = api(f"{UP}/pulls", title=f"New version: {PACKAGE} version {version}",
             head=head, base="master", body=f"Updates {PACKAGE} from the official release. "
             f"https://github.com/alphaq0099/lumo/releases/tag/v{version}")
    report(pr["html_url"])


if __name__ == "__main__":
    if sys.argv[1] == "check":
        status = check()
        report(f"WinGet status: {status}")
        if "GITHUB_OUTPUT" in os.environ:
            with open(os.environ["GITHUB_OUTPUT"], "a") as f:
                print(f"status={status}", file=f)
    elif sys.argv[1] == "prepare":
        prepare()
    elif sys.argv[1] == "submit":
        submit()
