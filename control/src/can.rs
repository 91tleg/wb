use crate::{controller::Commands, heater::State};

const BASE_ID: u32 = 0x180;
const UNITS: u8 = 16;
const LAMBDA_SCALE: f32 = 10000.0;
const OXYGEN_SCALE: f32 = 1000.0;
const VOLTS_SCALE: f32 = 10.0;
const AIR_OXYGEN_PERCENT: f32 = 20.95;
const LSU49_DETECTED: u8 = 0x02;
const LAMBDA_VALID: u8 = 0x80;
const SENSOR_FAULT: u8 = 0x40;

pub const fn frame_id(unit: u8) -> Option<u32> {
    if unit >= 1 && unit <= UNITS {
        Some(BASE_ID + unit as u32 - 1)
    } else {
        None
    }
}

fn oxygen_percent(lambda: f32) -> f32 {
    if lambda > 1.0 {
        AIR_OXYGEN_PERCENT * (1.0 - 1.0 / lambda)
    } else {
        0.0
    }
}

pub fn encode_status(commands: &Commands, battery_volts: f32) -> [u8; 8] {
    let lambda = commands
        .lambda
        .map_or(0, |value| (value * LAMBDA_SCALE + 0.5) as u16);
    let oxygen = commands.lambda.map_or(0, |value| {
        (oxygen_percent(value) * OXYGEN_SCALE + 0.5) as i16
    });
    let volts = (battery_volts * VOLTS_SCALE + 0.5) as u8;
    let valid = if commands.lambda.is_some() {
        LAMBDA_VALID
    } else {
        0
    };
    let flags = LSU49_DETECTED | valid;
    let fault = if matches!(commands.state, State::Fault(_)) {
        SENSOR_FAULT
    } else {
        0
    };

    let [lambda_hi, lambda_lo] = lambda.to_be_bytes();

    let [oxygen_hi, oxygen_lo] = oxygen.to_be_bytes();

    [
        lambda_hi, lambda_lo, oxygen_hi, oxygen_lo, volts, 0, flags, fault,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heater::Fault;

    fn commands(state: State, lambda: Option<f32>) -> Commands {
        Commands {
            state,
            heater_duty: 0.390625,
            pump_ma: 0.5,
            lambda,
        }
    }

    fn encode_lambda(lambda: f32) -> [u8; 8] {
        encode_status(&commands(State::ClosedLoop, Some(lambda)), 12.0)
    }

    #[test]
    fn can_003_encodes_lambda() {
        assert_eq!(encode_lambda(1.304)[0..2], 13040u16.to_be_bytes());
    }

    #[test]
    fn can_003_lambda_is_limited() {
        assert_eq!(encode_lambda(10.119)[0..2], [0xFF, 0xFF]);
    }

    #[test]
    fn can_004_encodes_battery_voltage() {
        for (volts, expected) in [(12.0, 120), (16.5, 165), (-1.0, 0), (30.0, 255)] {
            let data = encode_status(&commands(State::Off, None), volts);

            assert_eq!(data[4], expected, "{volts} V");
        }
    }

    #[test]
    fn can_005_no_lambda_is_invalid() {
        let data = encode_status(&commands(State::Ramp, None), 12.0);

        assert_eq!(data[0..2], [0, 0]);
        assert_eq!(data[6] & 0x80, 0);
    }

    #[test]
    fn can_006_fault_bit_is_set_only_in_fault() {
        for fault in [
            Fault::Battery,
            Fault::BadSensor,
            Fault::Timeout,
            Fault::Overheat,
            Fault::LostHeat,
        ] {
            let data = encode_status(&commands(State::Fault(fault), None), 12.0);

            assert_eq!(data[7], 0x40, "{fault:?}");
        }

        for state in [
            State::Off,
            State::Condensation,
            State::Ramp,
            State::ClosedLoop,
        ] {
            assert_eq!(encode_status(&commands(state, None), 12.0)[7], 0);
        }
    }

    #[test]
    fn can_007_unused_bytes_and_bits_are_zero() {
        let data = encode_lambda(1.304);

        assert_eq!(data[5], 0);
        assert_eq!(data[6] & !0x82, 0);
        assert_eq!(data[7] & !0x40, 0);
    }

    #[test]
    fn can_008_rounds_to_nearest() {
        assert_eq!(encode_lambda(1.00006)[0..2], 10001u16.to_be_bytes());
        assert_eq!(encode_lambda(1.00004)[0..2], 10000u16.to_be_bytes());
        assert_eq!(encode_status(&commands(State::Off, None), 12.06)[4], 121);
    }

    #[test]
    fn can_001_identifier_follows_unit_number() {
        assert_eq!(frame_id(1), Some(0x180));
        assert_eq!(frame_id(16), Some(0x18F));
        assert_eq!(frame_id(0), None);
        assert_eq!(frame_id(17), None);
    }

    #[test]
    fn can_009_encodes_oxygen() {
        assert_eq!(encode_lambda(2.0)[2..4], 10475i16.to_be_bytes());

        for lambda in [0.8, 1.0] {
            assert_eq!(encode_lambda(lambda)[2..4], [0, 0]);
        }

        let data = encode_status(&commands(State::Ramp, None), 12.0);
        assert_eq!(data[2..4], [0, 0]);
    }

    #[test]
    fn can_010_lsu49_bit_is_always_set() {
        for lambda in [None, Some(1.0)] {
            let data = encode_status(&commands(State::Off, lambda), 12.0);

            assert_eq!(data[6] & 0x02, 0x02);
        }
    }

    #[test]
    fn can_003_encodes_whole_frame() {
        assert_eq!(
            encode_lambda(1.304),
            [0x32, 0xF0, 0x13, 0x14, 0x78, 0, 0x82, 0]
        );
    }
}
