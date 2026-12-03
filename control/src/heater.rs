#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    Battery,
    BadSensor,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Off,
    Condensation,
    Ramp,
    ClosedLoop,
    Fault(Fault),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    pub enable: bool,
    pub battery_volts: f32,
    pub ri_ohms: f32,
}

fn check(input: &Input) -> Option<Fault> {
    if !(9.0..=16.0).contains(&input.battery_volts) {
        return Some(Fault::Battery);
    }

    if input.ri_ohms.is_nan() || input.ri_ohms <= 0.0 {
        return Some(Fault::BadSensor);
    }

    None
}

pub struct Heater {
    state: State,
    elapsed: f32,
}

impl Heater {
    pub fn new() -> Self {
        Self {
            state: State::Off,
            elapsed: 0.0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn update(&mut self, input: Input, dt: f32) -> f32 {
        if !input.enable {
            self.state = State::Off;
            return 0.0;
        }

        if let State::Fault(_) = self.state {
            return 0.0;
        }

        if let Some(fault) = check(&input) {
            self.state = State::Fault(fault);
            return 0.0;
        }

        match self.state {
            State::Off => {
                self.state = State::Condensation;
                self.elapsed = 0.0;
                2.0
            }
            State::Condensation => {
                self.elapsed += dt;
                if self.elapsed >= 5.0 {
                    self.state = State::Ramp;
                    self.elapsed = 0.0;
                    8.5
                } else {
                    2.0
                }
            }
            State::Ramp => {
                self.elapsed += dt;
                if input.ri_ohms <= 300.0 {
                    self.state = State::ClosedLoop;
                    7.5
                } else if self.elapsed >= 30.0 {
                    self.state = State::Fault(Fault::Timeout);
                    0.0
                } else {
                    (8.5 + 0.4 * self.elapsed).min(13.0)
                }
            }
            State::ClosedLoop => 7.5,
            State::Fault(_) => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLD: f32 = 1000.0;
    const HOT: f32 = 300.0;

    fn input(battery_volts: f32, ri_ohms: f32) -> Input {
        Input {
            enable: true,
            battery_volts,
            ri_ohms,
        }
    }

    fn disabled() -> Input {
        Input {
            enable: false,
            battery_volts: 12.0,
            ri_ohms: COLD,
        }
    }

    fn run(heater: &mut Heater, calls: u32) -> f32 {
        let mut volts = 0.0;
        for _ in 0..calls {
            volts = heater.update(input(12.0, COLD), 1.0);
        }
        volts
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn check_accepts_good_input() {
        assert_eq!(check(&input(12.0, COLD)), None);
        assert_eq!(check(&input(9.0, COLD)), None);
        assert_eq!(check(&input(16.0, COLD)), None);
    }

    #[test]
    fn check_rejects_bad_battery() {
        for volts in [8.9, 16.1, f32::NAN] {
            assert_eq!(check(&input(volts, COLD)), Some(Fault::Battery));
        }
    }

    #[test]
    fn check_rejects_bad_sensor() {
        for ri in [0.0, -1.0, f32::NAN] {
            assert_eq!(check(&input(12.0, ri)), Some(Fault::BadSensor));
        }
    }

    #[test]
    fn battery_fault_has_priority() {
        assert_eq!(check(&input(8.0, 0.0)), Some(Fault::Battery));
    }

    #[test]
    fn starts_off() {
        assert_eq!(Heater::new().state(), State::Off);
    }

    #[test]
    fn follows_warm_up_example() {
        let mut heater = Heater::new();

        assert_close(run(&mut heater, 1), 2.0);
        assert_eq!(heater.state(), State::Condensation);

        assert_close(run(&mut heater, 4), 2.0);
        assert_eq!(heater.state(), State::Condensation);

        assert_close(run(&mut heater, 1), 8.5);
        assert_eq!(heater.state(), State::Ramp);

        assert_close(run(&mut heater, 1), 8.9);

        assert_close(run(&mut heater, 11), 13.0);
        assert_eq!(heater.state(), State::Ramp);

        run(&mut heater, 17);
        assert_eq!(heater.state(), State::Ramp);

        assert_close(run(&mut heater, 1), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::Timeout));
    }

    #[test]
    fn hot_sensor_enters_closed_loop() {
        let mut heater = Heater::new();
        run(&mut heater, 6);

        assert_close(heater.update(input(12.0, HOT), 1.0), 7.5);
        assert_eq!(heater.state(), State::ClosedLoop);

        assert_close(run(&mut heater, 100), 7.5);
        assert_eq!(heater.state(), State::ClosedLoop);
    }

    #[test]
    fn only_one_transition_per_call() {
        let mut heater = Heater::new();

        heater.update(input(12.0, HOT), 100.0);
        assert_eq!(heater.state(), State::Condensation);

        heater.update(input(12.0, HOT), 100.0);
        assert_eq!(heater.state(), State::Ramp);
    }

    #[test]
    fn fault_turns_heater_off() {
        let mut heater = Heater::new();
        run(&mut heater, 6);

        assert_close(heater.update(input(8.0, COLD), 1.0), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::Battery));
    }

    #[test]
    fn fault_stays_latched() {
        let mut heater = Heater::new();
        heater.update(input(12.0, 0.0), 1.0);

        assert_close(run(&mut heater, 10), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::BadSensor));

        heater.update(input(8.0, COLD), 1.0);
        assert_eq!(heater.state(), State::Fault(Fault::BadSensor));
    }

    #[test]
    fn disable_clears_fault() {
        let mut heater = Heater::new();
        heater.update(input(8.0, COLD), 1.0);

        assert_close(heater.update(disabled(), 1.0), 0.0);
        assert_eq!(heater.state(), State::Off);

        assert_close(run(&mut heater, 1), 2.0);
        assert_eq!(heater.state(), State::Condensation);
    }

    #[test]
    fn disable_restarts_timers() {
        let mut heater = Heater::new();
        run(&mut heater, 4);
        heater.update(disabled(), 1.0);

        run(&mut heater, 5);
        assert_eq!(heater.state(), State::Condensation);

        run(&mut heater, 1);
        assert_eq!(heater.state(), State::Ramp);
    }
}
