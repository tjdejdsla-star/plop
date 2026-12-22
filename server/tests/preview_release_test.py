"""Exercise the GitHub release name, installed version and the existing preview updater together."""
import json
import os
from pathlib import Path
import sys
import tempfile
from unittest.mock import patch

import _kit  # noqa: F401

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import selfupdate as updates
from tools.release import build_release, cask


class Store(dict):
    def set(self, key, value):
        self[key] = value

    def changed(self):
        pass


def run():
    base, tag = "1.17.0", "v1.17.0-preview.7"
    full = build_release.distribution_version(base, tag)
    assert full == tag[1:]
    assert build_release.distribution_version(base, None) == base
    assert build_release.distribution_version(base, "v" + base) == base
    try:
        build_release.distribution_version(base, "v1.16.0-preview.7")
    except ValueError:
        pass
    else:
        raise AssertionError("Mismatched server and tag")
    with tempfile.TemporaryDirectory() as d, patch.object(updates, "HERE", d), patch.dict(os.environ, {"HUB_DATA": d, "HUB_UPDATE_NET": "1"}):
        root = Path(d)
        (root/"server.py").write_text('VERSION = "'+base+'"\n')
        repo = "example/plop"
        url = f"https://github.com/{repo}/releases/download/{tag}/plop-{full}.dmg"
        rb = cask.text(full, "a"*64, repo, app=True, tag=tag)
        assert url in rb.replace("#{version}", full)
        def mark(version):
            (root/"release.json").write_text(json.dumps({"repo": repo, "version": version}))
        def fetch(_):
            return [{"tag_name":tag, "prerelease":True, "assets":[{"name":url.rsplit("/",1)[1], "browser_download_url": url}]}]
        mark(base + "-preview.6")
        s = Store(seed=True)
        updates.set_prefs(s, {"channel": "beta"})
        assert updates.check(s, force=True, fetch=fetch)["can"]
        assert s["selfupdate:last"]["url"] == url
        mark(full)
        assert updates.current() == full
        assert not updates.check(s, force=True, fetch=fetch)["can"]
        mark(base)   # a final release is newer than its own previews
        assert not updates.check(s, force=True, fetch=fetch)["can"]
        mark("1.16.0-preview.42")
        assert updates.current() == base
        mark(base+"-preview.7/invalid")
        assert updates.current() == base
    print("PASS preview upgrade, public URL, installed version and repeat checks")


if __name__ == "__main__":
    run()
