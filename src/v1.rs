//! Power-monitor wire API v1 (**draft** until a device ships with it).
//!
//! Once a device ships with `v1`, this module is frozen: any wire change goes
//! into `v2` alongside a converter from `v1`.

use alloc::vec::Vec;
use pv_iot_protocol::command::{
    DecodeError, EncodeError, Event, Validate, decode_event, decode_item, encode_event,
    encode_item, encode_item_to_slice, varint_len_usize,
};
use serde::{Deserialize, Serialize};

/// Maximum number of mains inputs carried in [`State::mains`].
pub const MAX_MAINS: usize = 2;

/// Maximum number of grid phases carried in [`Inverter::grid_phase_dv`].
pub const MAX_GRID_PHASES: usize = 3;

/// Maximum valid battery state of charge in percent.
pub const MAX_SOC: u8 = 100;

const U32_MAX_VARINT_LEN: usize = varint_len_usize(u32::MAX as usize);

/// Worst-case postcard encoded length of a [`pv_iot_protocol::command::Event::State`]
/// carrying a valid [`State`]: 1-byte variant index + length varint + [`State::MAX_ENCODED_LEN`].
pub const MAX_STATE_EVENT_ENCODED_LEN: usize =
    1 + varint_len_usize(State::MAX_ENCODED_LEN) + State::MAX_ENCODED_LEN;

/// Commands sent to a power monitor inside [`pv_iot_protocol::command::Request::Device`] (v1, draft).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// Query the device's current live [`State`].
    State,
}

impl Validate for Request {
    fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::State => Ok(()),
        }
    }
}

/// Answers returned by a power monitor inside [`pv_iot_protocol::command::Response::Device`] (v1, draft).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    /// Current live [`State`] returned for [`Request::State`].
    State(State),
}

impl Response {
    /// Worst-case postcard encoded length of a valid [`Response`]:
    /// 1-byte variant index + [`State::MAX_ENCODED_LEN`].
    pub const MAX_ENCODED_LEN: usize = 1 + State::MAX_ENCODED_LEN;
}

impl Validate for Response {
    fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::State(state) => state.validate(),
        }
    }
}

/// Live snapshot of a power monitor's measurements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Mains power inputs (at most [`MAX_MAINS`]).
    pub mains: Vec<Mains>,
    /// Battery reading from a BMS or voltage divider, if present.
    pub battery: Option<Battery>,
    /// Attached inverter telemetry, if present.
    pub inverter: Option<Inverter>,
}

impl State {
    /// Worst-case postcard encoded length of a valid [`State`].
    pub const MAX_ENCODED_LEN: usize = varint_len_usize(MAX_MAINS)
        + MAX_MAINS * Mains::MAX_ENCODED_LEN
        + 1
        + Battery::MAX_ENCODED_LEN
        + 1
        + Inverter::MAX_ENCODED_LEN;
}

impl Validate for State {
    fn validate(&self) -> Result<(), &'static str> {
        if self.mains.len() > MAX_MAINS {
            return Err("too many mains inputs");
        }
        if let Some(battery) = &self.battery {
            battery.validate()?;
        }
        if let Some(inverter) = &self.inverter {
            inverter.validate()?;
        }
        Ok(())
    }
}

/// Status of one mains power input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mains {
    /// Zero-based mains input index.
    pub input: u8,
    /// Whether mains power is currently present (`None` when not known yet).
    pub present: Option<bool>,
    /// Seconds elapsed in the current presence state, if known.
    pub for_s: Option<u32>,
}

impl Mains {
    /// Worst-case postcard encoded length of a [`Mains`] value:
    /// 1-byte input + `Option<bool>` (2 bytes) + `Option<u32>` (1 + 5 bytes).
    pub const MAX_ENCODED_LEN: usize = 1 + (1 + 1) + (1 + U32_MAX_VARINT_LEN);
}

/// Battery reading from a BMS or a voltage divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    /// Battery terminal voltage in millivolts (mV).
    pub voltage_mv: u32,
    /// State of charge in percent (`0..=100`), if known.
    pub soc: Option<u8>,
    /// Battery current in milliamperes (mA; `+` discharging, `-` charging), if known.
    pub current_ma: Option<i32>,
    /// Battery power in milliwatts (mW; `+` discharging, `-` charging), if known.
    pub power_mw: Option<i32>,
    /// Remaining charge in milliampere-hours (mAh), if known.
    pub remaining_mah: Option<u32>,
    /// Full charge capacity in milliampere-hours (mAh), if known.
    pub capacity_mah: Option<u32>,
}

