use crate::heater::State;
use crate::lambda;
use crate::pid::Pid;

const NERNST_TARGET_VOLTS: f32 = 0.45;
const SETTLE_WINDOW_VOLTS: f32 = 0.02;
const SETTLE_SECS: f32 = 0.1;
const PUMP_MIN_MA: f32 = -2.0;
const PUMP_MAX_MA: f32 = 2.25;
const KP: f32 = 1.0;
const KI: f32 = 100.0;
const KD: f32 = 0.0;

pub struct Output {
    pub pump_ma: f32,
    pub lambda: Option<f32>,
}

pub struct Pump {
    pid: Pid,
    settled_secs: f32,
}

impl Pump {
    pub fn new() -> Self {
        Self {
            pid: Pid::new(KP, KI, KD, PUMP_MIN_MA, PUMP_MAX_MA),
            settled_secs: 0.0,
        }
    }

    pub fn update(&mut self, heater: State, nernst_volts: f32, dt: f32) -> Output {
        if heater != State::ClosedLoop || !nernst_volts.is_finite() {
            self.pid.reset();
            self.settled_secs = 0.0;
            return Output {
                pump_ma: 0.0,
                lambda: None,
            };
        }

        let pump_ma = self.pid.update(NERNST_TARGET_VOLTS, nernst_volts, dt);
        if (nernst_volts - NERNST_TARGET_VOLTS).abs() <= SETTLE_WINDOW_VOLTS {
            self.settled_secs += dt;
        } else {
            self.settled_secs = 0.0;
        }

        let lambda = if self.settled_secs >= SETTLE_SECS {
            lambda::from_pump_current(pump_ma)
        } else {
            None
        };

        Output { pump_ma, lambda }
    }
}

impl Default for Pump {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT_SECS: f32 = 0.001;

    fn nernst(pump_ma: f32, needed_ma: f32) -> f32 {
        0.45 + 0.2 * (pump_ma - needed_ma)
    }

    fn settle(pump: &mut Pump, needed_ma: f32) -> Output {
        let mut output = Output {
            pump_ma: 0.0,
            lambda: None,
        };
        for _ in 0..1000 {
            let volts = nernst(output.pump_ma, needed_ma);
            output = pump.update(State::ClosedLoop, volts, DT_SECS);
        }
        output
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-3,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_off(output: Output) {
        assert_eq!(output.pump_ma, 0.0);
        assert_eq!(output.lambda, None);
    }

    #[test]
    fn pmp_004_settles_on_needed_current_and_reports_lambda() {
        for (needed_ma, lambda) in [(0.5, 1.304), (-0.8, 0.822), (0.0, 1.003)] {
            let output = settle(&mut Pump::new(), needed_ma);

            assert_close(output.pump_ma, needed_ma);
            assert_close(output.lambda.unwrap(), lambda);
        }
    }

    #[test]
    fn pmp_003_saturates_without_reporting_lambda() {
        for (needed_ma, limit) in [(3.0, PUMP_MAX_MA), (-3.0, PUMP_MIN_MA)] {
            let output = settle(&mut Pump::new(), needed_ma);

            assert_close(output.pump_ma, limit);
            assert_eq!(output.lambda, None);
        }
    }

    #[test]
    fn lam_001_lambda_waits_for_settle_time() {
        let mut pump = Pump::new();

        let first = pump.update(State::ClosedLoop, 0.45, 0.05);
        assert_eq!(first.lambda, None);

        let second = pump.update(State::ClosedLoop, 0.45, 0.05);
        assert!(second.lambda.is_some());
    }

    #[test]
    fn lam_001_leaving_window_restarts_settle_time() {
        let mut pump = Pump::new();

        pump.update(State::ClosedLoop, 0.45, 0.05);
        pump.update(State::ClosedLoop, 0.6, 0.05);
        let output = pump.update(State::ClosedLoop, 0.45, 0.05);

        assert_eq!(output.lambda, None);
    }

    #[test]
    fn pmp_001_off_unless_heater_is_in_closed_loop() {
        for state in [State::Off, State::Condensation, State::Ramp] {
            assert_off(Pump::new().update(state, 0.3, DT_SECS));
        }
    }

    #[test]
    fn pmp_001_leaving_closed_loop_resets_controller() {
        let mut pump = Pump::new();
        settle(&mut pump, 0.5);

        assert_off(pump.update(State::Ramp, 0.45, DT_SECS));

        let output = pump.update(State::ClosedLoop, 0.45, DT_SECS);
        assert_off(output);
    }

    #[test]
    fn pmp_002_invalid_voltage_turns_pump_off() {
        for volts in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut pump = Pump::new();
            settle(&mut pump, 0.5);

            assert_off(pump.update(State::ClosedLoop, volts, DT_SECS));
        }
    }

    #[test]
    fn lam_001_settle_window_is_20_millivolts() {
        for (volts, settled) in [(0.431, true), (0.469, true), (0.429, false), (0.471, false)] {
            let output = Pump::new().update(State::ClosedLoop, volts, SETTLE_SECS);

            assert_eq!(output.lambda.is_some(), settled, "{volts} V");
        }
    }
}
