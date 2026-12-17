"""Assemble the isolated workbench sources into the offline-capable HTML. Run with --check in CI."""
from pathlib import Path
import argparse

def bundle(html, directory):
    for name, prefix, suffix in [('live-projects.js', '// ', ''), ('home.js', '// ', ''), ('home.css', '/* ', ' */'),
                                 ('inbox-data.js', '// ', ''), ('open-link.js', '// ', ''), ('inbox-view.js', '// ', ''), ('inbox.css', '/* ', ' */'),
                                 ('decision-receipts.js', '// ', ''), ('notice-settings.js', '// ', ''), ('notice-panel.js', '// ', ''),
                                 ('notice-settings.css', '/* ', ' */'), ('connection.js', '// ', ''),
                                 ('offline.js', '// ', ''), ('offline.css', '/* ', ' */'), ('settings-pane.js', '// ', ''), ('settings-pane.css', '/* ', ' */'), ('surfaces.css', '/* ', ' */'), ('surfaces.js', '// ', ''),
                                 ('attachment-tray.css', '/* ', ' */'), ('attachment-review.css', '/* ', ' */'),
                                 ('attachment-review.js', '// ', ''), ('composer-session.js', '// ', ''), ('composer-session.css', '/* ', ' */'),
                                 ('water-motion.js', '// ', ''), ('workbench.js', '// ', ''), ('workbench-draft.js', '// ', ''), ('workbench-position.js', '// ', ''), ('workbench-navigation.js', '// ', ''), ('workbench.css', '/* ', ' */'),
                                 ('reading-position.js', '// ', ''), ('reading-position.css', '/* ', ' */'),
                                 ('calendar-data.js', '// ', ''), ('calendar-view.js', '// ', ''), ('calendar.css', '/* ', ' */'),
                                 ('previews.js', '// ', ''), ('previews.css', '/* ', ' */')]:
        start, end = (prefix + word + ' ' + name + suffix for word in ['start', 'end'])
        if html.count(start) != 1 or html.count(end) != 1:
            raise ValueError('Missing or duplicate marker for ' + name)
        left = html.index(start) + len(start)
        right = html.index(end, left)
        html = html[:left] + '\n' + (directory / name).read_text().rstrip() + '\n' + html[right:]
    return html

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    path = Path(__file__).resolve().parents[1] / 'web' / 'index.html'
    original = path.read_text()
    result = bundle(original, path.parent)
    if args.check and original != result:
        raise SystemExit('Rebuild with python3 tools/bundle_workbench.py')
    if original != result:
        path.write_text(result)