impl Battery {
    /// Worst-case postcard encoded length of a valid [`Battery`] value.
    pub const MAX_ENCODED_LEN: usize = U32_MAX_VARINT_LEN + (1 + 1) + 4 * (1 + U32_MAX_VARINT_LEN);
}

impl Validate for Battery {
    fn validate(&self) -> Result<(), &'static str> {
        if let Some(soc) = self.soc
            && soc > MAX_SOC
        {
            return Err("battery soc out of range");
        }
        Ok(())
    }
}

/// Live telemetry from an attached inverter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inverter {
    /// Solar PV input power in watts (W).
    pub solar_w: u32,
    /// Grid power in watts (W; `+` bought from grid, `-` sold to grid).
    pub grid_w: i32,
    /// AC load power in watts (W).
    pub load_w: i32,
    /// Battery power in watts (W; `+` discharging, `-` charging).
    pub battery_w: i32,
    /// Battery state of charge reported by the inverter in percent (`0..=100`), if known.
    pub battery_soc: Option<u8>,
    /// Per-phase grid voltages in decivolts (0.1 V; at most [`MAX_GRID_PHASES`]).
    pub grid_phase_dv: Vec<u32>,
    /// Inverter temperature in decidegrees Celsius (0.1 °C), if known.
    pub temperature_dc: Option<i32>,
}

impl Inverter {
    /// Worst-case postcard encoded length of a valid [`Inverter`] value.
    pub const MAX_ENCODED_LEN: usize = 4 * U32_MAX_VARINT_LEN
        + (1 + 1)
        + varint_len_usize(MAX_GRID_PHASES)
        + MAX_GRID_PHASES * U32_MAX_VARINT_LEN
        + (1 + U32_MAX_VARINT_LEN);
}

impl Validate for Inverter {
    fn validate(&self) -> Result<(), &'static str> {
        if let Some(soc) = self.battery_soc
            && soc > MAX_SOC
        {
            return Err("inverter battery_soc out of range");
        }
        if self.grid_phase_dv.len() > MAX_GRID_PHASES {
            return Err("too many grid phases");
        }
        Ok(())
    }
}

/// Encodes a [`Request`] into postcard bytes for [`pv_iot_protocol::command::Request::Device`].
pub fn encode_request(req: &Request) -> Result<Vec<u8>, EncodeError> {
    encode_item(req)
}

/// Encodes a [`Request`] into `buf` without heap allocation.
pub fn encode_request_to_slice<'a>(
    req: &Request,
    buf: &'a mut [u8],
) -> Result<&'a mut [u8], EncodeError> {
    encode_item_to_slice(req, buf)
}

/// Decodes and validates a [`Request`] from [`pv_iot_protocol::command::Request::Device`] bytes.
pub fn decode_request(bytes: &[u8]) -> Result<Request, DecodeError> {
    decode_item(bytes)
}

/// Encodes a [`Response`] into postcard bytes for [`pv_iot_protocol::command::Response::Device`].
pub fn encode_response(resp: &Response) -> Result<Vec<u8>, EncodeError> {
    encode_item(resp)
}

/// Encodes a [`Response`] into `buf` without heap allocation.
pub fn encode_response_to_slice<'a>(
    resp: &Response,
    buf: &'a mut [u8],
) -> Result<&'a mut [u8], EncodeError> {
    encode_item_to_slice(resp, buf)
}

/// Decodes and validates a [`Response`] from [`pv_iot_protocol::command::Response::Device`] bytes.
pub fn decode_response(bytes: &[u8]) -> Result<Response, DecodeError> {
    decode_item(bytes)
}

/// Encodes a [`State`] directly as a [`pv_iot_protocol::command::Event::State`] envelope.
pub fn encode_state_event(state: &State) -> Result<Vec<u8>, EncodeError> {
    let payload = encode_item(state)?;
    encode_event(&Event::State(payload))
}

#[derive(Serialize)]
enum StateEventRef<'a> {
    State(&'a [u8]),
}

