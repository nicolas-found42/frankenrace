"""Validate the published handbook against the standalone game and retained routes."""
from collections import Counter
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit
import json
import re
import sys
import os
import subprocess

ROOT = Path(__file__).resolve().parents[1]
ORIGIN = 'nicolas-found42.github.io'
VOID = set('area base br col embed hr img input link meta param source track wbr'.split())

class Node:
    def __init__(self, tag='', attrs=()):
        self.tag = tag
        self.attrs = dict(attrs)
        self.children = []
        self.data = []
    def walk(self):
        yield self
        for child in self.children:
            yield from child.walk()
    def text(self):
        return ''.join(self.data) + ''.join(c.text() for c in self.children)

class Document(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.root = Node()
        self.stack = [self.root]
        self.feed(path.read_text())
        self.close()
        self.nodes = list(self.root.walk())
        self.ids = {n.attrs['id'] for n in self.nodes if n.attrs.get('id')}
    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs)
        self.stack[-1].children.append(node)
        if tag not in VOID:
            self.stack.append(node)
    def handle_endtag(self, tag):
        for i in range(len(self.stack)-1, 0, -1):
            if self.stack[i].tag == tag:
                del self.stack[i:]
                return
    def handle_data(self, data):
        self.stack[-1].data.append(data)

def slug(text):
    return re.sub(r'[^a-z0-9]+', '-', text.lower()).strip('-')

def unique(actual, expected, subject):
    a, e = Counter(actual), Counter(expected)
    if a != e or any(v > 1 for v in a.values()):
        raise ValueError(f'{subject}: missing {e-a}, unexpected {a-e}, duplicates {[k for k,v in a.items() if v>1]}')

game = Document(ROOT/'frankenrace.html')
manual = sorted((ROOT/'manual').glob('*.html'))
docs = {path:Document(path) for path in [ROOT/'index.html', *manual]}
release = {n.attrs['id']:n for n in game.nodes if n.attrs.get('id')}
controls = []
for n in game.nodes:
    if n.tag in ('button','input','select'):
        controls.append(n.attrs.get('id') or ('touch-'+n.attrs['data-drive'] if 'data-drive' in n.attrs else slug(n.attrs['aria-label'])))
    if n.tag == 'summary':
        controls.append('summary-'+slug(n.text()))
names = json.loads(release['build-map'].text())['weekendLanguages']
unique(names, json.loads((ROOT/'evidence/verified-30.json').read_text())['names'], 'language evidence')
def reference(file, attr, expected):
    entries = [n for n in docs[ROOT/'manual'/file].nodes if attr in n.attrs]
    unique([n.attrs[attr] for n in entries], expected, attr)
    for n in entries:
        assert any(c.tag=='a' and c.attrs.get('href','').startswith('learn.html#') for c in n.walk()), n.attrs
    return entries
reference('controls.html','data-control',controls)
lang_entries = reference('languages.html','data-language',[s[7:] for s in release if s.startswith('source-')])
unique([next(c.text() for c in n.children if c.tag=='h3') for n in lang_entries],names,'language titles')
reference('engineering.html','data-diagnostic',['inspect','circuit'])
routes = set()
def check_link(path, link):
    u = urlsplit(link)
    if u.netloc:
        if u.netloc != ORIGIN or not u.path.startswith('/frankenrace/'):
            return
        target = ROOT / unquote(u.path[len('/frankenrace/'):])
    elif u.scheme:
        return
    else:
        target = (path.parent / unquote(u.path)) if u.path else path
    if target.is_dir():
        target = target / 'index.html'
    target = target.resolve()
    if not target.is_relative_to(ROOT) or not target.exists():
        raise ValueError(f'{path.name}: broken link {link}')
    if u.fragment and target in docs and unquote(u.fragment) not in docs[target].ids:
        raise ValueError(f'{path.name}: unknown anchor {link}')
for path,doc in docs.items():
    unique([n.attrs['id'] for n in doc.nodes if 'id' in n.attrs],doc.ids,path.name)
    base = str(path.relative_to(ROOT))
    routes.add(base)
    for n in doc.nodes:
        if re.fullmatch('h[1-6]',n.tag):
            assert n.attrs.get('id'), f'Missing heading anchor in {base}'
            routes.add(base+'#'+n.attrs['id'])
        for key in ('href','src','srcset'):
            if key in n.attrs:
                check_link(path,n.attrs[key])
        if n.tag=='pre' and n.attrs.get('data-shell') != 'checked-in-ci' and n.attrs.get('data-test') not in ('grid-size','station-count','season-fixture'):
            raise ValueError('Unregistered example in '+base)
        if path.stem in ('learn','start','guides') and n.tag=='code':
            # Export mentions are linked via the engineering entry, including repeated mentions.
            for api in ('Weekend.inspect','Weekend.circuit'):
                if api in n.text():
                    assert any(a.tag=='a' and a.attrs.get('href')=='engineering.html#'+api and n in list(a.walk()) for a in doc.nodes)
for label in ('README.md','manual/readme-research.md'):
    path=ROOT/label
    for target in re.findall(r'\]\(([^\s)]+)\)',path.read_text()):
        check_link(path,target)
expected=ROOT/'manual/urls.txt'
if '--update' in sys.argv:
    # Retain historical URLs so removing a former page or anchor requires a working alias.
    old=set(expected.read_text().splitlines()) if expected.exists() else set()
    expected.write_text('\n'.join(sorted(old | routes))+'\n')
published=set(expected.read_text().splitlines())
assert routes <= published, 'Add new routes with python3 scripts/check-docs.py --update'
event_file = os.environ.get('GITHUB_EVENT_PATH')
if event_file:
    event=json.loads(Path(event_file).read_text())
    base=event.get('pull_request',{}).get('base',{}).get('sha') or event.get('before','')
    if re.fullmatch(r'[a-f0-9]{40}',base) and base.strip('0'):
        if subprocess.run(['git','cat-file','-e',base+':manual/urls.txt'],cwd=ROOT,stderr=subprocess.DEVNULL).returncode == 0:
            prior=subprocess.check_output(['git','show',base+':manual/urls.txt'],cwd=ROOT,text=True)
            assert set(prior.splitlines()) <= published, 'Historical route removed from the manifest'
for route in published:
    check_link(ROOT/'index.html',route)
print(f'{len(docs)} site pages, {len(controls)} controls, {len(names)} languages, 2 diagnostics and {len(published)} retained routes passed.')
