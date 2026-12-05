use crate::heater::{self, Fault, Heater, Input, State};
use crate::pump::Pump;

pub struct Readings {
    pub enable: bool,
    pub battery_volts: f32,
    pub ri_ohms: f32,
    pub nernst_volts: f32,
}

pub struct Commands {
    pub state: State,
    pub heater_duty: f32,
    pub pump_ma: f32,
    pub lambda: Option<f32>,
}

pub struct Controller {
    heater: Heater,
    pump: Pump,
}

impl Controller {
    pub fn new() -> Self {
        Self {
            heater: Heater::new(),
            pump: Pump::new(),
        }
    }

    pub fn after_watchdog_reset() -> Self {
        Self {
            heater: Heater::with_fault(Fault::Watchdog),
            ..Self::new()
        }
    }

    pub fn update(&mut self, readings: Readings, dt: f32) -> Commands {
        let input = Input {
            enable: readings.enable,
            battery_volts: readings.battery_volts,
            ri_ohms: readings.ri_ohms,
        };
        let effective_volts = self.heater.update(input, dt);
        let duty = heater::duty(effective_volts, readings.battery_volts);
        let pump_state = if heater::battery_ok(readings.battery_volts) {
            self.heater.state()
        } else {
            State::Off
        };
        let output = self.pump.update(pump_state, readings.nernst_volts, dt);

        Commands {
            state: self.heater.state(),
            heater_duty: duty,
            pump_ma: output.pump_ma,
            lambda: output.lambda,
        }
    }
}

impl Default for Controller {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLD: f32 = 1000.0;
    const HOT: f32 = 300.0;

    fn readings(battery_volts: f32, ri_ohms: f32) -> Readings {
        Readings {
            enable: true,
            battery_volts,
            ri_ohms,
            nernst_volts: 0.45,
        }
    }

    fn closed_loop() -> Controller {
        let mut controller = Controller::new();
        for _ in 0..6 {
            controller.update(readings(12.0, COLD), 1.0);
        }
        let commands = controller.update(readings(12.0, HOT), 1.0);
        assert_eq!(commands.state, State::ClosedLoop);
        controller
    }

    fn settle(controller: &mut Controller, needed_ma: f32) -> Commands {
        let mut commands = controller.update(readings(12.0, HOT), 0.001);
        for _ in 0..1000 {
            let nernst_volts = 0.45 + 0.2 * (commands.pump_ma - needed_ma);
            commands = controller.update(
                Readings {
                    nernst_volts,
                    ..readings(12.0, HOT)
                },
                0.001,
            );
        }
        commands
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-3,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_outputs_off(commands: &Commands) {
        assert_eq!(commands.heater_duty, 0.0);
        assert_eq!(commands.pump_ma, 0.0);
        assert_eq!(commands.lambda, None);
    }

    #[test]
    fn gen_001_disabled_turns_everything_off() {
        let commands = Controller::new().update(
            Readings {
                enable: false,
                ..readings(12.0, COLD)
            },
            1.0,
        );

        assert_eq!(commands.state, State::Off);
        assert_outputs_off(&commands);
    }

    #[test]
    fn htr_001_first_enabled_call_starts_condensation() {
        let commands = Controller::new().update(readings(12.0, COLD), 1.0);

        assert_eq!(commands.state, State::Condensation);
        assert_close(commands.heater_duty, 0.015625);
        assert_eq!(commands.pump_ma, 0.0);
        assert_eq!(commands.lambda, None);
    }

    #[test]
    fn htr_012_closed_loop_sets_heater_duty() {
        let commands = closed_loop().update(readings(12.0, HOT), 0.001);

        assert_close(commands.heater_duty, 0.390625);
    }

    #[test]
    fn pmp_004_closed_loop_reports_lambda() {
        let commands = settle(&mut closed_loop(), 0.5);

        assert_close(commands.pump_ma, 0.5);
        assert_close(commands.lambda.unwrap(), 1.304);
    }

    #[test]
    fn pwr_001_battery_dip_turns_outputs_off_but_keeps_state() {
        let mut controller = closed_loop();
        settle(&mut controller, 0.5);

        let commands = controller.update(readings(8.0, HOT), 0.001);

        assert_eq!(commands.state, State::ClosedLoop);
        assert_outputs_off(&commands);
    }

    #[test]
    fn gen_006_lasting_battery_dip_reports_fault() {
        let commands = closed_loop().update(readings(8.0, HOT), 1.0);

        assert_eq!(commands.state, State::Fault(Fault::Battery));
        assert_outputs_off(&commands);
    }

    #[test]
    fn htr_011_sensor_fault_turns_everything_off() {
        let mut controller = closed_loop();
        settle(&mut controller, 0.5);

        let commands = controller.update(readings(12.0, f32::INFINITY), 0.001);

        assert_eq!(commands.state, State::Fault(Fault::BadSensor));
        assert_outputs_off(&commands);
    }

    #[test]
    fn gen_001_disabling_in_closed_loop_turns_everything_off() {
        let mut controller = closed_loop();
        settle(&mut controller, 0.5);

        let commands = controller.update(
            Readings {
                enable: false,
                ..readings(12.0, HOT)
            },
            0.001,
        );

        assert_eq!(commands.state, State::Off);
        assert_outputs_off(&commands);
    }

    #[test]
    fn gen_007_after_watchdog_reset_keeps_outputs_off() {
        let commands = Controller::after_watchdog_reset().update(readings(12.0, HOT), 1.0);

        assert_eq!(commands.state, State::Fault(Fault::Watchdog));
        assert_outputs_off(&commands);
    }
}
