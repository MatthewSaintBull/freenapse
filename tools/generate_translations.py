"""Regenerate src/ru.rs after editing the English → Russian catalog src/ru.json."""
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
catalog = json.loads((root / 'src/ru.json').read_text(encoding='utf-8'))
quoted = lambda s: json.dumps(s, ensure_ascii=False)
rows = ''.join(f'    ({quoted(en)}, {quoted(ru)}),\n' for en, ru in catalog.items())
(root / 'src/ru.rs').write_text('// Generated from ru.json; run tools/generate_translations.py after editing.\npub const RU: &[(&str, &str)] = &[\n' + rows + '];\n', encoding='utf-8')
