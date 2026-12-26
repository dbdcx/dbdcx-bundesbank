<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/banner-dark-theme.svg">
    <img src="logo/banner-light-theme.svg" alt="dbdcx" width="180">
  </picture>
</p>
<p align="center"><strong>Deutsche Bundesbank: Time Series</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The time series of the Deutsche Bundesbank: exchange
rates, interest rates, banks, public finances and the economy. [More](docs/bundesbank.md).

```sql
SELECT * FROM bundesbank_series('BBEX3', 'D.USD.EUR.BB.AC.000', last => 10) LIMIT 10
```

```sh
bazel build //:bundesbank   # bazel-bin/bundesbank.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
