# MEMCACHED-CLIENT(1)

## NAME

memcached-client - command line client for memcached servers

## SYNOPSIS

**memcached-client** [**-s** *SERVER*|**--server** *SERVER*]... *COMMAND* [*ARGS*]

**memcached-client** **get** *KEY*...

**memcached-client** **gets** *KEY*

**memcached-client** **set** *KEY* *VALUE* [**--expiration** *SECONDS*]

**memcached-client** **add** *KEY* *VALUE* [**--expiration** *SECONDS*]

**memcached-client** **replace** *KEY* *VALUE* [**--expiration** *SECONDS*]

**memcached-client** **cas** *KEY* *VALUE* *CAS_TOKEN* [**--expiration** *SECONDS*]

**memcached-client** **append** *KEY* *VALUE*

**memcached-client** **prepend** *KEY* *VALUE*

**memcached-client** **delete** *KEY*

**memcached-client** **increment** *KEY* *AMOUNT*

**memcached-client** **decrement** *KEY* *AMOUNT*

**memcached-client** **touch** *KEY* *SECONDS*

**memcached-client** **flush** [**-d** *SECONDS*|**--delay** *SECONDS*]

**memcached-client** **stats**

**memcached-client** **list** [**-l** *LIMIT*|**--limit** *LIMIT*] [**-v**|**--values**]

**memcached-client** **version**

## DESCRIPTION

**memcached-client** connects to one or more memcached servers and performs common cache operations from the command line.

The default server is **memcache://127.0.0.1:11211**. A different server may be selected with **--server**. Multiple **--server** options may be supplied.

Most operations use the Rust **memcache** crate. The **list** operation is a diagnostic exception: it uses raw ASCII protocol commands to query each configured server directly.

## GLOBAL OPTIONS

**-s**, **--server** *SERVER*
:   Memcached server URL. May be specified more than once. The default is **memcache://127.0.0.1:11211**.

**-h**, **--help**
:   Print help text.

**-V**, **--version**
:   Print program version.

## COMMANDS

**get** *KEY*...
:   Read one or more keys. With one key, prints the value if present. With multiple keys, prints tab-separated key and value rows for keys that exist.

**gets** *KEY*
:   Read a key with CAS metadata. Prints **value**, **flags**, and **cas** rows when the key exists.

**set** *KEY* *VALUE* [**--expiration** *SECONDS*]
:   Store a value, creating or replacing the key. Prints **STORED** on success.

**add** *KEY* *VALUE* [**--expiration** *SECONDS*]
:   Store a value only when the key does not already exist. Prints **STORED** on success.

**replace** *KEY* *VALUE* [**--expiration** *SECONDS*]
:   Replace a value only when the key already exists. Prints **STORED** on success.

**cas** *KEY* *VALUE* *CAS_TOKEN* [**--expiration** *SECONDS*]
:   Compare and swap a value using a CAS token obtained from **gets**. Prints **true** when the swap succeeds and **false** otherwise.

**append** *KEY* *VALUE*
:   Append bytes to an existing value. Prints **STORED** on success.

**prepend** *KEY* *VALUE*
:   Prepend bytes to an existing value. Prints **STORED** on success.

**delete** *KEY*
:   Delete a key. Prints **true** when the key was deleted and **false** when it did not exist.

**increment** *KEY* *AMOUNT*
:   Increase a numeric value by *AMOUNT*. Prints the resulting value.

**decrement** *KEY* *AMOUNT*
:   Decrease a numeric value by *AMOUNT*. Prints the resulting value.

**touch** *KEY* *SECONDS*
:   Update a key's expiration time. Prints **true** when the key was touched and **false** when it did not exist.

**flush** [**--delay** *SECONDS*]
:   Flush all keys immediately, or after *SECONDS* when **--delay** is supplied. Prints **OK** on success.

**stats**
:   Print server statistics. Output is grouped by server.

**list** [**--limit** *LIMIT*] [**--values**]
:   List keys discovered through memcached diagnostic commands. Output is grouped by server.

    By default, **list** prints these tab-separated columns:

        key    size_bytes    lifetime_seconds

    With **--values**, it prints:

        key    size_bytes    lifetime_seconds    value

    *size_bytes* is the stored value size reported by **stats cachedump**. *lifetime_seconds* is the remaining TTL calculated from the expiration timestamp reported by memcached. Non-expiring entries are shown as **never**.

**version**
:   Print server version information.

## LIST OPTIONS

**-l**, **--limit** *LIMIT*
:   Maximum keys to request from each slab. A value of **0** asks memcached for all cachedump entries. The default is **0**.

**-v**, **--values**
:   Include values in **list** output. Values are escaped for tabs, newlines, carriage returns, and backslashes.

## EXIT STATUS

**0**
:   The command completed successfully.

**non-zero**
:   The command failed, invalid arguments were supplied, or memcached returned an error.

## EXAMPLES

Store and read a value:

    memcached-client set greeting hello
    memcached-client get greeting

Use another server:

    memcached-client --server memcache://localhost:11211 version

Store a value with a 60 second expiration:

    memcached-client set session:123 active --expiration 60

Use counters:

    memcached-client set counter 10
    memcached-client increment counter 5
    memcached-client decrement counter 3

Use CAS:

    memcached-client gets greeting
    memcached-client cas greeting updated-value 42

List keys without values:

    memcached-client list

List keys with values:

    memcached-client list --values

List keys from multiple servers:

    memcached-client \
      --server memcache://cache-a.example.com:11211 \
      --server memcache://cache-b.example.com:11211 \
      list --limit 100

## NOTES

Memcached does not expose a reliable standard operation for listing all keys. The **list** command is best-effort and intended for diagnostics.

The **list** command currently supports TCP memcache URLs only. It does not support Unix sockets, UDP, or TLS URLs.

Keys may expire, be evicted, or change while **list** is running. If **--values** is used, values are fetched after key discovery, so value output may not match the exact state at discovery time.

Some memcached versions or deployments disable or restrict **stats cachedump**.

## SEE ALSO

memcached(1), memcached protocol documentation
