"""Compare conservative publisher URL retrieval and naive label similarity over the entire catalog."""

import gzip
import hashlib
import json
import math
import re
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path
from urllib.parse import unquote, urlsplit
from xml.etree import ElementTree

REPO = Path(__file__).resolve().parents[3] / "assets"
YEAR = re.compile(r"\b(?:19|20)\d{2}\b")
SHORT_YEAR = re.compile(r"(?:^|\s)['’](\d\d)\b")
MAKE_ALIASES = {
    "alfa romeo": ("alfa romeo", "alfa"),
    "aston martin": ("aston martin",),
    "chevrolet": ("chevrolet", "chevy"),
    "mercedes benz": ("mercedes benz", "mercedes amg", "mercedes", "m b"),
    "volkswagen": ("volkswagen", "vw"),
    "land rover": ("land rover",),
    "mini": ("mini", "bmw mini"),
    "gm": ("general motors", "gm"),
    "ac": ("ac cars", "shelby ac"),
}
MAKES = [
    "abarth",
    "acura",
    "alpine",
    "aprilia",
    "audi",
    "bentley",
    "bmw",
    "buick",
    "cadillac",
    "caterham",
    "chaparral",
    "chrysler",
    "citroen",
    "daihatsu",
    "datsun",
    "dodge",
    "ducati",
    "eagle",
    "ferrari",
    "fiat",
    "ford",
    "ginetta",
    "holden",
    "honda",
    "hummer",
    "hyundai",
    "infiniti",
    "isuzu",
    "jaguar",
    "jeep",
    "kawasaki",
    "kia",
    "lada",
    "lamborghini",
    "lancia",
    "lexus",
    "lincoln",
    "lotus",
    "maserati",
    "mazda",
    "mclaren",
    "mercury",
    "mitsubishi",
    "morgan",
    "nissan",
    "oldsmobile",
    "opel",
    "pagani",
    "panoz",
    "peugeot",
    "plymouth",
    "pontiac",
    "porsche",
    "renault",
    "ruf",
    "saab",
    "saleen",
    "scion",
    "seat",
    "shelby",
    "skoda",
    "spyker",
    "subaru",
    "suzuki",
    "toyota",
    "triumph",
    "tvr",
    "vauxhall",
    "volvo",
]
for make in MAKES:
    MAKE_ALIASES.setdefault(make, (make,))
