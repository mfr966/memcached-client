// memcached-client: Copyright (c) 2026 fromme@netea.de
// SPDX-License-Identifier: MIT

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

const DEFAULT_SERVER: &str = "memcache://127.0.0.1:11211";

#[derive(Debug, Parser)]
#[command(
    name = "memcached-client",
    version,
    about = "A small memcached command line client"
)]
struct Cli {
    /// Memcached server URL. May be passed more than once for a cluster.
    #[arg(short, long, global = true, default_value = DEFAULT_SERVER)]
    server: Vec<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Get one or more values.
    Get {
        /// Key to read. Pass multiple keys to batch with gets.
        keys: Vec<String>,
    },
    /// Get a value together with its flags and CAS token.
    Gets {
        /// Key to read with CAS metadata.
        key: String,
    },
    /// Set a value, creating or replacing the key.
    Set {
        key: String,
        value: String,
        /// Expiration in seconds. 0 means never expire.
        #[arg(short, long, default_value_t = 0)]
        expiration: u32,
    },
    /// Add a value only when the key does not already exist.
    Add {
        key: String,
        value: String,
        /// Expiration in seconds. 0 means never expire.
        #[arg(short, long, default_value_t = 0)]
        expiration: u32,
    },
    /// Replace a value only when the key already exists.
    Replace {
        key: String,
        value: String,
        /// Expiration in seconds. 0 means never expire.
        #[arg(short, long, default_value_t = 0)]
        expiration: u32,
    },
    /// Compare-and-swap a value using a CAS token from gets.
    Cas {
        key: String,
        value: String,
        /// CAS token returned by the gets command.
        cas_token: u64,
        /// Expiration in seconds. 0 means never expire.
        #[arg(short, long, default_value_t = 0)]
        expiration: u32,
    },
    /// Append bytes to an existing value.
    Append { key: String, value: String },
    /// Prepend bytes to an existing value.
    Prepend { key: String, value: String },
    /// Delete a key.
    Delete { key: String },
    /// Increment a numeric value.
    Increment { key: String, amount: u64 },
    /// Decrement a numeric value.
    Decrement { key: String, amount: u64 },
    /// Update a key's expiration.
    Touch {
        key: String,
        /// Expiration in seconds. 0 means never expire.
        expiration: u32,
    },
    /// Flush all keys, optionally after a delay.
    Flush {
        /// Delay in seconds before flushing.
        #[arg(short, long)]
        delay: Option<u32>,
    },
    /// Print server statistics.
    Stats,
    /// List keys, metadata, and values using memcached's best-effort diagnostic cachedump commands.
    List {
        /// Maximum keys to request from each slab. 0 asks memcached for all cachedump entries.
        #[arg(short, long, default_value_t = 0)]
        limit: u32,
        /// Include values in the output.
        #[arg(short, long)]
        values: bool,
    },
    /// Print server version information.
    Version,
}

/// Parses command line arguments, opens the appropriate connection, and dispatches the selected
/// subcommand.
fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Command::List { limit, values } = cli.command {
        return list(&cli.server, limit, values);
    }

    let client = memcache::Client::connect(cli.server)?;

    match cli.command {
        Command::Get { keys } => get(&client, &keys)?,
        Command::Gets { key } => gets(&client, &key)?,
        Command::Set {
            key,
            value,
            expiration,
        } => {
            client.set(&key, value, expiration)?;
            println!("STORED");
        }
        Command::Add {
            key,
            value,
            expiration,
        } => {
            client.add(&key, value, expiration)?;
            println!("STORED");
        }
        Command::Replace {
            key,
            value,
            expiration,
        } => {
            client.replace(&key, value, expiration)?;
            println!("STORED");
        }
        Command::Cas {
            key,
            value,
            cas_token,
            expiration,
        } => {
            print_bool(client.cas(&key, value, expiration, cas_token)?);
        }
        Command::Append { key, value } => {
            client.append(&key, value)?;
            println!("STORED");
        }
        Command::Prepend { key, value } => {
            client.prepend(&key, value)?;
            println!("STORED");
        }
        Command::Delete { key } => print_bool(client.delete(&key)?),
        Command::Increment { key, amount } => println!("{}", client.increment(&key, amount)?),
        Command::Decrement { key, amount } => println!("{}", client.decrement(&key, amount)?),
        Command::Touch { key, expiration } => print_bool(client.touch(&key, expiration)?),
        Command::Flush { delay } => {
            if let Some(delay) = delay {
                client.flush_with_delay(delay)?;
            } else {
                client.flush()?;
            }
            println!("OK");
        }
        Command::Stats => stats(&client)?,
        Command::List { .. } => unreachable!("list is handled before creating memcache client"),
        Command::Version => version(&client)?,
    }

    Ok(())
}

