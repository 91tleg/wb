use crate::pid::Pid;

const BATTERY_MIN_VOLTS: f32 = 9.0;
const BATTERY_MAX_VOLTS: f32 = 16.0;
const CONDENSATION_VOLTS: f32 = 2.0;
const CONDENSATION_SECS: f32 = 5.0;
const RAMP_START_VOLTS: f32 = 8.5;
const RAMP_VOLTS_PER_SEC: f32 = 0.4;
const RAMP_MAX_VOLTS: f32 = 13.0;
const RAMP_TIMEOUT_SECS: f32 = 30.0;
const TARGET_RI_OHMS: f32 = 300.0;
const CLOSED_LOOP_VOLTS: f32 = 7.5;
const KP: f32 = 0.02;
const KI: f32 = 0.01;
const KD: f32 = 0.0;
const MAX_CORRECTION_VOLTS: f32 = 4.0;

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
    if !(BATTERY_MIN_VOLTS..=BATTERY_MAX_VOLTS).contains(&input.battery_volts) {
        return Some(Fault::Battery);
    }

    if input.ri_ohms.is_nan() || input.ri_ohms <= 0.0 {
        return Some(Fault::BadSensor);
    }

    None
}

pub fn duty(effective_volts: f32, battery_volts: f32) -> f32 {
    if !effective_volts.is_finite()
        || effective_volts <= 0.0
        || !battery_volts.is_finite()
        || battery_volts <= 0.0
    {
        return 0.0;
    }

    let x = effective_volts / battery_volts;
    let duty = x * x;

    duty.clamp(0.0, 1.0)
}

pub struct Heater {
    state: State,
    elapsed: f32,
    pid: Pid,
}

impl Heater {
    pub fn new() -> Self {
        Self {
            state: State::Off,
            elapsed: 0.0,
            pid: Pid::new(KP, KI, KD, -MAX_CORRECTION_VOLTS, MAX_CORRECTION_VOLTS),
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
                CONDENSATION_VOLTS
            }
            State::Condensation => {
                self.elapsed += dt;
                if self.elapsed >= CONDENSATION_SECS {
                    self.state = State::Ramp;
                    self.elapsed = 0.0;
                    RAMP_START_VOLTS
                } else {
                    CONDENSATION_VOLTS
                }
            }
            State::Ramp => {
                self.elapsed += dt;
                if input.ri_ohms <= TARGET_RI_OHMS {
                    self.pid.reset();
                    self.state = State::ClosedLoop;
                    CLOSED_LOOP_VOLTS
                } else if self.elapsed >= RAMP_TIMEOUT_SECS {
                    self.state = State::Fault(Fault::Timeout);
                    0.0
                } else {
                    (RAMP_START_VOLTS + RAMP_VOLTS_PER_SEC * self.elapsed).min(RAMP_MAX_VOLTS)
                }
            }
            State::ClosedLoop => {
                let correction = self.pid.update(-TARGET_RI_OHMS, -input.ri_ohms, dt);
                CLOSED_LOOP_VOLTS + correction
            }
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

        for _ in 0..100 {
            assert_close(heater.update(input(12.0, HOT), 1.0), 7.5);
        }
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

    #[test]
    fn closed_loop_corrects_toward_target() {
        for (ri, expected) in [(350.0, 9.0), (250.0, 6.0)] {
            let mut heater = Heater::new();
            run(&mut heater, 6);
            heater.update(input(12.0, HOT), 1.0);

            assert_close(heater.update(input(12.0, ri), 1.0), expected);
        }
    }

    #[test]
    fn duty_scales_with_voltage_squared() {
        assert_close(duty(6.0, 12.0), 0.25);
    }
}
