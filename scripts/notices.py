"""Generate offline notices for the locked dependencies in the local Cargo cache."""
from pathlib import Path
import tomllib

registry = Path.home()/'.cargo/registry/src/index.crates.io-1949cf8c6b5b557f'
notes = [
    'Sona — third-party notices',
    'TinyASR (https://github.com/dkaraush/tinyasr), revision c2e03f2.\n'
    'TelegramMessenger/TinyASR models, revision 0b8ad96. See TinyASR.txt.\n'
    'Silero VAD (https://github.com/snakers4/silero-vad)\n\n'+Path('packaging/Silero-LICENSE.txt').read_text(),
]
texts = {}
for dep in tomllib.loads(Path('Cargo.lock').read_text())['package']:
    if 'source' not in dep: continue
    name = dep['name']+'-'+dep['version']
    folder = registry/name
    if not folder.exists(): continue
    meta = tomllib.loads((folder/'Cargo.toml').read_text())['package']
    label = name+'  '+meta.get('license','')+'  '+meta.get('repository','')
    licenses = [p for p in sorted(folder.iterdir()) if p.is_file() and p.name.lower().startswith(('license','licence','copying','notice','copyright'))]
    if licenses:
        for path in licenses:
            body=path.read_text(errors='replace').strip()
            texts.setdefault(body,[]).append(label)
    else:
        notes.append(label)
for body,names in texts.items():
    notes.append('\n'.join(names)+'\n\n'+body)
Path('packaging/THIRD-PARTY-NOTICES.txt').write_text('\n\n'.join(notes)+'\n')
