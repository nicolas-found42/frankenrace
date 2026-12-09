# Km77 period measured road tests

The Spanish publication km77 supplies **nine measured endpoints for two European 2004 BMW road models**. Both catalog IDs were absent from the prior independent performance reference set. The publisher identified the five-door E87, original engine ratings and manual transmissions in its 2004 road reports. The exact specimen load, test road and full tire setup remain uncertain, so the accepted rows are same-road-model comparisons against the game's donor inputs. [120i road report](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120i/informacion/bmw-120i-acelera-mas-de-lo-que-parece) · [120d road report](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120d/informacion/bmw-120d-muy-bueno-en-prestaciones-y-consumo) · [Measurement table](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120d/mediciones-propias/detalle)

| GT4 vehicle | 80–120 km/h | From 4th | From 5th | From 6th | 120–0 km/h |
| --- | ---: | ---: | ---: | ---: | ---: |
| `gt4_bmw_0002`, 120i '04 | 7.3 s | 10.7 s | 14.0 s | 18.5 s | 53 m |
| `gt4_bmw_0006`, 120d '04 | 6.0 s | 6.9 s | 9.0 s | 13.2 s | — |

The 120i test specimen wore optional 205/55 R16 tires, versus factory standard 195/55 R16. Km77 reported 1.8% longer gearing from the optional fit and used RON 98 fuel. Its first measurements began after 1,920 km of break-in. Treat the published braking distance as conditional on that test equipment and protocol. The 120d discussion lists the standard and optional dimensions without identifying the tested set. The source omits a 120–0 result for the 120d. [120i test conditions and independent measured best-gear result](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120i/informacion/bmw-120i-acelera-mas-de-lo-que-parece) · [120d tire context](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120d/informacion/bmw-120d-muy-bueno-en-prestaciones-y-consumo)

## Measurement procedure

- The 80–120 km/h clock starts after the driver has applied full throttle. The tester uses the quickest suitable starting gear and any necessary shift.
- Recovery specifies the starting gear. Full throttle is applied before the 80 km/h clock begins. An upshift is allowed if the engine reaches its rev limit before 120 km/h.
- For 120–0 km/h, braking begins around 130–140 km/h and distance is counted from the 120 km/h crossing. Period data through 2006 used a Datron Correvit. The publisher lists 60–0 km/h measurements without identifying a corresponding brake-application point, so those values stay in the source receipt.

[Km77 measurement procedure](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/mediciones-propias) · [Recovery speed interval](https://www.km77.com/glosario/recuperacion)

The [BMW physics study](bmw-physics.md) compares primary driveline and engine inputs with the independent fixed-gear measurements and documents the adopted aerodynamic field.

## Archive scale and identity checks

The bounded discovery extracted 327 measured columns from 51 of 55 pages and deduplicated them to 109 publisher trim paths. Forty-seven appeared on their own detail page. Trim links, publisher variant-selector IDs, metric labels and units must agree for a column to qualify. The same measurement often appears in a column on an unrelated car's page, so repetitions share the same event ID. The accepted adapter checks both the exact source-owner column and the contemporaneous original road report identity. It then checks the independent European catalog qualification, gearbox count and published engine rating. Manufacturer specifications from `/datos` identify the trim. The measurements come from the explicitly labeled `Prestaciones` table under `mediciones-propias/detalle`. [European variant qualification](../registry/research.md) · [Source receipt](source-panel.json)

A deterministic make-and-family prefix comparison admits both eligible pairs and 15 of 16 ineligible or unresolved challenges. The exact source checks emit two qualified pairs and zero challenge pairs. This is a focused guard test on deliberately selected archive pairs. The two accepted items use previously reviewed binding evidence. The result does not estimate precision or recall across unseen vehicles. [Replay results](qualification.json)

The challenge set includes altered BMW 120i bodies and later revisions, gasoline versus diesel in the same family, a later Audi DSG test, a different Golf R32 generation, two Japanese RX-8 variants facing Spanish tests, and the Spanish Prius versus the Japanese GT4 trim. Ford Focus RS, Focus ST170 and Peugeot 206 RC are promising same-grade candidates across neighboring publication years. A date of publication supplies no definite model year for the actual test vehicle, so these candidates remain outside the accepted panel. The Nissan 350Z coupe detail page supplies interior measurements only. [350Z detail](https://www.km77.com/coches/nissan/350z/2003/coupe/mediciones-propias/detalle) · [Example RX-8 wrong-market test](https://www.km77.com/coches/mazda/rx-8/2003/estandar/estandar/rx-8-231-cv/mediciones-propias/detalle)

The German archives also have useful evidence. Auto Motor und Sport and Sport Auto index decades of original issue titles, with original results often in subscriber archives. ADAC opens period vehicle tests directly, but publishes manufacturer performance figures alongside measured ADAC values and uses separately defined protocols. Those publishers are outside this adapter's measurements. [Sport Auto issue index](https://www.auto-motor-und-sport.de/news/jahresinhaltsverzeichnisse-sport-auto-themen-autotests-motorsport/) · [AMS magazine archive access](https://www.auto-motor-und-sport.de/oldtimer/auto-motor-und-sport-archiv-alte-hefte-digital-durchsuchen/) · [Period ADAC 120d test](https://www.adac.de/rund-ums-fahrzeug/autokatalog/marken-modelle/bmw/1er-reihe/e87/998631/)

## Replay

Run these commands from the repository root. The first two use the checked-in source receipt offline. The optional source replay checks the archived HTML hashes and extracts both original owning columns with the same parser used in discovery.

```sh
python3 tools/vehicle_specs/road_tests/km77_archive.py --check
python3 tools/vehicle_specs/road_tests/km77_archive.py --qualification > /tmp/km77-qualification.json
cmp /tmp/km77-qualification.json evidence/vehicle-sources/km77/qualification.json
python3 -m unittest discover -s tools/vehicle_specs/road_tests -p test_km77_archive.py
uv run --no-project --with beautifulsoup4==4.15.0 python \
  tools/vehicle_specs/road_tests/km77_archive.py --check --check-sources
```

The optional crawler starts from [pinned seed routes](../../../tools/vehicle_specs/road_tests/km77_seeds.json). With the retained cache, `--extra 35` replays the bounded discovery; `--download` adds permitted public fetches after consulting the cached publisher robots file. Store the publisher's robots file as `km-robots.html` in the selected `--cache` directory. The default local directory is `.afk/research/eu-road-archive`. No HTML document is checked in.
