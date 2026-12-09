# Dutch registration and passenger type approval

The Dutch RDW type-approval register corroborated existing dimensions for eight catalog identities. It supplied **zero additional runtime fields** in this pilot. Two exact type approvals disagreed with more specific factory wheelbases by 1–2 mm. Other fields described equipment ranges, less precise registrations, or operating mass under a different load convention.

## Bounded source and comparison

The December 9, 2026 snapshot queried first registrations from 1995 through 2007 for six commercial families across BMW, Ford, Honda, Mazda and Nissan. The same family patterns applied to all 1,262 catalog names found 39 leads, including rally, tuned and North American models. The six-family snapshot contains 2,826 grouped records representing 33,730 registrations. Of those, 32,275 shared a complete approval, variant and version key before configuration or date checks. The aggregate queries omit plates and VINs. [RDW registration dataset](https://opendata.rdw.nl/Voertuigen/Open-Data-RDW-Gekentekende_voertuigen/m9d7-ebf2/about_data), [RDW TGK Basis Uitvoering](https://opendata.rdw.nl/Typegoedkeuring/Open-Data-RDW-TGK-Basis-Uitvoering/byxc-wwua), [exact query URLs and hashes](queries.json).

The probe compares the registration-weighted family mode, the mode among registrations sharing an eligible complete key, and the actual approval dimensions. M1 approval rows must match the full type approval number including the extension, variant and version, with a revision start by the end of the catalog model year. Registration groups connect via typegoedkeuringsnummer, variant and uitvoering. A registration hit alone cannot date an individual configuration. An approval point requires the same positive lower and upper value on every eligible row. [Comparison and receipts](comparison.json), [original Swiss approval controls](../registry/research.md).

| Method | Available from 15 reference fields | Mean absolute difference | Same 10 fields across all methods |
| --- | ---: | ---: | ---: |
| Family registration mode | 15 | 19.00 mm | 19.60 mm |
| Exact-key registration mode | 11 | 2.18 mm | 2.00 mm |
| Exact type-approval point | 13 | 0.15 mm | 0.20 mm |

The reference is the existing authored and bulk geometry for five controls. The identity gates use market and configuration codes without filtering on scored dimensions. Several references originate in European or Swiss approvals and can share underlying homologation evidence with RDW. The table measures reference agreement on the exact-code controls. The other roster IDs lack an equivalent crosswalk in this test.

## Controls and abstentions

- **Nissan 350Z Z33 European 2003.** Swiss ASTRA 1NA259 identifies A/A01 and extensions 00–03. Dutch e1*2001/116*0235*00 A/A01 publishes 4310 / 1815 / 2650 mm. No registration in the pilot carried that exact key. A later A/A02 measures 4315 mm, and the sole complete 350Z registration key belonged to later B/B02.
- **Ford Focus RS Mk1.** ASTRA 1FH263 (DBY, HMDA, three-door retail body) links to e11*2001/116*0194*00 HMDA1/5TDHMX. Forty-three linked registrations yield 418 cm length and 262 cm wheelbase where present. TGK publishes 4182 and 2615 mm. The TGK width bounds 1762–1998 mm span the separately established body and with-mirrors widths. The family registration mode misses the RS body width by 78 mm. [Ford Focus RS factory supplement](https://cms.dextermedia.de/dcmpro/documents/07031196937/Focus-RS-Modell-1999-Erganzung-12-2002.pdf#page=12).
- **Ford Focus ST170.** ASTRA 1FH231 and 1FH232 identify the ALDA engine and two hatchback bodies, matched to e13*98/14*0082 ALDA1/5SHGMJ and e13*98/14*0081 ALDA1/5SHGMM. Approval rows include a 4174–4292 mm length range and different running-order mass ranges by body. Both yield 1702 mm width and 2615 mm wheelbase. The Focus WRC, FR200 and North American SVT are family-name leads.
- **BMW E46 M3.** ASTRA 1BA997 identifies the BL91 coupe. BR91, including ASTRA 1BB122, is excluded. ASTRA 1BB228 identifies CSL BL95 under the same EC approval family. Standard BL91 registration pairs are 1470/1570 kg and CSL BL95 pairs 1360/1460 kg in Dutch empty/running order. Both TGK wheelbases read 2731 mm. The CSL factory profile uses 2729 mm, which retains priority. [BMW M3 CSL factory press kit](https://www.press.bmwgroup.com/usa/article/attachment/T0022168EN_US/41493/AG030228_M3_CSL_Press_Kit_GB_finalversion.pdf).
- **Extended EC-code check.** The probe reads the German ASTRA revision for every other European family qualified by the Swiss pilot. Exact edition codes resolve BMW 120i, 120d and M5. All point geometry already exists. M5 TGK wheelbase is 2888 mm versus the existing OEM 2889 mm. Mercedes CL 600 and CLK 55 AMG lack complete comparable variant/version constraints. Honda S2000 and Mazda RX-8 both have zero full-key TGK joins in the registration sample. Legacy, one-off and imported registrations can lack an EC key.
- **Load conventions.** For M/N vehicles RDW running-order mass includes a 75 kg driver, at least 90% fuel, standard equipment and fluids. Dutch empty mass subtracts 100 kg from running-order mass. The Focus RS registration pair of 1255/1355 kg illustrates the difference. Removing the defined 75 kg driver yields 1280 kg in the same fuel/equipment state. A vehicle's factory curb convention still needs independent evidence. [RDW APK definitions](https://apk-handboek.rdw.nl/overige-regelgeving/algemene-bepalingen-keuringseisen/begrippen), [RDW registration data dictionary](https://www.rdw.nl/-/media/rdwnl/documenten/informatieverstrekking/3-e-1891c--beschrijving-dataset-gekentekende-voertuigen-v54.pdf).
- **Units and other fields.** Registration reports rounded centimetres when geometry is present. Linked originals confirm TGK dimension endpoints in millimetres. Both sources use kilograms. Absent or zero dimensions are ignored. No road-load coefficients were populated in the TGK projection queried from the registration sample.

## FIA historical controls

The historical FIA index presented 3,397 links with homologation IDs, dates, model labels and competition groups across ten results per page. The index does not expose per-variant geometry or drivetrain data. The current approvals and extension list gives form and amendment identifiers with affected sections and omits the actual values. The FIA distributes historic forms as consultative copies. The roster already has 12 authored entries citing the historic database. This pilot inspected known exact and negative cases using the original index and selected forms. [FIA historical cars](https://historicdb.fia.com/cars/list), [FIA historic homologation index](https://historicdb.fia.com/regulations/homologation-list), [FIA current homologation portal](https://api.fia.com/homologations).

- Peugeot 205 Turbo 16 road and Evolution 2 race cars share B-262. Their geometry comes from separate pages in the base form and Ev. 2 extension. The approval number alone would merge road and race. [Road form](https://historicdb.fia.com/sites/default/files/car_attachment/1611151201/homologation_form_number_262_group_b.pdf#page=2), [Ev. 2 extension](https://historicdb.fia.com/sites/default/files/car_attachment/1611151201/homologation_form_number_262_group_b.pdf#page=59).
- A-5583 Xsara geometry needs the exact kit variant. A-5604 Peugeot 206 competition dimensions require the world-rally extension. [Xsara form](https://historicdb.fia.com/sites/default/files/car_attachment/1601044801/homologation_form_number_5583_group_a.pdf#page=70), [206 WR extension](https://historicdb.fia.com/sites/default/files/car_attachment/1766070001/a5604-99_206gt-to_18-24vo.pdf#page=25).
- Panoz GT1-4 lists approved competition ratios that differ from GT4's original generated ratios. The existing physical overlay uses the approved competition configuration. Event-specific setup and gear choice require separate evidence. [Panoz FIA form](https://historicdb.fia.com/sites/default/files/car_attachment/1601073601/homologation_form_number_4_group_g.pdf#page=6), [GT4 gearbox comparison](../gt4-generated-gears.md).

## Reproduction

Use the pinned original cache or pass --fetch to try the exact public URLs. RDW and ASTRA publish mutable snapshots. A digest mismatch stops pinned replay. The compact comparison and tests remain usable offline. Tests cover positive matches, scope negatives, unit conversion and abstentions.

```sh
python3 -B -m unittest discover -s tools/vehicle_specs/rdw -v
python3 -BO tools/vehicle_specs/rdw/compare.py \
  --cache .afk/research/rdw-type-approval/cache > /tmp/rdw-comparison.json
cmp /tmp/rdw-comparison.json evidence/vehicle-sources/rdw/comparison.json
```

An import requires an independent exact EC version crosswalk for a presently missing field and a verified unit and field definition. Commercial labels and EC approval families alone are inadequate keys.
