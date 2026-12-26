# src

The crate's modules. Each versioned wire module holds its types, codecs, validation and tests.

- `lib.rs` - the crate root: `KIND`, `VERSION`, `versions` helper and re-exports
- `v1.rs` - draft v1 device commands, responses, live state types, codecs and wire tests