ALIASES = {
    tuple(alias.split()): make
    for make, aliases in MAKE_ALIASES.items()
    for alias in aliases
}
ALIAS_LENGTHS = sorted({len(a) for a in ALIASES}, reverse=True)
REGIONS = {
    "us": {
        "us",
        "usa",
        "nas",
        "america",
        "american",
        "north-american",
        "north-america",
    },
    "jp": {"jp", "jdm", "japan", "japanese"},
    "uk": {"uk", "gb", "britain", "british"},
    "eu": {"eu", "europe", "european", "euro"},
    "au": {"au", "australia", "australian"},
    "ca": {"canada", "canadian"},
}
ROLE = {
    "nonstandard": r"\b(?:prototype|concept|preproduction|pre production|race car|racecar|rally car|rally raid|track only|gtlm|wrc|dtm|jgtc|lmp[123]?|nasc?a?r|safety car|pace car|police|patrol|tuned|tuner|modified|specialty file|dub edition|drag car|coachbuild|restomod)\b",
    "test": r"\b(?:tested|test|comparison|comparo|road test|track test|review)\b",
    "first_drive": r"\b(?:first drive|first look|preview|quick spin|walkaround)\b",
}
ROLE = {label: re.compile(regex) for label, regex in ROLE.items()}
SHORT_TRIMS = {
    "gt",
    "gts",
    "s",
    "ss",
    "r",
    "rs",
    "rt",
    "st",
    "type",
    "turbo",
    "sport",
    "super",
    "custom",
}
GRADE = {
    "gt",
    "gts",
    "rs",
    "r",
    "sti",
    "wrx",
    "srt4",
    "srt8",
    "srt10",
    "supercharged",
    "turbo",
    "gtr",
    "gt3",
    "gt4",
    "sport",
    "gt500",
    "evo",
    "gsr",
    "mr",
    "grand",
    "cobra",
    "spec",
    "type",
    "s",
    "plus",
}
BODY = {
    "coupe": {"coupe", "fastback", "hardtop"},
    "open": {"convertible", "roadster", "spider", "spyder", "cabriolet"},
    "sedan": {"sedan", "saloon"},
    "wagon": {"wagon", "estate", "avant", "touring", "sportwagen"},
    "hatch": {"hatchback", "hatch"},
    "truck": {"truck", "pickup"},
}
BODY_WORDS = set().union(*BODY.values())
STOP = {
    "the",
    "of",
    "and",
    "with",
    "in",
    "for",
    "at",
    "an",
    "a",
    "aint",
    "by",
    "test",
    "tested",
    "testing",
    "track",
    "instrumented",
    "road",
    "review",
    "comparison",
    "compare",
    "short",
    "take",
    "first",
    "drive",
    "long",
    "term",
    "magazine",
    "archive",
    "vs",
    "edition",
    "model",
    "story",
    "classic",
    "owned",
    "history",
    "special",
    "msrp",
}
DESCRIPTIVE = BODY_WORDS | {
    "liter",
    "litre",
    "engine",
    "generation",
    "first",
    "second",
    "third",
    "cars",
    "vehicle",
    "exterior",
    "wheelbase",
    "turbocharged",
    "supercharged",
    "awd",
    "fwd",
    "rwd",
    "manual",
    "automatic",
    "eec",
    "north",
    "european",
    "japanese",
    "american",
    "europe",
    "japan",
    "u",
    "s",
    "us",
    "uk",
    "jdm",
    "sportscar",
    "production",
    "launch",
}
MAKE_GROUP = re.compile(r"^gt4_([a-z]+)\d{4}$|^mcla_vpd?_([a-z]{2,3})_")
VARIANT_PREFIX = re.compile(r"^(?:[1-9]\d{3}\b|my[1-9]\d{3}\b|us\b|uk\b|jdm\b)")


def norm(s):
    s = (
        unicodedata.normalize("NFKD", unquote(s))
        .encode("ascii", "ignore")
        .decode()
        .casefold()
    )
    s = re.sub(r"\b(?:[12]\.\d|[345678]\.\d|\d+(?:\.\d)?l)\b", " ", s)
    # Keep common alphabetic/numeric model codes consistent through slugs and labels.
    s = re.sub(r"\b([a-z]{1,4})[-_/]([1-9]\d{0,2}[a-z]?)\b", r"\1\2", s)
    s = re.sub(r"\b([1-9]\d{0,2})[-_]([a-z]{1,3})\b", r"\1\2", s)
    s = re.sub(
        r"\b(?:srt)[-_ ](?=\d)|\b(?:rs|rx|mx|gt|cl|clk|sl)[-_ ](?=\d{1,3}\b)",
        lambda m: m[0][:-1],
        s,
    )
    s = s.replace("m.b.", "mercedes benz").replace("u.s.", "us")
    return tuple(re.findall(r"[a-z0-9]+", s))


def make_spans(words):
    spans = []
    i = 0
    while i < len(words):
        for size in ALIAS_LENGTHS:
            if (make := ALIASES.get(words[i : i + size])) is not None:
                spans.append((i, i + size, make))
                i += size
                break
        else:
            i += 1
    return spans


def year_from(text):
    year = YEAR.search(text)
    if year:
        return int(year[0])
    short = SHORT_YEAR.search(text)
    if short:
        n = int(short[1])
        return n + (2000 if n < 35 else 1900)
    return None


def region(words):
    names = set(words)
    return [key for key, aliases in REGIONS.items() if names & aliases]


