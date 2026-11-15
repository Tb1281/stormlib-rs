[![Rust](https://github.com/Tb1281/stormlib-rs/actions/workflows/rust.yml/badge.svg)](https://github.com/Tb1281/stormlib-rs/actions/workflows/rust.yml)

Rust [StormLib](https://github.com/ladislav-zezula/StormLib) binding for working with Blizzard MPQ archives.

Fork notes (vs upstream `wc3tools/stormlib-rs` at `6155544`):

- The C engine in `deps/StormLib` is the expanded StormLib 9.40 tree, not
  the upstream 9.25 submodule pointer, so the fork builds standalone with
  no submodule checkout.
- The `stormlib` crate adds MPQ write operations: `Archive::create`,
  `add_file`, `get/set_max_file_count`, `compact`, and `set_file_locale`,
  plus a non-Windows `GetLastError` shim via `SErrGetLastError` and bundled bzip2/zlib support.
- Targets Rust 1.85+ and edition 2024; dependencies are `bitflags` 2 and `thiserror` 2.


```rust
fn test_read_utf8() {
  let mut archive = Archive::open(
    "../../samples/中文.w3x",
    OpenArchiveFlags::MPQ_OPEN_NO_LISTFILE | OpenArchiveFlags::MPQ_OPEN_NO_ATTRIBUTES,
  )
  .unwrap();
  let mut f = archive.open_file("war3map.j").unwrap();
  assert_eq!(
    f.read_all().unwrap(),
    std::fs::read("../../samples/war3map.j").unwrap()
  );
}
```
