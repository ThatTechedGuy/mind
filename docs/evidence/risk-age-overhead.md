# Risk check — `age` overhead for each recipient type

Date: 2026-12-06. This file gives measured values only. It does not select a recipient type. The owner decides.

## Set-up

| Item | Value |
|---|---|
| Crate | `age` 0.13.0, from the dependency line in `docs/04-tech-plan.md` section 1. Features: default (`legacy`) and `armor`. |
| Build | `cargo build --release`, Rust from `rust-toolchain.toml` defaults, scratch project `.amp/in/orb-backup/age-probe/` |
| Machine | Linux orb (E2B sandbox), not the Mac and not the iPhone |
| CPU | `Intel(R) Xeon(R) Processor @ 2.60GHz` (from `/proc/cpuinfo`), 4 vCPU. All runs use one thread. |
| API | `Encryptor::with_recipients`, `wrap_output`, `Decryptor::new_buffered`, `decrypt` (docs.rs/age/0.13.0) |
| Plaintext | Bytes `0x41`. The content has no effect on the size. |

## Recipient types in `age` 0.13.0

| Type | Module | Stanza tag | Measured | Note |
|---|---|---|---|---|
| X25519 | `age::x25519` | `X25519` | Yes | Deprecated in 0.13.0. Its encryption is behind the `legacy` feature. The feature is on by default now. The changelog says that a future release turns it off by default. |
| Hybrid post-quantum (ML-KEM-768 + X25519) | `age::pq` | `mlkem768x25519` | Yes | New in 0.13.0. |
| scrypt passphrase | `age::scrypt` | `scrypt` | Yes | One recipient only. It cannot be mixed with a different recipient. |
| Tagged (P-256), tagged hybrid | `age::tag`, `age::tagpq` | `p256tagv2`, `mlkem768p256tagv2` | No | Encrypt only. They are for hardware keys. Decryption needs a plugin identity. |
| Plugin | `age::plugin` (feature `plugin`) | various | No | It needs an external plugin binary. This is not trivial. |
| SSH | `age::ssh` (feature `ssh`) | `ssh-ed25519`, `ssh-rsa` | No | Not in the task scope. |

The crate refuses an X25519 recipient and a `pq` recipient in the same file: `Cannot encrypt to a recipient with labels 'postquantum' alongside a recipient with no labels`.

## 1. Bytes added per encrypted item

### Structure of the added bytes

| Part | Size | Note |
|---|---|---|
| Fixed header | 70 B | `age-encryption.org/v1\n` (22 B) and the MAC line `--- <43 chars>\n` (48 B) |
| Real recipient stanzas | X25519: 98 B each. `pq`: 1,557 B each. scrypt: 80 B. | Each stanza is text in the header. |
| Grease stanza | 0 to about 180 B, random. Mean about 92 B. | The crate adds one random stanza to each non-scrypt header (`grease_the_joint` in `age-core`). Thus the header size changes from one encryption to the next. |
| Payload nonce | 16 B | One for each item. |
| Chunk tag | 16 B for each 64 KiB chunk | ChaCha20-Poly1305 tag. An empty item and an item of exactly 64 KiB have one chunk. 1 MiB has 16 chunks. |

Per-item overhead = header + 16 B + 16 B × chunks.

### Header size (5,000 encryptions of an empty item)

| Type | Recipients | Min | Median | Mean | Max |
|---|---|---|---|---|---|
| X25519 | 1 | 181 B | 262 B | 262.1 B | 352 B |
| X25519 | 2 | 279 B | 361 B | 360.4 B | 450 B |
| `pq` | 1 | 1,640 B | 1,719 B | 1,720.7 B | 1,811 B |
| `pq` | 2 | 3,197 B | 3,278 B | 3,278.5 B | 3,365 B |
| scrypt | 1 | 150 B | 150 B | 150.0 B | 150 B |

### Payload overhead (nonce and chunk tags)

| Plaintext | Chunks | Payload overhead |
|---|---|---|
| 0 B | 1 | 32 B |
| 100 B | 1 | 32 B |
| 4 KiB | 1 | 32 B |
| 64 KiB | 1 | 32 B |
| 1 MiB | 16 | 272 B |

The payload overhead is the same for each recipient type.

### Total bytes added, expected value (mean header + payload overhead)

| Type | Recipients | 0 B | 100 B | 4 KiB | 64 KiB | 1 MiB |
|---|---|---|---|---|---|---|
| X25519 | 1 | 294 B | 294 B | 294 B | 294 B | 534 B |
| X25519 | 2 | 392 B | 392 B | 392 B | 392 B | 632 B |
| `pq` | 1 | 1,753 B | 1,753 B | 1,753 B | 1,753 B | 1,993 B |
| `pq` | 2 | 3,311 B | 3,311 B | 3,311 B | 3,311 B | 3,551 B |
| scrypt | 1 | 182 B | 182 B | 182 B | 182 B | 422 B |

One sample of each cell agrees with this table within the grease range. For example, `pq` × 1 at 4 KiB gave 1,820 B (header 1,788 B + 32 B).

The tech plan says that a `pq` item is "approximately 1.8 KB larger". The measured total overhead of `pq` × 1 is about 1,753 B. The difference to X25519 × 1 is about 1,459 B.

### Armored format (`armor` feature, `Format::AsciiArmor`)

| Plaintext | Binary length (scrypt) | Armored length | Armored / binary |
|---|---|---|---|
| 0 B | 182 B | 316 B | 1.74 |
| 100 B | 282 B | 450 B | 1.60 |
| 4 KiB | 4,278 B | 5,862 B | 1.37 |
| 64 KiB | 65,718 B | 89,062 B | 1.36 |
| 1 MiB | 1,048,998 B | 1,420,587 B | 1.35 |

