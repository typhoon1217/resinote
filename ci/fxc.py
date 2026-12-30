"""Gets fxc.exe and its DLL out of Microsoft's Windows SDK package on NuGet.

Usage: fxc.py <folder>. Only the needed parts of the package (160 MB) are downloaded.
"""

import hashlib
import io
import pathlib
import sys
import urllib.request
import zipfile

VERSION = "10.0.28000.3231"
URL = f"https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.cpp/{VERSION}/microsoft.windows.sdk.cpp.{VERSION}.nupkg"
FILES = {
    "fxc.exe": "342c2286cb7d4c56b1011654e7739d88ec3e2146bced70452b28ba4f8e2d3a89",
    "d3dcompiler_47.dll": "845a3b05480f09852cc56dd68146a8a445459eef6acb950af25058b18747c2df",
}


class Remote(io.RawIOBase):
    """A file on a server, read piece by piece"""

    def __init__(self, url):
        self.url, self.at = url, 0
        with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=60) as r:
            self.size = int(r.headers["Content-Length"])

    def readable(self):
        return True

    def seekable(self):
        return True

    def tell(self):
        return self.at

    def seek(self, offset, whence=0):
        self.at = offset + (0, self.at, self.size)[whence]
        return self.at

    def readinto(self, buffer):
        end = min(self.at + len(buffer), self.size)
        if end <= self.at:
            return 0
        request = urllib.request.Request(self.url, headers={"Range": f"bytes={self.at}-{end - 1}"})
        with urllib.request.urlopen(request, timeout=60) as r:
            data = r.read()
        buffer[: len(data)] = data
        self.at += len(data)
        return len(data)


def good(path, sha256):
    return path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == sha256


out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
if not all(good(out / name, sha) for name, sha in FILES.items()):
    package = zipfile.ZipFile(io.BufferedReader(Remote(URL), 1 << 20))
    for name, sha in FILES.items():
        inside = next(n for n in package.namelist() if n.startswith("c/bin/") and n.endswith(f"/x64/{name}"))
        (out / name).write_bytes(package.read(inside))
        if not good(out / name, sha):
            sys.exit(f"{name}: unexpected contents")
