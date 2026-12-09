# Gran Turismo race-modification chassis data

The original Gran Turismo US Rev 1 executable identifies **159 of 161** Frankenrace body-only catalog IDs through a native race-modification setup. Every observed setup that selects one of those 159 bodies agrees on mass, nominal chassis width, front track and rear track. Those four game-native values are now available in the donor profile. The 178 directly registered GT1 profiles also gain front track from their exact SPEC records. The two unresolved IDs, `a-odn` and `c-67n`, retain their render wheelbase.

## Retail identity and controlled replay

The owned US Rev 1 disc uses boot serial `SCUS_941.94` and has SHA-256 `e1ba7def96b7f213637fa82658b53c34a3a5f6c54df7d7e5ab9c3f53a2d41f03`. The verifier re-reads the original ISO entries and checks `CAR.DAT`, `CARINF.DAT`, `SYSTEM.DAT`, and both packed and unpacked `GTMAIN.EXE` and `GTMENU.EXE` against the pinned digests. Retail images with the same serial can have different code. The independently reconstructed US source was built against a different disc hash and served as a reading lead. The executable assertions and reported native outputs use the exact disc identified above. [Pinned replay receipt](gt1-race-body-check.json) · [Reconstruction and regional build identities](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/docs/build-identities.md)

The verifier runs original MIPS instructions at `GTMAIN 0x8001e6d4` for body selection and `0x8006bab4` for the 386-byte active SPEC constructor, including their lookup and part application callees. It preloads the decoded original CARINF and SYSTEM tables and supplies their usual runtime addresses without running the CD loader, render loop or race. The experiment covers all **803 shipped EQUIP records** across thirteen tables, including 80 with a selected RACING part. It also tests the **158** paid RACING installations starting from each original default EQUIP record. All **961** body ordinals match the extractor. All selected RACING recipes match the native chassis values. [Verifier](../../tools/carmodels/check_gt1_race_bodies.py) · [Body selection source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_spec_load.c) · [Active SPEC source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/build_car_spec_from_parts.c)

## Exact configuration join

The low 12 bits of the EQUIP word at `+0x00` identify a one-based SPEC record. The high bits are paint. The resolver looks up the exact five-byte SPEC code in `SYSTEM.DAT`, and only when the fitted RACING word at EQUIP `+0x22` is nonzero does it substitute `r` in the fifth byte and retry the original archive lookup. If the second code is absent it keeps the base archive. The active SPEC and fitted part remain separate inputs. A generic name matcher or unconditional trim of the suffix omits both the fitted part and the fallback behavior. [Native database lookup source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_db_lookup.c)

The chassis constructor takes the base SPEC mass at `+0x5a` and applies `floor(base kg × RACING[0x07] / 100)`. The three RACING halfwords at `+0x00`, `+0x02` and `+0x04` set front track, rear track and width respectively. The physics reset uses width in millimetres and converts each track halfword to a half-track in metres. The width is the original chassis input. It has no independent mirror-span measurement. Frankenrace reads it as nominal body width and an authored `width_with_mirrors_m`, where present, still supplies the visual span. The class, donor, bulk, and published overlay order determines effective values. There are no authored or bulk chassis overlaps among these 159 IDs today. Independent physical profiles retain priority. [Part command source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_db_lookup.c) · [Chassis physics source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_physics_reset.c)

