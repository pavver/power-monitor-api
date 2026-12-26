# power-monitor-api

Wire commands, responses and live state events for the `power-monitor` IoT device, carried inside
[`pv_iot_protocol`](https://github.com/pavver/pv_iot_protocol)'s `command` layer (`Request::Device`,
`Response::Device` and `Event::State`). `no_std` + `alloc`, `#![forbid(unsafe_code)]`, shared by the
ESP32-S3 firmware, phone app, server web client and device web page.

## One dependency

The crate re-exports the whole of `pv_iot_protocol` (identity, authentication and the base command layer) as
`power_monitor_api::pv_iot_protocol`, so the firmware depends on this crate alone. A server or app that
supports several device types depends on each type's crate; they share one `pv_iot_protocol`.

## Status: v1 is a draft

`v1` is currently a **draft** until a device ships with it. It starts minimal so a viewer can query and
subscribe to the device's live state (`mains`, `battery`, `inverter`).

## Versioning

Versions are numbers (`VERSION: u16`), announced alongside `KIND` (`"power-monitor"`) in
`pv_iot_protocol::command::Versions`. Once a device ships with a version module (`v1.rs`), that module is
frozen: any wire change gets a new module (`v2.rs`) and a converter from the previous version, never an edit
in place.

## Example

```rust
use power_monitor_api::pv_iot_protocol::command::{self, Request};
use power_monitor_api::{v1, versions};

let announced = versions(1);
assert_eq!(announced.kind, "power-monitor");
assert_eq!(announced.device, 1);

let device_req = v1::encode_request(&v1::Request::State)?;
let wire = command::encode_request(&Request::Device(device_req))?;

let Request::Device(inner) = command::decode_request(&wire)? else {
    unreachable!();
};
assert_eq!(v1::decode_request(&inner)?, v1::Request::State);

let state = v1::State {
    mains: vec![v1::Mains {
        input: 0,
        present: Some(true),
        for_s: Some(300),
    }],
    battery: None,
    inverter: None,
};
let mut buf = [0u8; v1::MAX_STATE_EVENT_ENCODED_LEN];
let event_wire = v1::encode_state_event_to_slice(&state, &mut buf)?;
assert_eq!(v1::decode_state_event(event_wire)?, state);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Checks

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --target riscv32imc-unknown-none-elf
cargo +nightly miri test --lib
```

## License

MIT, see [LICENSE](LICENSE).
