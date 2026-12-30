"""Puts what is in dist/ into the package registry and makes a GitLab release that links to it.

Runs in a tag pipeline and needs nothing but the job token.
"""

import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

tag = os.environ["CI_COMMIT_TAG"]
version = re.search(r'(?m)^version = "(.*)"', pathlib.Path("Cargo.toml").read_text())[1]
if tag != f"v{version}":
    sys.exit(f"The tag is {tag}, but Cargo.toml says {version}. Tag v{version} or change the version.")

project = f"{os.environ['CI_API_V4_URL']}/projects/{os.environ['CI_PROJECT_ID']}"


def send(method, url, body, kind):
    headers = {"JOB-TOKEN": os.environ["CI_JOB_TOKEN"], "Content-Type": kind}
    request = urllib.request.Request(url, data=body, method=method, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=300) as answer:
            return answer.status
    except urllib.error.HTTPError as e:
        sys.exit(f"{method} {url}: {e.code} {e.read().decode(errors='replace')}")


files = sorted(p for p in pathlib.Path("dist").iterdir() if p.is_file())
missing = [end for end in (".deb", ".tar.gz", "-setup.exe", ".zip", ".apk") if not any(p.name.endswith(end) for p in files)]
if missing:
    sys.exit(f"Not in dist/: {', '.join(missing)}")
links = []
for path in files:
    url = f"{project}/packages/generic/resinote/{version}/{path.name}"
    send("PUT", url, path.read_bytes(), "application/octet-stream")
    links.append({"name": path.name, "url": url, "link_type": "package"})
    print("uploaded", path.name)
release = {"tag_name": tag, "name": f"resinote {version}", "assets": {"links": links}}
send("POST", f"{project}/releases", json.dumps(release).encode(), "application/json")
print("released", tag)