The examined US shop path stores Racing Modification at `GTMENU 0x80014cfc` and zeroes the previous Lightweight slot at `0x80014d0c`. All 80 preconfigured RACING records also have the Lightweight slot clear. A deliberately stacked original Viper replay with the actual stage-3 part gives 767 kg, while the permitted Racing Modification gives 984 kg. The 16 sampled race-body weights independently agree with contemporaneous gameplay display values to the integer pound. These include 2,169 lb for the modified Viper GTS, 2,189 lb for the Celica and 1,785 lb for the Integra. [Installation source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMENU/part_install.c) · [Contemporary North American gameplay weight table](https://gamefaqs.gamespot.com/ps/197468-gran-turismo/faqs/3920)

| Actual archive | Native equipment control | Mass | Nominal width | Front / rear track |
|---|---|---:|---:|---:|
| `dvpgr` Viper GTS | Section 05 row 15, SPEC `dvpgn`, RACING part 163 | 984 kg | 1.923 m | 1.574 / 1.599 m |
| `tceer` Celica GT-FOUR | Section 12 row 2, active SPEC `tceen`, part 6 owned by `tcegn` | 993 kg | 1.750 m | 1.570 / 1.540 m |
| `n-00r` Nismo 400R | SPEC `n-00n` and RACING part 64 | 1,116 kg | 1.830 m | 1.500 / 1.510 m |
| `hinsr` Integra GS-R | SPEC `hinsn` and RACING part 100 | 810 kg | 1.695 m | 1.475 / 1.465 m |

The Viper `dvpgr` model bytes match the standalone `d-pgr` Viper GTS-R but the original resolver selects `dvpgr` from the 984 kg Viper GTS recipe. The standalone factory race car weighs 1,249 kg in the game. The Celica demonstrates that the fitted part can belong to a different SPEC. Its exact mass uses the active 1,380 kg car while taking the selected part's 72% setting. The 400R and Integra retain factory-identical tread and width in the game even though Racing Modification changes mass. The 400R's 1.830 m width and 1.500/1.510 m tracks also match Nismo's published road 400R dimensions. Matching rim appearance or body geometry does not identify the installed equipment. [Nismo original 400R specifications](https://www.nismo.co.jp/en/products/complete/400R/spec2.html)

The two unresolved graphics have no selected SPEC/EQUIP recipe in this census. `c-67n` shares model and texture bytes with the exact Corvette `cc67n`, while `a-odn` closely resembles `arodn` and differs in wheel anchor bytes. Both retain their own validated archive wheelbase and receive no configured mass or width. Twenty-three admitted IDs already show more than one torque-curve-changing parts tuple in the shipped or shop cohort. The chassis values remain independent of the in-game powertrain recipe. Frankenrace records the selected stock-plus-RACING equipment or sole shipped preset in a separate powertrain receipt. Rolling radius still uses the existing fallback. [Powertrain evidence](gt1-race-powertrains.md)

## Wheelbase and length method comparison

The replay exposes the exact mechanical wheelbase at active SPEC `+0x10`. It is invariant across the matched recipes. Compared with each race body's render wheel-center spacing, the mean absolute difference was **11.38 mm** and the largest was **213.64 mm**. Production grade geometry gives three held-out controls on the parent model families. These are factory road references and do not specify the fictional GT1 modification.

| Factory parent and race ID | OEM wheelbase | Native active wheelbase | Race render wheelbase | Source |
|---|---:|---:|---:|---|
| Chevrolet C4 Corvette coupe ’96, `ccrcr` | 2,444 mm | 2,657 mm | 2,443.36 mm | [GM Heritage C4 factory dimensions](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Corvette.pdf#page=144) |
| Nismo 400R, `n-00r` | 2,720 mm | 2,720 mm | 2,748.78 mm | [Nismo complete car specification](https://www.nismo.co.jp/en/products/complete/400R/spec2.html) |
| Toyota E-ST205 GT-FOUR ’95, `tceer` | 2,535 mm | 2,535 mm | 2,530.03 mm | [Toyota exact 1,380 kg Japanese grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-CELICA/199508/1002175/) |

Unweighted mean absolute wheelbase error on the three families is **71.000 mm** for the native mechanical method and **11.464 mm** for the render method. Native exactly agrees with the Nismo and Toyota, while the C4 conflict also appears on `ccrvr`, another ID in the same family. The C4 therefore counts once. This cohort keeps render wheelbase. Native mechanical wheelbase remains in the comparison receipt.

Every matched race body has the same 2,260 mm front and 2,260 mm rear collision extents at active SPEC `+0x08` and `+0x0a`. Their sum of 4,520 mm cannot represent the body lengths. The base SPEC showroom length at `+0x194` lies outside the 386-byte active physics copy and belongs to the road parent. Its average difference from the race mesh length is 18.13 mm. The race-body mesh length remains the length input.

## Reproduce

The [stock extractor](../../tools/carmodels/extract_gt_stock.py) uses the sibling `carmodels` native CARINF and SYSTEM archive files through [the GT1 chassis reader](../../tools/carmodels/gt1_race_body.py). It requires neither the disc nor Unicorn for regeneration. The independent replay requires the pinned owned disc and the external [PSLZ unpacker source](https://github.com/LorenzoAlfaro/GTStaticRecomp/blob/e5d5d9417a272d9acb8dc34738008d5571aae6d8/tools/extract.py), which the verifier checks by hash before importing. Git contains the tools and derived numerical receipt. The disc and original game executables stay local.

The original replay now checks the **161 retained render wheelbases** directly from the two original wheel headers per body. It validates the sibling payloads against the **322 original archive entries** before comparing the wheelbases. The replay digest covers the 178 direct SPEC front tracks, the admitted race-body chassis fields, and the 161 render wheelbases. A separate scoped catalog digest covers their ID/code inputs and the render lengths used in the longitudinal comparison. Body-overhang splits and powertrain fields have separate evidence. The portable receipt test checks these projections on every run of the existing carmodels CI tests.

The normal `vehicle_inputs` example confirmed the effective mass, width, both tracks and render wheelbase against the donor row for every one of the 159 admitted IDs.

```bash
python3 -O tools/carmodels/extract_gt_stock.py --output /tmp/frankenrace-gt-stock.json
cmp /tmp/frankenrace-gt-stock.json assets/gt_stock.json
python3 -O -m unittest discover -s tools/carmodels
uv run --no-project --with 'unicorn==2.1.4' python3 -O \
  tools/carmodels/check_gt1_race_bodies.py \
  --disc "$GT1_US_REV1_DISC" --unpacker "$GT1_PSLZ_UNPACKER" \
  > /tmp/frankenrace-gt1-race-body-check.json
cmp /tmp/frankenrace-gt1-race-body-check.json evidence/vehicle-sources/gt1-race-body-check.json
```
