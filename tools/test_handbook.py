from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from check_handbook import problems


class HandbookTests(TestCase):
    def test_navigation(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'docs').mkdir()
            (root / 'README.md').write_text('[docs](docs/README.md)')
            page = root / 'docs/README.md'
            page.write_text('[home](../README.md)')
            self.assertFalse(problems(root))
            (root / 'docs/topic.md').write_text('test')
            self.assertTrue(problems(root))
            page.write_text('[more](topic.md#topic)')
            self.assertFalse(problems(root))
            for link in ('missing.md', '../../outside.md', '/tmp/example.md'):
                page.write_text('[more](topic.md) [bad](' + link + ')')
                self.assertTrue(problems(root))

    def test_examples_are_not_navigation(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'docs').mkdir()
            (root / 'docs/README.md').write_text('# Docs')
            for example in ('`[docs](docs/README.md)`', '```md\n[docs](docs/README.md)\n```'):
                (root / 'README.md').write_text(example)
                self.assertTrue(problems(root))
