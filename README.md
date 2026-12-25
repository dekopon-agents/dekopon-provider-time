# dekopon-provider-time

A Dekopon provider. `dekopon-provider-time` runs a command and reports its wall time, fuel and peak memory.

```console
$ time git clone --depth 1 OWNER/REPO r
real 1.84s  fuel 1.28G  peak 41.2 MiB
```

The command's stdin, output and exit status are what they are without `time`. The line goes to stderr
after the command ends, also when it fails.

- Several arguments are one command, each passed on exactly as given. One quoted argument is a
  script: `time 'fs cat big.json | head'` times the whole pipe.
- Fuel and peak memory cover plugin calls. Shell built-ins such as `echo` show none.
- The command runs in a child shell without the caller's variables, functions or `> NAME` files, and
  its warnings come out on stdout.
- When the reader of its output leaves early, as in `time COMMAND | head`, `time` exits 141.

The one capability, `time.run`, needs a broker and gateway that serve `dekopon:spawn@0.2.0`, which
Dekopon does since 0.126.0. It has no effect of its own: what the command may do is decided by the
command's own grants.

## Building and testing

With [provider-workflows](https://github.com/dekopon-agents/provider-workflows) cloned next to this repository:

```sh
../provider-workflows/build.sh                     # writes time-provider.wasm
DEKOPON_PROVIDER_COMPONENT=$PWD/time-provider.wasm cargo test --locked
```

Licensed under either of Apache-2.0 or MIT, at your option.