def roles(words):
    phrase = " ".join(words)
    return sorted(key for key, pattern in ROLE.items() if pattern.search(phrase))


def trim_words(words):
    return tuple(
        x
        for x in words
        if not YEAR.fullmatch(x)
        and x not in DESCRIPTIVE
        and x not in STOP
        and not x.isdecimal()
        and not re.fullmatch(r"\d+(?:mt|at|valve|hp|cc)", x)
    )


def model_words(words, start):
    return trim_words(words[start:])[:5]


def author_labels(row, published):
    out = [("catalog", row["name"])]
    for key in ("name", "variant"):
        val = published.get(key)
        if isinstance(val, str) and len(val) < 125:
            out.append((key, val))
    return out


def load_roster(catalog, specs):
    groups = defaultdict(Counter)
    model_makes = defaultdict(set)
    for row in catalog:
        for _, name in author_labels(row, specs.get(row["id"], {})):
            w = norm(name)
            spans = make_spans(w)
            if not spans:
                continue
            _, end, make = spans[0]
            words = model_words(w, end)
            if words:
                if len(words[0]) >= 3:
                    model_makes[words[0]].add(make)
                if match := MAKE_GROUP.search(row["code"].lower()):
                    groups[next(group for group in match.groups() if group)].update(
                        [make]
                    )
    for row in catalog:
        labels = author_labels(row, specs.get(row["id"], {}))
        identity_year = (
            int(row["year"])
            if str(row.get("year", "")).isdigit()
            else year_from(row["name"])
        )
        if identity_year is None:
            identity_year = next(
                (
                    year_from(s)
                    for k, s in labels
                    if k == "variant" and VARIANT_PREFIX.match(s.lower())
                ),
                None,
            )
        model_forms = defaultdict(list)
        native_brand = None
        make_known = None
        body = set()
        found_regions = set()
        found_roles = set()
        base_words = ()
        for field, label in labels:
            words = norm(re.sub(r"['’]\d{2}\b", "", label))
            spans = make_spans(words)
            found_regions.update(region(words))
            found_roles.update(roles(words))
            if field == "catalog":
                base_words = tuple(
                    x for x in words if not YEAR.fullmatch(x) and x not in STOP
                )
                if spans and spans[0][0] <= 2:
                    native_brand = spans[0][2]
            if row["name"].startswith("_") and field == "catalog":
                continue
            if spans and spans[0][0] <= 5:
                _, end, make = spans[0]
                model = model_words(words, end)
                if model:
                    model_forms[make].append(model)
                    make_known = make
            elif tag := model_words(words, 0):
                model_forms[None].append(tag)
            body.update(key for key, aliases in BODY.items() if set(words) & aliases)
        make_known = native_brand or make_known
        if make_known is None and row["game"] == "ford-racing-2":
            make_known = "ford"
        if make_known is None and (match := MAKE_GROUP.search(row["code"].lower())):
            votes = groups[next(group for group in match.groups() if group)]
            if (
                votes
                and (choice := votes.most_common(1)[0])[1] >= 2
                and choice[1] / sum(votes.values()) >= 0.85
            ):
                make_known = choice[0]
        if make_known is None:
            family_choices = {
                m
                for model in model_forms[None]
                for token in model[:1]
                for m in model_makes[token]
                if len(model_makes[token]) == 1
            }
            if len(family_choices) == 1:
                make_known = family_choices.pop()
        forms = tuple(
            dict.fromkeys(model_forms.get(make_known, []) + model_forms.get(None, []))
        )
        nonroad = (
            row["class"] in {"racecar", "concept", "copcar", "copbike", "chopper"}
            or "nonstandard" in found_roles
            or row["name"].startswith("_")
        )
        yield {
            "id": row["id"],
            "display": row["name"],
            "game": row["game"],
            "year": identity_year,
            "make": make_known,
            "forms": forms,
            "base": base_words,
            "nonroad": nonroad,
            "region": sorted(found_regions),
            "body": sorted(body),
        }