/// Prints values for one or more keys, using a batch `gets` request when multiple keys are given.
fn get(client: &memcache::Client, keys: &[String]) -> Result<()> {
    match keys {
        [] => {
            eprintln!("at least one key is required");
            std::process::exit(2);
        }
        [key] => {
            if let Some(value) = client.get::<String>(key)? {
                println!("{value}");
            }
        }
        keys => {
            let key_refs = keys.iter().map(String::as_str).collect::<Vec<_>>();
            let values = client.gets::<String>(&key_refs)?;

            for key in keys {
                if let Some(value) = values.get(key) {
                    println!("{key}\t{value}");
                }
            }
        }
    }

    Ok(())
}

/// Prints a single key's value, flags, and CAS token when the key exists.
fn gets(client: &memcache::Client, key: &str) -> Result<()> {
    let value = client.get::<(String, u32, Option<u64>)>(key)?;

    if let Some((value, flags, cas_token)) = value {
        println!("value\t{value}");
        println!("flags\t{flags}");
        if let Some(cas_token) = cas_token {
            println!("cas\t{cas_token}");
        }
    }

    Ok(())
}

/// Prints server statistics grouped by server URL and sorted by stat name.
fn stats(client: &memcache::Client) -> Result<()> {
    for (server, stats) in client.stats()? {
        println!("[{server}]");

        let sorted_stats = stats.into_iter().collect::<BTreeMap<_, _>>();
        for (key, value) in sorted_stats {
            println!("{key}\t{value}");
        }
    }

    Ok(())
}

/// Prints diagnostic key listings for each configured server, optionally including values.
fn list(servers: &[String], limit: u32, include_values: bool) -> Result<()> {
    for server in servers {
        println!("[{server}]");
        if include_values {
            println!("key\tsize_bytes\tlifetime_seconds\tvalue");
        } else {
            println!("key\tsize_bytes\tlifetime_seconds");
        }

        let entries = list_server_entries(server, limit, include_values)
            .with_context(|| format!("failed to list keys from {server}"))?;

        for entry in entries {
            if include_values {
                println!(
                    "{}\t{}\t{}\t{}",
                    entry.key,
                    entry.size_bytes,
                    format_lifetime(entry.expires_at),
                    escape_value(&entry.value)
                );
            } else {
                println!(
                    "{}\t{}\t{}",
                    entry.key,
                    entry.size_bytes,
                    format_lifetime(entry.expires_at)
                );
            }
        }
    }

    Ok(())
}

#[derive(Debug)]
struct CacheEntry {
    key: String,
    size_bytes: u64,
    expires_at: Option<u64>,
    value: Vec<u8>,
}

#[derive(Debug, Eq, PartialEq)]
struct CachedumpEntry {
    key: String,
    size_bytes: u64,
    expires_at: Option<u64>,
}

/// Discovers keys on one physical server with `stats cachedump` and optionally fetches their
/// current values from the same server.
fn list_server_entries(server: &str, limit: u32, include_values: bool) -> Result<Vec<CacheEntry>> {
    let address = tcp_address(server)?;
    let mut connection = connect_tcp(&address)?;

    let item_stats = send_ascii_command(&mut connection, "stats items")?;
    let mut slab_ids = item_stats
        .iter()
        .filter_map(|line| parse_slab_id(line))
        .collect::<Vec<_>>();
    slab_ids.sort_unstable();
    slab_ids.dedup();

    let mut keys = Vec::new();
    for slab_id in slab_ids {
        let command = format!("stats cachedump {slab_id} {limit}");
        let cachedump = send_ascii_command(&mut connection, &command)?;
        keys.extend(
            cachedump
                .iter()
                .filter_map(|line| parse_cachedump_entry(line)),
        );
    }

    keys.sort_by(|left, right| left.key.cmp(&right.key));
    keys.dedup_by(|left, right| left.key == right.key);

    let mut entries = Vec::with_capacity(keys.len());
    for entry in keys {
        let value = if include_values {
            get_raw_value(&mut connection, &entry.key)?.unwrap_or_default()
        } else {
            Vec::new()
        };
        entries.push(CacheEntry {
            key: entry.key,
            size_bytes: entry.size_bytes,
            expires_at: entry.expires_at,
            value,
        });
    }

    Ok(entries)
}

/// Converts a memcache server URL or host:port string into a TCP address for the raw list path.
fn tcp_address(server: &str) -> Result<String> {
    let url = Url::parse(server)
        .or_else(|_| Url::parse(&format!("memcache://{server}")))
        .with_context(|| format!("invalid server URL: {server}"))?;

    match url.scheme() {
        "memcache" | "memcached" => {}
        scheme => bail!("list only supports TCP memcache URLs, got scheme {scheme:?}"),
    }

    let host = url
        .host_str()
        .ok_or_else(|| anyhow!("list only supports TCP servers with a host"))?;
    let port = url.port().unwrap_or(11211);

    Ok(format!("{host}:{port}"))
}

/// Opens a TCP connection with short read and write timeouts for diagnostic ASCII commands.
fn connect_tcp(address: &str) -> Result<BufReader<TcpStream>> {
    let socket = address
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow!("could not resolve {address}"))?;
    let stream = TcpStream::connect_timeout(&socket, Duration::from_secs(5))?;

    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    Ok(BufReader::new(stream))
}

