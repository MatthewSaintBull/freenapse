"""Generate Rust catalogue expressions from src/<language>.json (no build-time Python)."""
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
for path in sorted((root / "src").glob("*.json")):
    catalog = json.loads(path.read_text(encoding="utf-8"))
    quoted = lambda s: json.dumps(s, ensure_ascii=False)
    rows = "".join(f"    ({quoted(en)}, {quoted(translation)}),\n" for en, translation in catalog.items())
    path.with_suffix(".rs").write_text(
        f"// Generated from {path.name}; run tools/generate_translations.py after editing.\n&[\n" + rows + "]\n",
        encoding="utf-8",
    )
