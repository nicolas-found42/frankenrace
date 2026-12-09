#!/usr/bin/env python3
"""Generate ranked candidate URLs for a fixed roster pilot from publisher sitemap shards."""
from argparse import ArgumentParser
import gzip
import hashlib
import json
from pathlib import Path
import re
from urllib.parse import urlsplit
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REVIEW = re.compile(r"/reviews/|/[^/]+/a\d+/[^/]+-table-of-contents/")
YEAR = re.compile(r"\b(?:19|20)\d{2}\b")
PRINT_YEAR = re.compile(r"(?:january|february|march|april|may|june|july|august|september|october|november|december) (\d{4})")

# Aliases are model families, deliberately retaining trim and year look-alikes for review.
# Year comes from published catalog identity, not the donor ID suffix.
MODELS = {
    "gt4_infi0003": (2003, r"infiniti g35"),
    "gt4_dodg0003": (2003, r"dodge (?:neon )?srt ?4"),
    "gt4_pont0005": (2004, r"pontiac gto"),
    "gt4_chry0002": (2004, r"chrysler crossfire"),
    "gt4_chev0004": (2003, r"(?:chevrolet|chevy) ssr"),
    "mcla_vp_frd_boss302_69": (1969, r"ford mustang boss 302"),
    "mcla_vp_buk_grandnational_87": (1987, r"buick (?:grand national|gnx)"),
    "mcla_vp_aud_r8_08": (2008, r"audi r8"),
    "mcla_vpd_aud_s5_08": (2008, r"audi s5"),
    "mcla_vp_aud_rs4_07": (2008, r"audi rs ?4"),
    "mcla_vpd_cad_xlrv_08": (2008, r"cadillac xlr(?: v)?"),
    "mcla_vpd_mbz_cl65amg_08": (2008, r"(?:mercedes(?: benz| amg)? )?cl65 amg"),
    "mcla_vpd_mit_eclipse_09": (2009, r"mitsubishi eclipse"),
    "mcla_vp_cry_300c_06": (2007, r"chrysler 300c"),
    "mcla_vp_vw_golf_07": (2008, r"(?:volkswagen|vw) (?:golf )?r32"),
    "mcla_vp_frd_gt_06": (2006, r"ford gt"),
    "gt4_ford0006": (2005, r"ford gt"),
    "gt4_ford0015": (2005, r"ford gt"),
    "mcla_vp_lam_gallardo_06": (2006, r"lamborghini gallardo"),
    "mcla_vp_pon_solstice_06": (2006, r"pontiac solstice"),
    "mcla_vp_nsn_350z_06": (2006, r"nissan 350z"),
    "mcla_vp_chv_cobalt_05": (2006, r"(?:chevrolet|chevy) cobalt"),
    "mcla_vp_am_vantage_07": (2007, r"aston martin (?:v8|v 8) vantage"),
    "mcla_vp_mit_evo_06": (2006, r"mitsubishi (?:lancer evolution|evo)"),
    "mcla_vpd_mit_evox_08": (2008, r"mitsubishi (?:lancer evolution|evo)"),
    "mcla_vp_mzd_rx8_06": (2006, r"mazda rx 8"),
}


def name(text):
    return " ".join(re.findall(r"[a-z0-9]+", text.casefold()))


def read_shard(path):
    with gzip.open(path) as data:
        for row in ElementTree.parse(data).getroot():
            url = row.findtext("{*}loc")
            if url:
                yield url, row.findtext("{*}lastmod")


def generate(shards):
    cars = {car["id"].split("/")[-1]: car for car in json.loads(
        (ROOT / "assets/cars/catalog.json").read_text()
    )["cars"]}
    seen = set()
    articles = {}
    contents = []
    raw_counts = {}
    for path in shards:
        raw_counts[path.name] = {"sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "urls": 0}
        for url, modified in read_shard(path):
            raw_counts[path.name]["urls"] += 1
            if url in seen:
                continue
            seen.add(url)
            route = urlsplit(url).path
            if not REVIEW.search(route):
                continue
            slug = name(route.rstrip("/").split("/")[-1])
            if "table of contents" in slug:
                match = PRINT_YEAR.search(slug)
                if match:
                    contents.append({"year": int(match[1]), "source": url})
            else:
                articles[url] = slug, modified, path.name
    candidates = []
    for code, (year, pattern) in MODELS.items():
        car = cars[code]
        alias = re.compile(rf"\b{pattern}\b")
        for url, (slug, modified, shard) in articles.items():
            model = alias.search(slug)
            if model is None:
                continue
            # A year attached to a different car in a comparison must not establish identity.
            prefix = slug[:model.start()].split()
            stated_year = int(prefix[-1]) if prefix and YEAR.fullmatch(prefix[-1]) else None
            if stated_year and abs(stated_year - year) > 2:
                status = "other_year"
            elif stated_year == year:
                status = "target_year_token"
            elif stated_year:
                status = "adjacent_year"
            else:
                status = "year_unknown"
            editorial = (
                "specialty_or_first_drive"
                if re.search(r"\b(specialty file|first drive|preview|concept|mtm|heffner|mallett)\b", slug)
                else "test_token" if re.search(r"\b(test|comparison)\b", slug)
                else "unknown"
            )
            candidates.append(dict(car_id=car["id"], car_name=car["name"], target_year=year,
                                   stated_year=stated_year, status=status, editorial=editorial,
                                   source=url, lastmod=modified, shard=shard))
    return dict(shards=raw_counts, unique_urls=len(seen), review_urls=len(articles),
                dated_print_contents=sorted(contents, key=lambda item: (item["year"], item["source"])),
                candidates=sorted(candidates, key=lambda row: (row["car_id"], row["source"])))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs="+", type=Path)
    parser.add_argument("--fleet", action="store_true", help="rank candidates across all catalog IDs")
    parser.add_argument("--pinned", action="store_true", help="require the trial's exact sitemap content")
    args = parser.parse_args()
    if args.pinned:
        reviewed = json.loads((HERE / "publisher_trial.json").read_text())["shards"]
        expected = sorted((shard["sha256"], shard["urls"]) for shard in reviewed.values())
        actual = sorted((hashlib.sha256(path.read_bytes()).hexdigest(),
                         sum(1 for _ in read_shard(path))) for path in args.shards)
        if actual != expected:
            parser.error("sitemap digests and row counts differ from the pinned trial")
    if args.fleet:
        from fleet_candidates import scan_fleet
        print(json.dumps(scan_fleet(args.shards), ensure_ascii=False, separators=(",", ":"), sort_keys=True))
    else:
        print(json.dumps(generate(args.shards), indent=2))