/// Encodes a [`State`] directly as a [`pv_iot_protocol::command::Event::State`] into `buf`
/// without heap allocation.
pub fn encode_state_event_to_slice<'a>(
    state: &State,
    buf: &'a mut [u8],
) -> Result<&'a mut [u8], EncodeError> {
    let mut payload = [0u8; State::MAX_ENCODED_LEN];
    let state_bytes = encode_item_to_slice(state, &mut payload)?;
    encode_item_to_slice(&StateEventRef::State(state_bytes), buf)
}

/// Decodes and validates a [`State`] from a [`pv_iot_protocol::command::Event::State`] envelope.
pub fn decode_state_event(bytes: &[u8]) -> Result<State, DecodeError> {
    match decode_event(bytes)? {
        Event::State(payload) => decode_item(&payload),
        Event::Log(_) => Err(DecodeError::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use pv_iot_protocol::command::{
        self,
        base::v1::{Level, LogLine},
    };

    fn assert_state_golden(state: &State, expected_state_bytes: &[u8]) {
        let mut expected_resp = vec![0x00];
        expected_resp.extend_from_slice(expected_state_bytes);
        let resp = Response::State(state.clone());
        let encoded = encode_response(&resp).expect("response encodes");
        assert_eq!(encoded, expected_resp);
        let mut resp_buf = vec![0u8; expected_resp.len()];
        let resp_slice = encode_response_to_slice(&resp, &mut resp_buf).expect("response fits");
        assert_eq!(resp_slice, expected_resp);
        assert_eq!(
            decode_response(&expected_resp).expect("response decodes"),
            resp
        );

        let mut expected_event = vec![0x00, expected_state_bytes.len() as u8];
        expected_event.extend_from_slice(expected_state_bytes);
        let encoded_ev = encode_state_event(state).expect("event encodes");
        assert_eq!(encoded_ev, expected_event);
        let mut ev_buf = vec![0u8; expected_event.len()];
        let ev_slice = encode_state_event_to_slice(state, &mut ev_buf).expect("event fits");
        assert_eq!(ev_slice, expected_event);
        assert_eq!(
            decode_state_event(&expected_event).expect("event decodes"),
            *state
        );
    }

    #[test]
    fn request_state_golden_and_round_trip() {
        let req = Request::State;
        let expected = [0x00];
        assert_eq!(encode_request(&req).expect("encodes"), expected);
        let mut buf = [0u8; 1];
        assert_eq!(
            encode_request_to_slice(&req, &mut buf).expect("fits"),
            expected
        );
        assert_eq!(decode_request(&expected).expect("decodes"), req);
    }

    #[test]
    fn minimal_state_response_and_event_golden_bytes() {
        let state = State {
            mains: vec![],
            battery: None,
            inverter: None,
        };
        let state_bytes = [0x00, 0x00, 0x00];
        assert_state_golden(&state, &state_bytes);
    }

    #[test]
    fn mains_golden_bytes() {
        let state = State {
            mains: vec![
                Mains {
                    input: 0,
                    present: Some(true),
                    for_s: Some(300),
                },
                Mains {
                    input: 1,
                    present: None,
                    for_s: None,
                },
            ],
            battery: None,
            inverter: None,
        };
        let state_bytes = [
            0x02, // mains len = 2
            0x00, 0x01, 0x01, 0x01, 0xac, 0x02, // input 0, Some(true), Some(300)
            0x01, 0x00, 0x00, // input 1, None, None
            0x00, // battery = None
            0x00, // inverter = None
        ];
        assert_state_golden(&state, &state_bytes);
    }

    #[test]
    fn battery_golden_bytes() {
        let state = State {
            mains: vec![],
            battery: Some(Battery {
                voltage_mv: 52_400,
                soc: Some(85),
                current_ma: Some(-1_500),
                power_mw: Some(-78_600),
                remaining_mah: Some(85_000),
                capacity_mah: Some(100_000),
            }),
            inverter: None,
        };
        let state_bytes = [
            0x00, // mains len = 0
            0x01, // battery = Some
            0xb0, 0x99, 0x03, // voltage_mv = 52400
            0x01, 0x55, // soc = Some(85)
            0x01, 0xb7, 0x17, // current_ma = Some(-1500) -> zigzag 2999
            0x01, 0x8f, 0xcc, 0x09, // power_mw = Some(-78600) -> zigzag 157199
            0x01, 0x88, 0x98, 0x05, // remaining_mah = Some(85000)
            0x01, 0xa0, 0x8d, 0x06, // capacity_mah = Some(100000)
            0x00, // inverter = None
        ];
        assert_state_golden(&state, &state_bytes);
    }

    #[test]
    fn inverter_golden_bytes() {
        let state = State {
            mains: vec![],
            battery: None,
            inverter: Some(Inverter {
                solar_w: 1_200,
                grid_w: -350,
                load_w: 800,
                battery_w: 50,
                battery_soc: Some(90),
                grid_phase_dv: vec![2_315],
                temperature_dc: Some(345),
            }),
        };
        let state_bytes = [
            0x00, // mains len = 0
            0x00, // battery = None
            0x01, // inverter = Some
            0xb0, 0x09, // solar_w = 1200
            0xbb, 0x05, // grid_w = -350 -> zigzag 699
            0xc0, 0x0c, // load_w = 800 -> zigzag 1600
            0x64, // battery_w = 50 -> zigzag 100
            0x01, 0x5a, // battery_soc = Some(90)
            0x01, 0x8b, 0x12, // grid_phase_dv = [2315]
            0x01, 0xb2, 0x05, // temperature_dc = Some(345) -> zigzag 690
        ];
        assert_state_golden(&state, &state_bytes);
    }

    #[test]
    fn full_envelope_request_and_response_round_trip() {
        let device_req_bytes = encode_request(&Request::State).expect("device request encodes");
        let envelope_wire = command::encode_request(&command::Request::Device(device_req_bytes))
            .expect("envelope encodes");
        assert_eq!(envelope_wire, [0x01, 0x01, 0x00]);

        let decoded_env = command::decode_request(&envelope_wire).expect("envelope decodes");
        let command::Request::Device(inner) = decoded_env else {
            panic!("expected Request::Device");
        };
        assert_eq!(
            decode_request(&inner).expect("device request decodes"),
            Request::State
        );
    }

    #[test]
    fn worst_case_state_fits_exact_max_encoded_len() {
        let worst = State {
            mains: vec![
                Mains {
                    input: u8::MAX,
                    present: Some(true),
                    for_s: Some(u32::MAX),
                },
                Mains {
                    input: u8::MAX,
                    present: Some(false),
                    for_s: Some(u32::MAX),
                },
            ],
            battery: Some(Battery {
                voltage_mv: u32::MAX,
                soc: Some(MAX_SOC),
                current_ma: Some(i32::MIN),
                power_mw: Some(i32::MIN),
                remaining_mah: Some(u32::MAX),
                capacity_mah: Some(u32::MAX),
            }),
            inverter: Some(Inverter {
                solar_w: u32::MAX,
                grid_w: i32::MIN,
                load_w: i32::MIN,
                battery_w: i32::MIN,
                battery_soc: Some(MAX_SOC),
                grid_phase_dv: vec![u32::MAX; MAX_GRID_PHASES],
                temperature_dc: Some(i32::MIN),
            }),
        };

        let mut state_buf = [0u8; State::MAX_ENCODED_LEN];
        let state_slice = encode_item_to_slice(&worst, &mut state_buf).expect("worst state fits");
        assert_eq!(state_slice.len(), State::MAX_ENCODED_LEN);
        assert_eq!(decode_item::<State>(state_slice).expect("decodes"), worst);

        let resp = Response::State(worst.clone());
        let mut resp_buf = [0u8; Response::MAX_ENCODED_LEN];
        let resp_slice = encode_response_to_slice(&resp, &mut resp_buf).expect("worst resp fits");
        assert_eq!(resp_slice.len(), Response::MAX_ENCODED_LEN);
        assert_eq!(decode_response(resp_slice).expect("decodes"), resp);

        let mut ev_buf = [0u8; MAX_STATE_EVENT_ENCODED_LEN];
        let ev_slice = encode_state_event_to_slice(&worst, &mut ev_buf).expect("worst event fits");
        assert_eq!(ev_slice.len(), MAX_STATE_EVENT_ENCODED_LEN);
        assert_eq!(decode_state_event(ev_slice).expect("decodes"), worst);
        assert_eq!(
            ev_slice,
            encode_state_event(&worst).expect("alloc event matches")
        );
    }

    #[test]
    fn bound_violations_return_invalid() {
        let too_many_mains = State {
            mains: vec![
                Mains {
                    input: 0,
                    present: Some(true),
                    for_s: None,
                };
                MAX_MAINS + 1
            ],
            battery: None,
            inverter: None,
        };
        let bytes = encode_response(&Response::State(too_many_mains.clone())).expect("encodes");
        assert!(matches!(
            decode_response(&bytes),
            Err(DecodeError::Invalid(_))
        ));
        let ev_bytes = encode_state_event(&too_many_mains).expect("encodes");
        assert!(matches!(
            decode_state_event(&ev_bytes),
            Err(DecodeError::Invalid(_))
        ));

        let bad_battery_soc = State {
            mains: vec![],
            battery: Some(Battery {
                voltage_mv: 12_000,
                soc: Some(MAX_SOC + 1),
                current_ma: None,
                power_mw: None,
                remaining_mah: None,
                capacity_mah: None,
            }),
            inverter: None,
        };
        let bytes = encode_response(&Response::State(bad_battery_soc)).expect("encodes");
        assert!(matches!(
            decode_response(&bytes),
            Err(DecodeError::Invalid(_))
        ));

        let bad_inverter_soc = State {
            mains: vec![],
            battery: None,
            inverter: Some(Inverter {
                solar_w: 0,
                grid_w: 0,
                load_w: 0,
                battery_w: 0,
                battery_soc: Some(MAX_SOC + 1),
                grid_phase_dv: vec![],
                temperature_dc: None,
            }),
        };
        let bytes = encode_response(&Response::State(bad_inverter_soc)).expect("encodes");
        assert!(matches!(
            decode_response(&bytes),
            Err(DecodeError::Invalid(_))
        ));

        let too_many_phases = State {
            mains: vec![],
            battery: None,
            inverter: Some(Inverter {
                solar_w: 0,
                grid_w: 0,
                load_w: 0,
                battery_w: 0,
                battery_soc: None,
                grid_phase_dv: vec![2_300; MAX_GRID_PHASES + 1],
                temperature_dc: None,
            }),
        };
        let bytes = encode_response(&Response::State(too_many_phases)).expect("encodes");
        assert!(matches!(
            decode_response(&bytes),
            Err(DecodeError::Invalid(_))
        ));
    }

    #[test]
    fn unknown_variants_truncated_and_wrong_event_return_unsupported() {
        assert_eq!(decode_request(&[]), Err(DecodeError::Unsupported));
        assert_eq!(decode_request(&[0x01]), Err(DecodeError::Unsupported));
        assert_eq!(decode_request(&[0x00, 0xff]), Err(DecodeError::Unsupported));

        assert_eq!(decode_response(&[]), Err(DecodeError::Unsupported));
        assert_eq!(decode_response(&[0x01]), Err(DecodeError::Unsupported));
        assert_eq!(
            decode_response(&[0x00, 0x00]),
            Err(DecodeError::Unsupported)
        );
        assert_eq!(
            decode_response(&[0x00, 0x00, 0x00, 0x00, 0xff]),
            Err(DecodeError::Unsupported)
        );

        assert_eq!(decode_state_event(&[0x02]), Err(DecodeError::Unsupported));
        assert_eq!(
            decode_state_event(&[0x00, 0x01, 0x00]),
            Err(DecodeError::Unsupported)
        );
        let log_event = encode_event(&Event::Log(LogLine {
            seq: 1,
            uptime_ms: 10,
            level: Level::Info,
            text: "ok".into(),
        }))
        .expect("log event encodes");
        assert_eq!(
            decode_state_event(&log_event),
            Err(DecodeError::Unsupported)
        );
    }

    #[test]
    fn slice_encoding_reports_buffer_too_small() {
        let mut empty = [];
        assert_eq!(
            encode_request_to_slice(&Request::State, &mut empty),
            Err(EncodeError::BufferTooSmall)
        );

        let minimal = State {
            mains: vec![],
            battery: None,
            inverter: None,
        };
        let mut tiny = [0u8; 2];
        assert_eq!(
            encode_response_to_slice(&Response::State(minimal.clone()), &mut tiny),
            Err(EncodeError::BufferTooSmall)
        );
        assert_eq!(
            encode_state_event_to_slice(&minimal, &mut tiny),
            Err(EncodeError::BufferTooSmall)
        );
    }
}
