# bundesbank

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The time series of the Deutsche Bundesbank: exchange
rates, interest rates, banks, public finances and the economy.

| Function | |
| --- | --- |
| [`bundesbank_series`](#bundesbank_series) | The values of time series |
| [`bundesbank_dataflows`](#bundesbank_dataflows) | The dataflows, which group the time series |

An argument that is left out or NULL has its default. `end` is a word of SQL and needs quotes: `"end" => …`.

A value that does not have the type of its column is NULL.

## Access

The host has to grant the functions the origin `https://api.statistiken.bundesbank.de`. The source allows requests
from other origins (CORS), so browsers can read it, and needs no key.

## Functions

### bundesbank_series

`bundesbank_series(flow, key, start => …, "end" => …, last => …)`: The values of time series.

```sql
SELECT * FROM bundesbank_series('BBEX3', 'D.USD.EUR.BB.AC.000', last => 10) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `flow` | varchar | required | the dataflow (from bundesbank_dataflows), e.g. BBEX3 |
| `key` | varchar | required | the key of the series without the dataflow, e.g. D.USD.EUR.BB.AC.000. `D.USD+GBP.EUR.BB.AC.000` has two series, and an empty part has all values: `D..EUR.BB.AC.000` |
| `start` | varchar |  | first period, in the format of the series: 2026-07-01 for daily series, 2026-07 for monthly, 2026-Q3 for quarterly and 2026 for yearly ones |
| `end` | varchar |  | last period, in the same format |
| `last` | bigint |  | only this many values of each series, the last ones |

| Column | Type | |
| --- | --- | --- |
| `series` | varchar | The dataflow and the key of the series. |
| `title` | varchar | Title of the series, in German. |
| `period` | varchar | The period, e.g. 2026-07-01, 2026-07 or 2026-Q3. |
| `value` | double | The value, in the unit times 10 to the power of the multiplier. |
| `unit` | varchar | Unit, e.g. USD. |
| `unit_multiplier` | bigint | Power of ten of the unit, e.g. 6 for millions. |
| `change` | double | Change from the period before, percent. |
| `comment` | varchar | Comment on the series, in German. |
| `source` | varchar | Source of the series, in German. |

### bundesbank_dataflows

`bundesbank_dataflows()`: The dataflows, which group the time series.

```sql
SELECT * FROM bundesbank_dataflows() LIMIT 10
```

| Column | Type | |
| --- | --- | --- |
| `flow` | varchar | Id of the dataflow, e.g. BBEX3. |
| `name` | varchar | Name in English. |
| `name_german` | varchar | Name in German. |
| `structure` | varchar | Id of the data structure, which defines the parts of the keys. |

## How it reads

Planning sends no requests: the columns are part of the extension, and wrong arguments fail there.

`bundesbank_series` reads the answer while it arrives, so a `LIMIT` ends the download early. `bundesbank_dataflows`
reads one answer of XML.

Requests are sent up to 3 times if they fail or the server answers 500, 502, 503 or 504. Events for the log of the host are
`read`, with the `rows`, and `retry`, with the `url` and the `status`.

## Build and test

`bazel build //:bundesbank` builds `bazel-bin/bundesbank.wasm`. `bazel test //...` runs the tests, rustfmt and clippy:

- `unit_test` tests the parts of the reader.
- `read_test` runs the compiled extension with `dbdcx-driver`, which answers its requests with short excerpts of real answers
  in `tests/`.
- `hyper_test_chromium` installs the extension in Hyper and plans the functions there. It sends no requests.

### How this repository uses the SDK

The SDK is the Bazel module `dbdcx`, pinned to a commit in `MODULE.bazel`. It brings the rule `dbdcx_rust`, the crate
`dbdcx` with its Arrow crates, the test hosts and the lint tests. Bazel reads some things only from the root module, so
this repository repeats them and has to update them with the pin:

- the Rust toolchain (`MODULE.bazel`)
- `.bazelversion`, and the flags of `.bazelrc`, e.g. for the isolated crates of the SDK
- the SDK workflow commit in `.github/workflows/build.yml` and `.github/workflows/release.yml`

To change the SDK and the extension together, point Bazel to a local checkout in `.bazelrc.user`, which git ignores:

```
common --override_module=dbdcx=/absolute/path/to/dbdc-extension-sdk
```

Afterwards push the SDK, update `commit` in `MODULE.bazel` and in both workflows, and test without the override.

## License

The data:

| Source | License | Attribution |
| --- | --- | --- |
| [Bundesbank](https://www.bundesbank.de/en/statistics/time-series-databases) | Not checked: see the terms of use of the Bundesbank | Source: Deutsche Bundesbank |