def load_articles(paths):
    urls = {}
    for path in paths:
        with gzip.open(path) as stream:
            for el in ElementTree.parse(stream).getroot():
                url = el.findtext("{*}loc")
                if url is None:
                    continue
                slug = urlsplit(url).path.rstrip("/").split("/")[-1]
                route = urlsplit(url).path
                if not (route.startswith(("/reviews/", "/features/"))):
                    continue
                if re.fullmatch(r"a\d+", slug) or "table-of-contents" in slug:
                    continue
                words = norm(slug)
                if not words:
                    continue
                urls[url] = {
                    "words": words,
                    "spans": make_spans(words),
                    "roles": roles(words),
                    "tokens": set(words) - STOP,
                }
    return urls


def fuzzy_score(base, article, idf):
    tokens = article["tokens"]
    shared = set(base) & tokens
    overlap = math.fsum(idf.get(t, 0) for t in shared)
    if not overlap:
        return 0.0
    query = math.fsum(idf.get(t, 0) for t in set(base))
    doc = math.fsum(idf.get(t, 0) for t in tokens)
    return 2 * overlap / (query + doc)


def near_segment(words, offset, maker_start, end):
    next_sep = next(
        (index for index in range(offset, end) if words[index] in ("vs", "versus")), end
    )
    start = maker_start
    if maker_start and YEAR.fullmatch(words[maker_start - 1]):
        start = maker_start - 1
    return words[start:next_sep]


def body_from(words):
    return {key for key, tokens in BODY.items() if set(words) & tokens}


def conservative(asset, doc):
    if asset["nonroad"] or not asset["forms"]:
        return None
    w = doc["words"]
    best = None
    for model in asset["forms"]:
        for i, token in enumerate(w):
            if token != model[0]:
                continue
            matched = next(
                (
                    n
                    for n in range(min(len(model), 4), 0, -1)
                    if tuple(w[i : i + n]) == model[:n]
                ),
                0,
            )
            if not matched:
                continue
            spans = doc["spans"]
            maker = next(
                (span for span in reversed(spans) if span[1] <= i and i - span[1] <= 3),
                None,
            )
            if maker and ("vs" in w[maker[1] : i] or "versus" in w[maker[1] : i]):
                maker = None
            if maker and asset["make"] and maker[2] != asset["make"]:
                continue
            witnessed = maker is not None and asset["make"] == maker[2]
            if (
                len(model) == 1
                and model[0] in SHORT_TRIMS
                and (not witnessed or i != maker[1])
            ):
                continue
            # A model-only hit is a review lead when the article supplies no maker.
            if not witnessed and (
                len(token) < 3 or token in {"turbo", "type", "sport", "super", "custom"}
            ):
                continue
            start = maker[0] if maker else i
            end = next((span[0] for span in spans if span[0] > i), len(w))
            seg = near_segment(w, i, start, end)
            years = {int(t) for t in seg if YEAR.fullmatch(t)}
            relation = (
                "exact"
                if len(years) == 1 and asset["year"] in years
                else "other"
                if years and asset["year"] is not None and asset["year"] not in years
                else "unknown"
            )
            expected_grade = set(model[1:]) & GRADE
            article_grade = set(seg) & GRADE
            explicit_countergrade = bool(
                article_grade - expected_grade
                and expected_grade.isdisjoint(article_grade)
            )
            absent_grade = bool(expected_grade - set(seg))
            body_unspecified = asset["body"] == ["open"] and "open" not in body_from(
                seg
            )
            is_variant = (matched >= 2 or len(model) == 1) and not (
                explicit_countergrade or absent_grade or body_unspecified
            )
            regional = set(region(seg))
            regional_conflict = bool(
                asset["region"]
                and regional
                and set(asset["region"]).isdisjoint(regional)
            )
            body = body_from(seg)
            body_conflict = bool(
                len(asset["body"]) == 1 and body and set(asset["body"]).isdisjoint(body)
            )
            s_roles = set(roles(seg))
            signalled_test = (
                "test" in doc["roles"] and "first_drive" not in doc["roles"]
            )
            if (
                "nonstandard" in s_roles
                or len(spans) <= 1
                and "nonstandard" in doc["roles"]
            ):
                continue
            if body_conflict or regional_conflict or relation == "other":
                continue
            exact = bool(
                relation == "exact" and witnessed and is_variant and signalled_test
            )
            score = (
                (4 if exact else 0)
                + (2 if witnessed else 0)
                + (2 if relation == "exact" else 0)
            )
            score += min(matched, 4) * 0.4 + (0.5 if signalled_test else 0)
            context = {
                "score": round(score, 3),
                "strong": exact,
                "year": relation,
                "make_witnessed": witnessed,
                "model": " ".join(model[:matched]),
                "body": sorted(body),
                "region": sorted(regional),
            }
            if best is None or score > best["score"]:
                best = context
    return best


