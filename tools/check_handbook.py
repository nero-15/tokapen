"""Check local inline links and discoverability of tokapen's own Markdown pages."""
from pathlib import Path
import re
from urllib.parse import unquote, urlsplit

LINK = re.compile(r'\]\(([^\s)]+)(?:\s+"[^"]*")?\)|<img\s+src="([^"]+)"')


def problems(root):
    root = root.resolve()
    docs = root / 'docs'
    pages = {p for p in docs.rglob('*.md') if docs / 'reference' not in p.parents}
    pages.update(root / name for name in ('README.md', 'AGENTS.md', 'SECURITY.md')
                 if (root / name).is_file())
    pending = [root / 'README.md']
    seen, errors = set(), []
    if docs / 'README.md' not in pages:
        errors.append('missing docs/README.md')
    while pending:
        page = pending.pop()
        if page in seen:
            continue
        seen.add(page)
        if not page.is_file():
            errors.append('missing ' + str(page.relative_to(root)))
            continue
        text = re.sub(r'^```.*?^```', '', page.read_text(encoding='utf8'), flags=re.M | re.S)
        text = re.sub(r'(`+)[^`\n]*?\1', '', text)
        for link, image in LINK.findall(text):
            url = urlsplit(link or image)
            if url.scheme in ('https', 'http', 'mailto') or not url.path:
                continue
            path = Path(unquote(url.path))
            target = (page.parent / path).resolve()
            if url.scheme or url.netloc or path.is_absolute() or not target.is_relative_to(root) or not target.exists():
                errors.append(f'{page.relative_to(root)} -> {link or image}')
            elif target in pages:
                pending.append(target)
    errors.extend('unreachable ' + str(p.relative_to(root)) for p in sorted(pages - seen))
    return errors


if __name__ == '__main__':
    issues = problems(Path(__file__).resolve().parents[1])
    if issues:
        raise SystemExit('\n'.join(issues))
    print('Handbook links OK')
