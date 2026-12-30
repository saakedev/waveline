from html.parser import HTMLParser
from pathlib import Path
import unittest

WEB = Path(__file__).resolve().parents[1]


class Home(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tags = []
        self.feed((WEB / "page/index.html").read_text())

    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, dict(attrs)))


class LaunchCopy(unittest.TestCase):
    def test_privacy(self):
        page = (WEB / "words/privacy.html").read_text().split("<h2>The Linux app</h2>")[1].split("<h2>")[0]
        self.assertNotIn("never looks for a newer Waveline", page)
        for detail in ("GitHub", "by default", "Update by itself", "package manager"):
            self.assertIn(detail, page)

    def test_warning_before_play(self):
        tags = [attrs for _, attrs in Home().tags]
        play = next(attrs for attrs in tags if attrs.get("data-do") == "play")
        self.assertEqual(play.get("aria-describedby"), "flash-warning")
        warning = next(attrs for attrs in tags if attrs.get("id") == "flash-warning")
        self.assertLess(tags.index(warning), tags.index(play))
        self.assertNotIn("hidden", warning)
        self.assertIn('id="flash-warning">The visualizer contains flashing lights.', (WEB / "page/index.html").read_text())
        self.assertNotIn(".pitch p:not(#trouble) { display: none", (WEB / "page/style.css").read_text())

    def test_link_previews(self):
        meta = {a.get("property", a.get("name")): a.get("content") for tag, a in Home().tags if tag == "meta"}
        for network in ("og", "twitter"):
            self.assertNotIn("for Windows", meta[network + ":title"])
            self.assertIn("Windows, Mac or Linux", meta[network + ":description"])


if __name__ == "__main__":
    unittest.main()