/// Sends a line-oriented memcached ASCII command and returns response lines up to `END`.
fn send_ascii_command(reader: &mut BufReader<TcpStream>, command: &str) -> Result<Vec<String>> {
    write_command(reader, command)?;
    let mut lines = Vec::new();

    loop {
        let mut line = String::new();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            bail!("connection closed before END response");
        }

        let line = line.trim_end_matches(['\r', '\n']);
        if line == "END" {
            break;
        }
        if line.starts_with("ERROR")
            || line.starts_with("CLIENT_ERROR")
            || line.starts_with("SERVER_ERROR")
        {
            bail!("memcached returned {line}");
        }

        lines.push(line.to_owned());
    }

    Ok(lines)
}

/// Fetches one raw value over the ASCII protocol, preserving bytes and validating framing.
fn get_raw_value(reader: &mut BufReader<TcpStream>, key: &str) -> Result<Option<Vec<u8>>> {
    write_command(reader, &format!("get {key}"))?;

    let mut header = String::new();
    reader.read_line(&mut header)?;
    let header = header.trim_end_matches(['\r', '\n']);

    if header == "END" {
        return Ok(None);
    }

    if header.starts_with("ERROR")
        || header.starts_with("CLIENT_ERROR")
        || header.starts_with("SERVER_ERROR")
    {
        bail!("memcached returned {header}");
    }

    let mut parts = header.split_whitespace();
    if parts.next() != Some("VALUE") {
        bail!("unexpected get response: {header}");
    }
    let response_key = parts
        .next()
        .ok_or_else(|| anyhow!("get response missing key: {header}"))?;
    if response_key != key {
        bail!("get response returned key {response_key:?} while reading {key:?}");
    }
    let _flags = parts
        .next()
        .ok_or_else(|| anyhow!("get response missing flags: {header}"))?;
    let size = parts
        .next()
        .ok_or_else(|| anyhow!("get response missing size: {header}"))?
        .parse::<usize>()
        .with_context(|| format!("invalid get response size: {header}"))?;

    let mut value = vec![0; size];
    reader.read_exact(&mut value)?;

    let mut crlf = [0; 2];
    reader.read_exact(&mut crlf)?;
    if crlf != *b"\r\n" {
        bail!("get response value was not followed by CRLF");
    }

    let mut end = String::new();
    reader.read_line(&mut end)?;
    if end.trim_end_matches(['\r', '\n']) != "END" {
        bail!("get response was not terminated by END");
    }

    Ok(Some(value))
}

/// Writes a CRLF-terminated ASCII protocol command to the underlying TCP stream.
fn write_command(reader: &mut BufReader<TcpStream>, command: &str) -> Result<()> {
    let stream = reader.get_mut();
    stream.write_all(command.as_bytes())?;
    stream.write_all(b"\r\n")?;
    stream.flush()?;
    Ok(())
}

/// Extracts the slab ID from a `stats items` response line.
fn parse_slab_id(line: &str) -> Option<u32> {
    let name = line.strip_prefix("STAT items:")?;
    let (slab_id, _) = name.split_once(':')?;
    slab_id.parse().ok()
}

/// Parses an `ITEM key [size b; expires s]` cachedump line into structured metadata.
fn parse_cachedump_entry(line: &str) -> Option<CachedumpEntry> {
    let line = line.strip_prefix("ITEM ")?;
    let (key, metadata) = line.split_once(' ')?;
    let metadata = metadata.strip_prefix('[')?.strip_suffix(']')?;
    let (size, expires_at) = metadata.split_once(" b; ")?;
    let expires_at = expires_at.strip_suffix(" s")?;
    let expires_at = match expires_at.parse().ok()? {
        0 => None,
        expires_at => Some(expires_at),
    };

    Some(CachedumpEntry {
        key: key.to_owned(),
        size_bytes: size.parse().ok()?,
        expires_at,
    })
}

/// Formats an absolute expiration timestamp as remaining seconds, or `never` for non-expiring keys.
fn format_lifetime(expires_at: Option<u64>) -> String {
    let Some(expires_at) = expires_at else {
        return "never".to_owned();
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);

    expires_at.saturating_sub(now).to_string()
}

/// Converts raw value bytes to display text and escapes delimiters that would break tabular output.
fn escape_value(value: &[u8]) -> String {
    let value = String::from_utf8_lossy(value);

    value
        .chars()
        .flat_map(|character| match character {
            '\\' => "\\\\".chars().collect::<Vec<_>>(),
            '\t' => "\\t".chars().collect(),
            '\r' => "\\r".chars().collect(),
            '\n' => "\\n".chars().collect(),
            character => vec![character],
        })
        .collect()
}

/// Prints the reported memcached version for each configured server.
fn version(client: &memcache::Client) -> Result<()> {
    for (server, version) in client.version()? {
        println!("{server}\t{version}");
    }

    Ok(())
}

/// Prints boolean command results in a stable lowercase form.
fn print_bool(value: bool) {
    println!("{}", if value { "true" } else { "false" });
}
