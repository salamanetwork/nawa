# NetAudit

[English](README.md) | [العربية](README.ar.md)

A small NAWA program that checks network configuration files and writes a JSON report. It is the
**reference application** used to test the language.

```text
nawa examples/netaudit/netaudit.nw <file.conf> [more files]
nawa build examples/netaudit/netaudit.nw -o netaudit
```

## File form

```text
device NAME
interface NAME 192.168.1.1/24
interface NAME 192.168.1.1 255.255.255.0
# comment
```

## What it finds

| kind | Meaning |
|---|---|
| `address`, `mask` | a wrong address or mask |
| `network-address`, `broadcast-address` | the address is the network's own or its broadcast address |
| `duplicate-address` | the same address in two places |
| `overlap` | two interfaces of one device in the same network |
| `duplicate-device`, `duplicate-interface` | a repeated name |
| `syntax` | a line that is not understood |

Exit code: 0 clean, 1 problems found, 2 the program could not run.

This is a simplified file form, not the configuration format of Cisco or any other vendor.

## What it showed about the language

- `var s as Set of String = [];` is refused (write `new Set of String()`), and the message points at
  the `class` line and talks about `Array`.
- Subnet arithmetic was done with division and remainder.
