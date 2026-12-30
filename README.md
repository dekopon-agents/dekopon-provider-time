# `time` for Dekopon

Lets a [Dekopon](https://github.com/dekopon-agents/dekopon) agent see what a command costs. `time` runs it
and reports how long it took, its fuel and its peak memory.

```console
$ time git clone --depth 1 OWNER/REPO r
real 1.84s  fuel 1.28G  peak 41.2 MiB
```

## Install

These steps add it to Dekopon's [starter](https://github.com/dekopon-agents/dekopon#try-it). Run them in the
directory `render.py` made. The broker and gateway need `dekopon:spawn@0.2.0`, available since
Dekopon 0.126.0.

1. Download the plugin and check it.

   ```sh
   cd providers
   base=https://github.com/dekopon-agents/dekopon-provider-time/releases/latest/download
   curl -fsSLO "$base/time-provider.wasm"
   curl -fsSLO "$base/time-provider.wasm.sha256"
   shasum -a 256 -c time-provider.wasm.sha256
   chmod 600 time-provider.wasm
   cd ..
   ```

2. In `broker.yaml`, add this under `providers:` alongside the probe

   ```yaml
     - providers/time-provider.wasm
   ```

   and this under the top-level `capabilities:`, with its indentation.

   ```yaml
     time:
       constraints: {timeoutMs: 30000}
       capabilities:
         time.run: {}
   ```

3. Add this to `policies.cedar`. It lets `alice` use the command through the agent `starter`. It adds
   nothing to what `alice` may run: the command inside still needs its own grant.

   ```cedar
   @id("starter-time")
   permit(principal == Dekopon::Principal::"alice",
          action == Dekopon::Action::"time.run",
          resource == Dekopon::Provider::"time")
   when { context has via && context.via == "dekopon-gatewayd"
        && context has agent && context.agent == "starter" };
   ```

4. In `catalog.yaml`, replace “You can run one command” in `instructions` with
   “You can run this command directly or time it with `time` (see `time --help`)”.

5. Check the files.

   ```sh
   dekopon-brokerd check broker.yaml
   ```

   Start the broker and the gateway as the starter shows, then ask.

   ```sh
   dekopon-gatewayd fauxlack post --from alice --in dalice 'How long does `probe upper --text hello` take?'
   ```

For the starter, keep both Wasm paths under `providers:`. On a broker already using `providerSet`,
[add `ghcr.io/dekopon-agents/provider-time` to that set by digest](https://dekopon-agents.github.io/providers/ship/#install).

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you choose.

Report a security hole
[privately, in the main repository](https://github.com/dekopon-agents/dekopon/security/advisories/new),
not in a public issue.
