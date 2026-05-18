# memcached-client

A small Rust command line client for memcached.

The tool uses `clap` for command line parsing and the `memcache` crate for the standard memcached operations. It also includes a best-effort diagnostic `list` command that uses memcached's ASCII `stats items` and `stats cachedump` commands to inspect keys on each configured server.

## Build

```sh
cargo build --release
```

The compiled binary will be available at:

```sh
target/release/memcached-client
```

## Server URLs

By default, commands connect to:

```text
memcache://127.0.0.1:11211
```

Use `--server` or `-s` to override it:

```sh
memcached-client --server memcache://localhost:11211 version
```

`--server` may be passed more than once for commands that support multiple servers or clustered access:

```sh
memcached-client \
  --server memcache://cache-a.example.com:11211 \
  --server memcache://cache-b.example.com:11211 \
  stats
```

## Examples

Set and get a value:

```sh
memcached-client set greeting hello
memcached-client get greeting
```

Set a value with a 60 second expiration:

```sh
memcached-client set session:123 active --expiration 60
```

Read multiple keys:

```sh
memcached-client get greeting session:123
```

Append and prepend:

```sh
memcached-client append greeting _world
memcached-client prepend greeting say_
```

Counters:

```sh
memcached-client set counter 10
memcached-client increment counter 5
memcached-client decrement counter 3
```

Compare and swap:

```sh
memcached-client gets greeting
memcached-client cas greeting updated-value 42
```

The CAS token is the number printed by `gets` in the `cas` row.

Flush all keys:

```sh
memcached-client flush
memcached-client flush --delay 10
```

Show server metadata:

```sh
memcached-client version
memcached-client stats
```

## Listing Keys

The `list` command is diagnostic and best-effort. Memcached does not provide a reliable standard operation for listing every key.

```sh
memcached-client list
```

Default output includes key name, stored size, and remaining lifetime:

```text
[memcache://127.0.0.1:11211]
key	size_bytes	lifetime_seconds
alpha	3	116
beta	3	never
```

Pass `--values` or `-v` to include values:

```sh
memcached-client list --values
```

```text
[memcache://127.0.0.1:11211]
key	size_bytes	lifetime_seconds	value
alpha	3	116	one
beta	3	never	two
```

Limit the number of cachedump entries requested from each slab:

```sh
memcached-client list --limit 100
```

### List Command Caveats

- `list` currently supports TCP memcache URLs only.
- Results can be incomplete or stale while the server is active.
- Some memcached versions or configurations may disable or limit `stats cachedump`.
- Values are fetched with a second `get` after keys are discovered, so an entry may expire or change between discovery and value retrieval.
- `lifetime_seconds` is calculated from the expiration timestamp reported by memcached. Non-expiring entries are shown as `never`.

## Testing With Docker

Start a local memcached server:

```sh
docker run --rm --name memcached-client-test -p 11211:11211 memcached:1.6-alpine
```

In another terminal:

```sh
cargo run -- set alpha one --expiration 120
cargo run -- list --values
```

Stop the server with `Ctrl-C`, or if it was started detached:

```sh
docker stop memcached-client-test
```

## Manual

A Unix-style manual page document is available in:

```text
memcached-client.1.md
```

# License

(c) 2026 netea GmbH, Hannover, Germany

Released under the MIT license.

Build and tested with the help of AI tools.
