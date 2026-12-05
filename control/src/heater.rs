use crate::pid::Pid;

const BATTERY_MIN_VOLTS: f32 = 10.8;
const BATTERY_MAX_VOLTS: f32 = 16.5;
const CONDENSATION_VOLTS: f32 = 1.5;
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
const OVERHEAT_RI_OHMS: f32 = 200.0;
const OVERHEAT_SECS: f32 = 1.0;
const LOST_HEAT_RI_OHMS: f32 = 450.0;
const LOST_HEAT_SECS: f32 = 5.0;
const BATTERY_BAD_SECS: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    Battery,
    BadSensor,
    Timeout,
    Overheat,
    LostHeat,
    Watchdog,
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
    if !battery_ok(input.battery_volts) {
        return Some(Fault::Battery);
    }

    if !input.ri_ohms.is_finite() || input.ri_ohms <= 0.0 {
        return Some(Fault::BadSensor);
    }

    None
}

pub fn battery_ok(volts: f32) -> bool {
    (BATTERY_MIN_VOLTS..=BATTERY_MAX_VOLTS).contains(&volts)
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
    overheat_secs: f32,
    lost_heat_secs: f32,
    battery_bad_secs: f32,
    pid: Pid,
}

impl Heater {
    pub fn new() -> Self {
        Self {
            state: State::Off,
            elapsed: 0.0,
            overheat_secs: 0.0,
            lost_heat_secs: 0.0,
            battery_bad_secs: 0.0,
            pid: Pid::new(KP, KI, KD, -MAX_CORRECTION_VOLTS, MAX_CORRECTION_VOLTS),
        }
    }

    pub(crate) fn with_fault(fault: Fault) -> Self {
        Self {
            state: State::Fault(fault),
            ..Self::new()
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn update(&mut self, input: Input, dt: f32) -> f32 {
        if !input.enable {
            self.state = State::Off;
            self.battery_bad_secs = 0.0;
            return 0.0;
        }

        if let State::Fault(_) = self.state {
            return 0.0;
        }

        match check(&input) {
            Some(Fault::Battery) => {
                self.battery_bad_secs += dt;
                if self.battery_bad_secs >= BATTERY_BAD_SECS {
                    self.state = State::Fault(Fault::Battery);
                }
                return 0.0;
            }
            Some(fault) => {
                self.state = State::Fault(fault);
                return 0.0;
            }
            None => self.battery_bad_secs = 0.0,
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
                    self.overheat_secs = 0.0;
                    self.lost_heat_secs = 0.0;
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
                if input.ri_ohms < OVERHEAT_RI_OHMS {
                    self.overheat_secs += dt;
                } else {
                    self.overheat_secs = 0.0;
                }

                if input.ri_ohms > LOST_HEAT_RI_OHMS {
                    self.lost_heat_secs += dt;
                } else {
                    self.lost_heat_secs = 0.0;
                }

                if self.overheat_secs >= OVERHEAT_SECS {
                    self.state = State::Fault(Fault::Overheat);
                    0.0
                } else if self.lost_heat_secs >= LOST_HEAT_SECS {
                    self.state = State::Fault(Fault::LostHeat);
                    0.0
                } else {
                    let correction = self.pid.update(-TARGET_RI_OHMS, -input.ri_ohms, dt);
                    CLOSED_LOOP_VOLTS + correction
                }
            }
            State::Fault(_) => 0.0,
        }
    }
}

impl Default for Heater {
    fn default() -> Self {
        Self::new()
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
    fn pwr_001_check_accepts_good_input() {
        assert_eq!(check(&input(12.0, COLD)), None);
        assert_eq!(check(&input(10.8, COLD)), None);
        assert_eq!(check(&input(16.5, COLD)), None);
    }

    #[test]
    fn pwr_001_check_rejects_bad_battery() {
        for volts in [10.7, 16.6, f32::NAN] {
            assert_eq!(check(&input(volts, COLD)), Some(Fault::Battery));
        }
    }

    #[test]
    fn htr_011_check_rejects_bad_sensor() {
        for ri in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(check(&input(12.0, ri)), Some(Fault::BadSensor));
        }
    }

    #[test]
    fn htr_011_battery_fault_has_priority() {
        assert_eq!(check(&input(8.0, 0.0)), Some(Fault::Battery));
    }

    #[test]
    fn gen_001_starts_off() {
        assert_eq!(Heater::new().state(), State::Off);
    }

    #[test]
    fn htr_001_enable_starts_condensation() {
        let mut heater = Heater::new();

        assert_close(run(&mut heater, 1), 1.5);
        assert_eq!(heater.state(), State::Condensation);
    }

    #[test]
    fn htr_002_condensation_lasts_five_seconds() {
        let mut heater = Heater::new();

        assert_close(run(&mut heater, 5), 1.5);
        assert_eq!(heater.state(), State::Condensation);

        assert_close(run(&mut heater, 1), 8.5);
        assert_eq!(heater.state(), State::Ramp);
    }

