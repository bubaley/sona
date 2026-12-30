"""Fetch the pinned Rust source without the upstream multi-GB weights."""
import concurrent.futures, hashlib, json, pathlib, subprocess
REV = 'c2e03f26442ab2e4b9e14c3919a85eede2f86d84'
BASE = 'dkaraush/tinyasr'
def get(url):
    return subprocess.check_output(['curl','-fsSL','--retry','4',url])
def fetch(item):
    path = item['path']
    if item['type']!='blob' or not (path.startswith('src/') or path in ['LICENSE','Cargo.toml','README.md','NOTICE']): return
    data = get(f'https://raw.githubusercontent.com/{BASE}/{REV}/{path}')
    assert hashlib.sha1(f'blob {len(data)}\0'.encode()+data).hexdigest()==item['sha']
    dest = pathlib.Path('vendor/tinyasr') / path
    dest.parent.mkdir(parents=True,exist_ok=True)
    dest.write_bytes(data)
tree=json.loads(get(f'https://api.github.com/repos/{BASE}/git/trees/{REV}?recursive=1'))
assert not tree['truncated']
with concurrent.futures.ThreadPoolExecutor(8) as pool:
    list(pool.map(fetch,tree['tree']))
