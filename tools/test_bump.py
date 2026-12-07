import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import bump


class LatestStable(unittest.TestCase):
    def test_rust_major_minor_from_patch_tags(self):
        tags = ["slim", "1-slim", "1.100.1-slim", "1.100-slim",
                "1.99.1-slim", "1.101.0-rc-slim"]
        self.assertEqual(bump.latest_stable(tags, "rust"), "1.100")

    def test_golang_major_minor(self):
        tags = ["1.27", "1.26", "1.28-rc", "latest"]
        self.assertEqual(bump.latest_stable(tags, "golang"), "1.27")

    def test_alpine_major_minor(self):
        tags = ["3.24", "3.23", "3.25-rc", "latest", "edge"]
        self.assertEqual(bump.latest_stable(tags, "alpine"), "3.24")

    def test_node_major_only(self):
        tags = ["26-slim", "25", "27-nightly", "latest", "slim"]
        self.assertEqual(bump.latest_stable(tags, "node"), "26")

    def test_debian_major_only_ignores_codenames(self):
        tags = ["13-slim", "trixie", "12-slim", "11", "latest"]
        self.assertEqual(bump.latest_stable(tags, "debian"), "13")

    def test_date_tags_are_ignored(self):
        tags = ["20261128.0", "3.24", "3.23", "3.25-rc"]
        self.assertEqual(bump.latest_stable(tags, "alpine"), "3.24")

    def test_prerelease_and_named_tags_are_ignored(self):
        tags = ["latest", "slim", "trixie", "rawhide", "nightly",
                "1.101-rc", "1.101-beta"]
        self.assertIsNone(bump.latest_stable(tags, "rust"))

    def test_highest_wins_across_variants(self):
        tags = ["1.99-slim", "1.100.1-slim-bookworm", "1.100.0-slim"]
        self.assertEqual(bump.latest_stable(tags, "rust"), "1.100")


class HubCurrent(unittest.TestCase):
    def test_families_covered_by_the_hub_lookup(self):
        for family in ("rust", "python", "node", "golang", "debian",
                       "alpine"):
            self.assertIn(family, bump.HUB_REPOS)

    def test_ubi_is_covered_by_the_redhat_registry(self):
        self.assertEqual(bump.REDHAT_REPOS["ubi"], "ubi10/ubi")

    def test_offline_fallback_keeps_manual_current(self):
        live = bump.resolve_current(lambda repo: None)
        self.assertEqual(live["rust"], bump.CURRENT["rust"])
        self.assertEqual(live["ubi"], bump.CURRENT["ubi"])

    def test_live_lookup_overrides_fallback(self):
        def fake_fetch(repo):
            if repo == "library/rust":
                return ["1.100.1-slim", "1.99-slim", "1.101-rc"]
            return None
        live = bump.resolve_current(fake_fetch)
        self.assertEqual(live["rust"], "1.100")
        self.assertEqual(live["node"], bump.CURRENT["node"])

    def test_redhat_lookup_resolves_ubi(self):
        def fake_fetch(repo):
            if repo == "ubi10/ubi":
                return ["10.1", "10.0", "9.6"]
            return None
        live = bump.resolve_current(fake_fetch)
        self.assertEqual(live["ubi"], "10")

    def test_hub_fetch_paginates_through_next(self):
        pages = {
            "https://hub.docker.com/v2/repositories/library/rust/tags?page_size=100":
                FakeResponse({"results": [{"name": "1.100-slim"}],
                              "next": "https://hub.docker.com/v2/repositories/library/rust/tags?page_size=100&page=2"}),
            "https://hub.docker.com/v2/repositories/library/rust/tags?page_size=100&page=2":
                FakeResponse({"results": [{"name": "1.99-slim"}], "next": None}),
        }
        self.assertEqual(
            bump.registry_tags("library/rust", route(pages)),
            ["1.100-slim", "1.99-slim"])

    def test_redhat_fetch_follows_link_and_probes_next_major(self):
        pages = {
            "https://registry.access.redhat.com/v2/ubi10/ubi/tags/list":
                FakeResponse({"tags": ["10.0"]},
                             link="</v2/ubi10/ubi/tags/list?n=100&last=10.0>; rel=\"next\""),
            "https://registry.access.redhat.com/v2/ubi10/ubi/tags/list?n=100&last=10.0":
                FakeResponse({"tags": ["10.1"]}),
            "https://registry.access.redhat.com/v2/ubi11/ubi/tags/list":
                FakeResponse({}, status=404),
        }
        self.assertEqual(
            bump.registry_tags("ubi10/ubi", route(pages)),
            ["10.0", "10.1"])


class FakeResponse:
    def __init__(self, blob, link=None, status=200):
        self.blob = blob
        self.headers = {"Link": link} if link else {}
        self.status = status

    def read(self):
        return json.dumps(self.blob).encode()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def route(pages):
    def urlopen(url, timeout=None):
        if url not in pages:
            raise OSError(f"unexpected url {url}")
        response = pages[url]
        if response.status != 200:
            raise OSError(f"HTTP {response.status}")
        return response
    return urlopen


if __name__ == "__main__":
    unittest.main()