    #[test]
    fn htr_003_ramp_rises_from_8_5_volts() {
        let mut heater = Heater::new();

        assert_close(run(&mut heater, 6), 8.5);
        assert_close(run(&mut heater, 1), 8.9);
        assert_close(run(&mut heater, 1), 9.3);
    }

    #[test]
    fn htr_004_ramp_is_capped_at_13_volts() {
        let mut heater = ramping();

        assert_close(run(&mut heater, 12), 13.0);
        assert_close(run(&mut heater, 10), 13.0);
    }

    #[test]
    fn htr_006_ramp_times_out_after_30_seconds() {
        let mut heater = ramping();

        run(&mut heater, 29);
        assert_eq!(heater.state(), State::Ramp);

        assert_close(run(&mut heater, 1), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::Timeout));
    }

    #[test]
    fn htr_005_hot_sensor_enters_closed_loop() {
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
    fn htr_015_only_one_transition_per_call() {
        let mut heater = Heater::new();

        heater.update(input(12.0, HOT), 100.0);
        assert_eq!(heater.state(), State::Condensation);

        heater.update(input(12.0, HOT), 100.0);
        assert_eq!(heater.state(), State::Ramp);
    }

    #[test]
    fn pwr_002_fault_turns_heater_off() {
        let mut heater = Heater::new();
        run(&mut heater, 6);

        assert_close(heater.update(input(8.0, COLD), 1.0), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::Battery));
    }

    #[test]
    fn gen_002_fault_stays_latched() {
        let mut heater = Heater::new();
        heater.update(input(12.0, 0.0), 1.0);

        assert_close(run(&mut heater, 10), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::BadSensor));

