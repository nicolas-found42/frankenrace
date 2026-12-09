# Transport Canada vehicle specification matching

The Canadian Vehicle Specifications archive provides nine exact numerical corroborations across seven roster cars. They agree with existing native geometry. This pass found **zero market-qualified additions**. The accepted input file is empty. Catalog and game dimensions alone do not establish that a Canadian-market axle, body, or option package applies to another market.

## Source and measurement definitions

Transport Canada compiles CVS annually, and CARSP distributes the legacy years with the current utility. The archive contains 37,497 nonblank vehicle-year rows over 57 annual files from 1971 through 2027. These are annual records, and some specifications are carried over across repeated years. The adapter uses the annual filename as the model-year scope. It preserves `MYR` separately as the earlier compilation-year code where the archive carries one. It selects CSV over DBF where both are present, otherwise using the named fields in the DBF header. [CARSP release](https://carsp.ca/en/news-and-resources/safety-sources/canadian-vehicle-specifications/) · [Transport Canada catalog](https://open.canada.ca/data/en/dataset/913f8940-036a-45f2-a5f2-19bde76c1252) · [Transport Canada guide, sections 3 and 4](https://open.canada.ca/data/dataset/913f8940-036a-45f2-a5f2-19bde76c1252/resource/15dd7a58-f8c1-4ff0-84bf-200198ea17fb/download/guide_to_the_canadian_vehicle_specifications_databaseen.pdf)

| CVS field | Definition and handling |
| --- | --- |
| `OL` | Overall length in centimetres. Uses the front and rear body extremes with exceptions for optional attachments, some pickup rear bumpers, and some externally mounted spare tires. |
| `OW` | Overall width in centimetres, measured at the widest body point including flares and excluding mirrors. |
| `OH` | Overall height in centimetres. Excludes optional roof equipment and antennas. Kept in the projection. |
| `WB` | Wheelbase in centimetres, from front to rear wheel centers. |
| `TWF`, `TWR` | Front and rear track in centimetres, measured between the wheel centers at the corresponding axle. Blank values and `N/A` are unavailable. |
| `CW` | Curb weight in kilograms, including fuel at nominal tank capacity and the stated equipment convention. Occupants and cargo are excluded. The archive may group options if separations fall below its 50 kg convention, and the field can draw on manufacturer data or other suppliers. The projected numbers are for triage. |

The independent format check compared 108,968 numeric cells in the archive’s separate fixed-width TXT representation with CSV or DBF records identified by unique make/model within the same year. Every comparable cell agreed. This included 21,041 overall lengths, 20,944 widths, 21,145 wheelbases and 12,567 rear tracks. That test checks offsets and units across two representations of the same archive. It does not provide independent vehicle measurements. [Format check](layout-crosscheck.json)

## Fleet benchmark

The pinned study benchmark covers 1,262 roster entries. The 40 archive years referenced by eligible roster dates contain 21,773 CVS rows. The checked-in projection distills 540 relevant candidates and loose controls. It keeps the annual member filename and ordinal, original numeric field, manufacturer and model, unit conventions, per-member hash, and the aggregate archive hash. The compact projection can be replayed offline. The [benchmark](benchmark.json) records the catalog and profile inputs that produced the study counts below.

The exact-name path preserves commercial grade, requires make and year, and checks documented body, door count, drivetrain and engine descriptors. Manufacturer is taken from an explicit game title or a unique manufacturer in an existing sourced profile. Ambiguous manufacturers and missing years abstain. A single matching commercial label can still omit body or engine specifics. The invariant path considers every plausible same-model or explicitly known body/grade candidate rather than selecting the nearest measurement. Any missing or disagreeing value prevents that dimension from qualifying by unanimity. Measurements are checked against independent native inputs and already cited geometry, with tolerances of 15 mm for length and 12 mm each for width and wheelbase. Both independent sources must agree where both provide the field. The loose comparison takes the first same-make, same-year row sharing the first model token and is used only as a baseline.

| Comparison mode | Candidates inspected | Geometry testable | Pass | Conflict |
| --- | ---: | ---: | ---: | ---: |
| Loose family selection | 188 | 182 | 65 | 117 |
| Unique exact commercial label | 42 | 36 | 25 | 11 |
| Candidate-set dimensional invariance | 66 | 55 | 37 | 18 |

These are observed geometry control results, not an estimate of identity precision. The title comparisons do not use individual-car allowlists. Deterministic fixtures check coupe versus roadster, different door counts, differing engine displacement, incomplete dimensional controls, and conflicts between independent inputs. [Full candidate and residual traces](traces.json) · [Benchmark counts and input hashes](benchmark.json)

## Transfer decision

The 37 invariant passes are usable leads for OEM corroboration. Nine exact length, width, or wheelbase values across seven GT4 cars have no authored publication for the same field, but reproduce existing native values exactly. They are retained as independent quantity evidence in `corroborated.json`. Shared dimensions alone cannot establish that a Canadian variant is the roster car or that an unmeasured track transfers across markets. `accepted.json` therefore remains empty. All cases with invariant dimensional agreement and a numeric CVS rear track already have a corresponding native or sourced rear track. No qualifying missing rear track was found.

A new field requires independently established Canadian specification or independent evidence confirming that the relevant exact field is shared across markets. Vehicle identity and field scope determine that judgment. A same-size candidate, a carry-over year, and a curb-weight range each provide leads rather than authority for a runtime override. Canadian-market body geometry can also differ where trim packages add fender flares or bumper equipment. [Corroborated geometry and per-field row references](corroborated.json) · [Accepted fields](accepted.json)

## Reproduce

These commands use only the Python standard library and the checked-in numeric projection. They issue no network requests.

    python3 tools/vehicle_specs/canada/adapter.py --output /tmp/frankenrace-canada-replay
    python3 tools/vehicle_specs/canada/validate.py

For a fresh projection, provide the downloaded distribution ZIP to `adapter.py --archive PATH`. The script requires the compact projection to reproduce all candidate decisions from the full archive before writing the evidence. `validate.py --archive PATH` adds the independent format check against the second archive encoding. Source members are never copied into the evidence directory. [Numeric projection](projection.json)
