# dekopon-provider-time

A Dekopon provider. `dekopon-provider-time` runs a command and reports its wall time, fuel and peak memory.

It does nothing yet: the `time` command word has a help page and no features.

## Building and testing

With [provider-workflows](https://github.com/dekopon-agents/provider-workflows) cloned next to this repository:

```sh
../provider-workflows/build.sh                     # writes time-provider.wasm
DEKOPON_PROVIDER_COMPONENT=$PWD/time-provider.wasm cargo test --locked
```

Licensed under either of Apache-2.0 or MIT, at your option.