| Type | Recipients | Bytes added at 4 KiB, armored (one sample) |
|---|---|---|
| X25519 | 1 | 1,973 B |
| X25519 | 2 | 2,030 B |
| `pq` | 1 | 3,967 B |
| `pq` | 2 | 5,946 B |
| scrypt | 1 | 1,766 B |

Armor is Base64 with line breaks and BEGIN/END lines. It adds about 35% of the full ciphertext. Object storage accepts binary, thus sync does not need armor.

## 2. Time

Median of many runs, one thread, release build. Decryption with 2 recipients uses the identity of the second stanza. Thus the decryptor first tries the first stanza and fails. This is the slow case.

### Encrypt and decrypt per item

| Type | Recipients | Runs | Encrypt 100 B | Encrypt 4 KiB | Encrypt 1 MiB | Decrypt 100 B | Decrypt 4 KiB | Decrypt 1 MiB |
|---|---|---|---|---|---|---|---|---|
| X25519 | 1 | 2,001 (201 at 1 MiB) | 78.3 µs | 82.2 µs | 1.21 ms | 76.7 µs | 78.8 µs | 1.08 ms |
| X25519 | 2 | 2,001 (201) | 148.8 µs | 152.3 µs | 1.35 ms | 146.0 µs | 152.5 µs | 1.19 ms |
| `pq` | 1 | 2,001 (201) | 162.5 µs | 166.0 µs | 1.30 ms | 262.0 µs | 265.2 µs | 1.41 ms |
| `pq` | 2 | 2,001 (201) | 317.6 µs | 329.7 µs | 1.64 ms | 528.8 µs | 533.1 µs | 1.59 ms |
| scrypt, log N = 20 | 1 | 7 | 3,167 ms | 3,201 ms | 3,157 ms | 2,998 ms | 3,153 ms | 3,184 ms |
| scrypt, log N = 10 | 1 | 201 | 4.58 ms | 4.22 ms | 5.68 ms | 2.07 ms | 2.07 ms | 3.32 ms |

### scrypt work factor

| Item | Value |
|---|---|
| Default work factor | log N = 20 (N = 2^20). `scrypt::Recipient::new` measures the device and selects it. The crate aims for about 1 s. On this orb, one item takes about 3.2 s. |
| Fixed work factor for comparison | log N = 10, set with `set_work_factor(10)`. This is far below the crate default. |
| Cost | The KDF runs one time for each item, at encryption and at decryption. It dominates the time at each size. The size of the plaintext has almost no effect. |

### Key generation

| Type | Runs | Median time | Public recipient string | Secret identity string |
|---|---|---|---|---|
| X25519 | 2,001 | 16.9 µs | 62 chars | 74 chars |
| `pq` | 2,001 | 185.2 µs | 1,959 chars | 77 chars |
| scrypt | — | No key. The passphrase is the key. | — | — |

## 3. Extrapolation: vault of 50,000 items of 4 KiB

Plaintext total: 50,000 × 4,096 B = 204.8 MB. One thread. Overhead uses the mean values of section 1. Time uses the 4 KiB medians of section 2.

| Type | Recipients | Overhead bytes | Overhead / plaintext | Encrypt time | Decrypt time |
|---|---|---|---|---|---|
| X25519 | 1 | 14.7 MB | 7.2% | 4.1 s | 3.9 s |
| X25519 | 2 | 19.6 MB | 9.6% | 7.6 s | 7.6 s |
| `pq` | 1 | 87.6 MB | 42.8% | 8.3 s | 13.3 s |
| `pq` | 2 | 165.5 MB | 80.8% | 16.5 s | 26.7 s |
| scrypt, log N = 20 | 1 | 9.1 MB | 4.4% | about 44 h | about 44 h |
| scrypt, log N = 10 | 1 | 9.1 MB | 4.4% | 211 s | 104 s |

These values are for this orb. The Mac and the iPhone can give different times. The byte values do not change with the device.

## Trade-offs

This section does not select a type.

| Type | For | Against |
|---|---|---|
| X25519 | Small header (about 294 B for each item). Fastest. Short public key. | Not safe against a future quantum computer. Deprecated in `age` 0.13.0. A future release can turn off its encryption by default. |
| `pq` (hybrid ML-KEM-768 + X25519) | Safe against a future quantum computer. The crate recommends it for new keys. The secret identity is short (77 chars), thus the setup code stays short. | About 1,753 B for each item. For small items (4 KiB), this adds about 43% to the stored bytes. About 2× the encrypt time and 3.4× the decrypt time of X25519. The public key is 1,959 chars. |
| scrypt passphrase | Smallest header (182 B). No key file. The crate marks it `postquantum`. | The KDF runs for each item. At the default work factor, one item takes about 3 s. A low work factor makes a weak passphrase easy to guess. Only one recipient. |
| 2 recipients | Two devices or a recovery key can each decrypt. | Each extra recipient adds its stanza (98 B for X25519, 1,557 B for `pq`) and its encryption time. X25519 and `pq` cannot be mixed in one file. |

## How to repeat

```
source ~/.cargo/env
cd .amp/in/orb-backup/age-probe
CARGO_TARGET_DIR=/tmp/age-target cargo build --release
/tmp/age-target/release/age-probe        # sizes, times, key generation, scrypt (about 3 min)
/tmp/age-target/release/age-probe hdr    # header statistics and armor ratio
```
