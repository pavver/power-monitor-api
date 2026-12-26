# power-monitor-api

Wire commands, responses and state events for the power-monitor IoT device, carried inside `pv_iot_protocol`.
It owns the device-type wire formats and version modules; not transport, firmware internals or UI.

- `src/` - the crate: device kind, version constant and versioned wire modules (`v1`)
- `tools/` - agent tools (ub-mode checks)
