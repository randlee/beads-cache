from pathlib import Path
root = Path(__file__).resolve().parents[3]
parts = [root / '.sc/judge-jev/author' / f'REQ-BDC-{n}' / 'record.md' for n in range(1101, 1106)]
missing = [str(p) for p in parts if not p.exists()]
if missing:
    raise SystemExit('Missing author draft: ' + ', '.join(missing))
out = root / 'docs/records/requirements.md'
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text('\n\n'.join(p.read_text().rstrip() for p in parts) + '\n')
print(out)
