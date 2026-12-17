"""Family hints only. Never contact a real peer or expose a pairing token."""
import os
import plistlib
import subprocess
import sys
import tempfile
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import link

families = {"Mac mini (M6)": "mini", "Macmini9,1": "mini", "iMac Pro": "imac",
            "MacBook Pro (14-inch)": "book-pro", "MacBookAir10,1": "air",
            "MacBook": "book", "Mac Pro": "pro", "Mac Studio": "studio",
            "Mac18,5": "", "custom computer": ""}
for model, family in families.items():
    assert link._mac_family(model) == family

with tempfile.TemporaryDirectory() as tmp:
    instance = link.Link(tmp, lambda: 8787, conf={"name": "작업실"})
    with patch.object(link.sys, "platform", "darwin"):
        with patch.object(subprocess, "check_output", return_value=plistlib.dumps(
                [{"product-name": b"MacBook Pro (14-inch)\0"}])) as read:
            link.mac_family.cache_clear()
            fields = parse_qs(urlsplit(instance.qr_text("sample")).fragment)
            assert fields["n"] == ["작업실"] and fields["m"] == ["book-pro"]
            assert instance.status()["mac_family"] == "book-pro"
            assert read.call_count == 1
        with patch.object(subprocess, "check_output", side_effect=[FileNotFoundError(), "Macmini8,1\n"]):
            link.mac_family.cache_clear()
            assert link.mac_family() == "mini"
        with patch.object(subprocess, "check_output", side_effect=OSError()):
            link.mac_family.cache_clear()
            fields = parse_qs(urlsplit(instance.qr_text("sample")).fragment)
            assert "m" not in fields and fields["n"] == ["작업실"]
link.mac_family.cache_clear()
print("PASS product family, alias, caching, fallback and old QR compatibility")
