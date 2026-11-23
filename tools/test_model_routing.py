"""Regression tests for the explicit KeyGlass model handoff."""
import os
import json
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import doc_author  # noqa: E402
import lesson_author  # noqa: E402


class ModelRoutingTests(unittest.TestCase):
    def test_doc_author_never_defaults_to_anthropic_checker(self):
        self.assertEqual(doc_author.WRITER_MODEL, "openai/gpt-5.6-luna")
        self.assertIsNone(doc_author.CHECKER_MODEL)

    def test_lesson_author_never_defaults_to_anthropic_checker(self):
        self.assertEqual(lesson_author.WRITER_MODEL, "openai/gpt-5.6-luna")
        self.assertIsNone(lesson_author.CHECKER_MODEL)

    def test_doc_author_without_checker_keeps_generated_content_unreviewed(self):
        with tempfile.TemporaryDirectory() as root:
            explain = os.path.join(root, "packs", "explain")
            sources = os.path.join(explain, "sources")
            os.makedirs(sources)
            pack_path = os.path.join(explain, "autocad.json")
            source_path = os.path.join(sources, "autocad-docs.json")
            with open(pack_path, "w", encoding="utf-8") as f:
                json.dump({"entries": {"LINE": {"status": "rules", "title": "Line", "plain": ""}}}, f)
            with open(source_path, "w", encoding="utf-8") as f:
                json.dump({"LINE": {"title": "LINE Command", "url": "https://example.invalid/line", "text": "Draws a line."}}, f)

            calls = []

            def fake_chat(key, model, prompt, user, **kwargs):
                calls.append(model)
                if model == doc_author.WRITER_MODEL:
                    return ([{"id": "LINE", "title": "Draw a line", "plain": "Creates a line.", "steps": [], "tip": "", "basis": "docs"}], 0.01)
                return ([{"id": "LINE", "ok": True, "problems": ""}], 0.01)

            import warnings
            with warnings.catch_warnings(record=True) as caught:
                warnings.simplefilter("always", ResourceWarning)
                with patch.object(doc_author, "ROOT", root), patch.object(doc_author, "api_key", return_value="fake"), patch.object(doc_author, "chat", side_effect=fake_chat):
                    self.assertEqual(doc_author.main(["--app", "autocad"]), 0)
            self.assertFalse([w for w in caught if issubclass(w.category, ResourceWarning)])

            with open(pack_path, encoding="utf-8") as f:
                saved = json.load(f)["entries"]["LINE"]
            self.assertEqual(calls, [doc_author.WRITER_MODEL])
            self.assertEqual(saved["status"], "ai-unreviewed")

    def test_lesson_author_without_checker_keeps_generated_lessons_unreviewed(self):
        with tempfile.TemporaryDirectory() as root:
            explain = os.path.join(root, "packs", "explain")
            os.makedirs(explain)
            lessons_dir = os.path.join(root, "packs", "lessons")
            os.makedirs(lessons_dir)
            with open(os.path.join(explain, "autocad.json"), "w", encoding="utf-8") as f:
                json.dump({"entries": {"LINE": {"title": "Line", "plain": "Creates a line.", "steps": [], "status": "ai-checked"}}}, f)

            calls = []

            def fake_chat(key, model, prompt, user, **kwargs):
                calls.append(model)
                return ([{"title": "Draw a line", "goal": "Make one line.", "steps": [
                    {"command": "LINE", "say": "Start the line."},
                    {"command": "LINE", "say": "Choose its end."},
                    {"command": "LINE", "say": "Finish the line."},
                ]}], 0.01)

            import warnings
            with warnings.catch_warnings(record=True) as caught:
                warnings.simplefilter("always", ResourceWarning)
                with patch.object(lesson_author, "ROOT", root), patch.object(lesson_author, "api_key", return_value="fake"), patch.object(lesson_author, "chat", side_effect=fake_chat):
                    self.assertEqual(lesson_author.main(["--app", "autocad", "--count", "1"]), 0)
            self.assertFalse([w for w in caught if issubclass(w.category, ResourceWarning)])

            with open(os.path.join(lessons_dir, "autocad.json"), encoding="utf-8") as f:
                saved = json.load(f)["lessons"][0]
            self.assertEqual(calls, [lesson_author.WRITER_MODEL])
            self.assertEqual(saved["status"], "ai-unreviewed")


if __name__ == "__main__":
    unittest.main()