        heater.update(input(8.0, COLD), 1.0);
        assert_eq!(heater.state(), State::Fault(Fault::BadSensor));
    }

    #[test]
    fn gen_003_disable_clears_fault() {
        let mut heater = Heater::new();
        heater.update(input(8.0, COLD), 1.0);

        assert_close(heater.update(disabled(), 1.0), 0.0);
        assert_eq!(heater.state(), State::Off);

        assert_close(run(&mut heater, 1), 1.5);
        assert_eq!(heater.state(), State::Condensation);
    }

    #[test]
    fn gen_003_disable_restarts_timers() {
        let mut heater = Heater::new();
        run(&mut heater, 4);
        heater.update(disabled(), 1.0);

        run(&mut heater, 5);
        assert_eq!(heater.state(), State::Condensation);

        run(&mut heater, 1);
        assert_eq!(heater.state(), State::Ramp);
    }

    #[test]
    fn htr_007_closed_loop_corrects_toward_target() {
        for (ri, expected) in [(350.0, 9.0), (250.0, 6.0)] {
            let mut heater = Heater::new();
            run(&mut heater, 6);
            heater.update(input(12.0, HOT), 1.0);

            assert_close(heater.update(input(12.0, ri), 1.0), expected);
        }
    }

    #[test]
    fn htr_012_duty_scales_with_voltage_squared() {
        assert_close(duty(6.0, 12.0), 0.25);
    }

    fn closed_loop() -> Heater {
        let mut heater = Heater::new();
        run(&mut heater, 6);
        heater.update(input(12.0, HOT), 1.0);
        assert_eq!(heater.state(), State::ClosedLoop);
        heater
    }

    fn feed(heater: &mut Heater, ri_ohms: f32, calls: u32, dt: f32) -> f32 {
        let mut volts = 0.0;
        for _ in 0..calls {
            volts = heater.update(input(12.0, ri_ohms), dt);
        }
        volts
    }

    #[test]
    fn htr_010_lost_heat_trips_after_five_seconds() {
        let mut heater = closed_loop();

        feed(&mut heater, 500.0, 4, 1.0);
        assert_eq!(heater.state(), State::ClosedLoop);

        assert_close(feed(&mut heater, 500.0, 1, 1.0), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::LostHeat));
    }

    #[test]
    fn htr_010_lost_heat_timer_restarts_on_recovery() {
        let mut heater = closed_loop();

        feed(&mut heater, 500.0, 4, 1.0);
        feed(&mut heater, HOT, 1, 1.0);
        feed(&mut heater, 500.0, 4, 1.0);

        assert_eq!(heater.state(), State::ClosedLoop);
    }

    #[test]
    fn htr_009_overheat_trips_after_one_second() {
        let mut heater = closed_loop();

        feed(&mut heater, 150.0, 1, 0.5);
        assert_eq!(heater.state(), State::ClosedLoop);

        assert_close(feed(&mut heater, 150.0, 1, 0.5), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::Overheat));
    }

    #[test]
    fn htr_009_overheat_timer_restarts_on_recovery() {
        let mut heater = closed_loop();

        feed(&mut heater, 150.0, 1, 0.5);
        feed(&mut heater, HOT, 1, 0.5);
        feed(&mut heater, 150.0, 1, 0.5);

        assert_eq!(heater.state(), State::ClosedLoop);
    }

    #[test]
    fn htr_010_protection_timers_restart_on_reentry() {
        let mut heater = closed_loop();
        feed(&mut heater, 500.0, 4, 1.0);
        heater.update(disabled(), 1.0);

        run(&mut heater, 6);
        feed(&mut heater, HOT, 1, 1.0);
        feed(&mut heater, 500.0, 4, 1.0);

        assert_eq!(heater.state(), State::ClosedLoop);
    }

    #[test]
    fn htr_011_infinite_ri_is_a_sensor_fault() {
        let mut heater = closed_loop();

        feed(&mut heater, f32::INFINITY, 1, 0.5);

        assert_eq!(heater.state(), State::Fault(Fault::BadSensor));
    }

    fn ramping() -> Heater {
        let mut heater = Heater::new();
        run(&mut heater, 6);
        assert_eq!(heater.state(), State::Ramp);
        heater
    }

    #[test]
    fn pwr_001_short_battery_dip_turns_output_off_without_fault() {
        let mut heater = ramping();

        assert_close(heater.update(input(8.0, COLD), 0.25), 0.0);
        assert_eq!(heater.state(), State::Ramp);
    }

    #[test]
    fn pwr_002_lasting_battery_dip_faults() {
        let mut heater = ramping();

        heater.update(input(8.0, COLD), 0.25);
        heater.update(input(8.0, COLD), 0.25);

        assert_eq!(heater.state(), State::Fault(Fault::Battery));
    }

    #[test]
    fn pwr_002_battery_timer_restarts_on_recovery() {
        let mut heater = ramping();

        heater.update(input(8.0, COLD), 0.25);
        heater.update(input(12.0, COLD), 0.25);
        heater.update(input(8.0, COLD), 0.25);

        assert_eq!(heater.state(), State::Ramp);
    }

    #[test]
    fn pwr_002_disable_restarts_battery_timer() {
        let mut heater = ramping();

        heater.update(input(8.0, COLD), 0.25);
        heater.update(disabled(), 0.25);
        heater.update(input(8.0, COLD), 0.25);

        assert_eq!(heater.state(), State::Off);
    }

    #[test]
    fn pwr_003_battery_dip_pauses_state_timers() {
        let mut heater = ramping();

        heater.update(input(8.0, COLD), 0.25);

        assert_close(heater.update(input(12.0, COLD), 0.25), 8.6);
    }

    #[test]
    fn htr_008_closed_loop_voltage_is_limited() {
        for (ri, expected) in [(1000.0, 11.5), (1.0, 3.5)] {
            let mut heater = closed_loop();

            assert_close(feed(&mut heater, ri, 1, 0.001), expected);
        }
    }

    #[test]
    fn htr_009_no_overheat_at_200_ohms() {
        let mut heater = closed_loop();

        feed(&mut heater, 200.0, 10, 0.5);

        assert_eq!(heater.state(), State::ClosedLoop);
    }

    #[test]
    fn htr_010_no_lost_heat_at_450_ohms() {
        let mut heater = closed_loop();

        feed(&mut heater, 450.0, 10, 1.0);

        assert_eq!(heater.state(), State::ClosedLoop);
    }

    #[test]
    fn htr_012_duty_is_limited_to_one() {
        assert_eq!(duty(13.0, 12.0), 1.0);
    }

    #[test]
    fn htr_013_invalid_voltage_gives_zero_duty() {
        for volts in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(duty(volts, 12.0), 0.0);
            assert_eq!(duty(6.0, volts), 0.0);
        }
    }

    #[test]
    fn gen_002_every_fault_stays_latched() {
        let mut timeout = ramping();
        run(&mut timeout, 30);

        let mut overheat = closed_loop();
        feed(&mut overheat, 150.0, 1, 1.0);

        let mut lost_heat = closed_loop();
        feed(&mut lost_heat, 500.0, 5, 1.0);

        let mut battery = ramping();
        battery.update(input(8.0, COLD), 0.5);

        for (mut heater, fault) in [
            (timeout, Fault::Timeout),
            (overheat, Fault::Overheat),
            (lost_heat, Fault::LostHeat),
            (battery, Fault::Battery),
        ] {
            assert_eq!(heater.state(), State::Fault(fault));
            assert_close(heater.update(input(12.0, HOT), 1.0), 0.0);
            assert_eq!(heater.state(), State::Fault(fault));
        }
    }

    #[test]
    fn gen_007_starts_in_watchdog_fault() {
        let heater = Heater::with_fault(Fault::Watchdog);
        assert_eq!(heater.state(), State::Fault(Fault::Watchdog));
    }

    #[test]
    fn gen_007_stays_off_while_enabled() {
        let mut heater = Heater::with_fault(Fault::Watchdog);

        assert_close(heater.update(input(12.0, COLD), 1.0), 0.0);
        assert_eq!(heater.state(), State::Fault(Fault::Watchdog));
    }

    #[test]
    fn gen_007_disable_clears_watchdog_fault() {
        let mut heater = Heater::with_fault(Fault::Watchdog);

        heater.update(disabled(), 1.0);

        assert_eq!(heater.state(), State::Off);
    }
}