def search(assets, articles):
    index = defaultdict(set)
    for url, doc in articles.items():
        for token in doc["tokens"]:
            index[token].add(url)
    idf = {
        word: math.log(1 + len(articles) / len(urls)) for word, urls in index.items()
    }
    output = {}
    for asset in assets:
        tokens = set(asset["base"])
        filt = {form[0] for form in asset["forms"]}
        if asset["make"]:
            filt.update(asset["make"].split())
        pool = set().union(*(index[t] for t in filt)) if filt else set()
        basic = (
            set().union(*(index[t] for t in tokens if not YEAR.fullmatch(t)))
            if tokens
            else set()
        )
        fuzzy = [(fuzzy_score(asset["base"], articles[url], idf), url) for url in basic]
        fuzzy = [
            {"score": round(s, 4), "source": url}
            for s, url in sorted(fuzzy, key=lambda row: (-row[0], row[1]))[:8]
            if s >= 0.30
        ]
        strict = []
        for url in pool:
            if hit := conservative(asset, articles[url]):
                strict.append(dict(source=url, **hit))
        strict.sort(key=lambda row: (-row["score"], row["source"]))
        output[asset["id"]] = {
            "identity": asset,
            "conservative_total": len(strict),
            "conservative": strict[:12],
            "naive": fuzzy,
        }
    return output


def scan_fleet(shards):
    roster_raw = (REPO / "cars/catalog.json").read_bytes()
    specs_raw = (REPO / "vehicle_specs.json").read_bytes()
    gt_raw = (REPO / "gt_stock.json").read_bytes()
    additional_raw = (REPO / "additional_stock.json").read_bytes()
    gt_data = json.loads(gt_raw)
    additional_data = json.loads(additional_raw)
    published = json.loads(specs_raw)
    assets = list(load_roster(json.loads(roster_raw)["cars"], published))
    for asset in assets:
        asset_id = asset["id"]
        fields = {
            **gt_data.get(asset_id, {}),
            **additional_data.get(asset_id, {}),
            **published.get(asset_id, {}),
        }
        asset["input_context"] = {
            field: fields[field]
            for field in ("power_kw", "mass_kg", "gear_count", "front_drive_fraction")
            if field in fields
        }
    if len(assets) != 1262 or len({row["id"] for row in assets}) != 1262:
        raise ValueError("expected 1,262 distinct vehicle IDs for the pinned fleet")
    articles = load_articles(shards)
    results = search(assets, articles)
    return {
        "urls_scored": len(articles),
        "roster_size": len(assets),
        "hashes": {
            "catalog": hashlib.sha256(roster_raw).hexdigest(),
            "published_profiles": hashlib.sha256(specs_raw).hexdigest(),
            "gt_stock": hashlib.sha256(gt_raw).hexdigest(),
            "additional_stock": hashlib.sha256(additional_raw).hexdigest(),
            "shards": {
                p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in shards
            },
        },
        "results": results,
    }
