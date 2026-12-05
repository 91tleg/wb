use control::controller::{Commands, Controller, Readings};
use control::heater::{Fault, State};
use sim::Sensor;

const DT_SECS: f32 = 0.001;
const BATTERY_VOLTS: f32 = 12.0;

fn tick_with(
    controller: &mut Controller,
    sensor: &mut Sensor,
    battery_volts: f32,
    forced_duty: Option<f32>,
) -> Commands {
    let readings = Readings {
        enable: true,
        battery_volts,
        ri_ohms: sensor.ri_ohms(),
        nernst_volts: sensor.nernst_volts(),
    };

    let commands = controller.update(readings, DT_SECS);

    let duty = forced_duty.unwrap_or(commands.heater_duty);
    sensor.step(duty, battery_volts, commands.pump_ma, DT_SECS);

    commands
}

fn tick(controller: &mut Controller, sensor: &mut Sensor) -> Commands {
    tick_with(controller, sensor, BATTERY_VOLTS, None)
}

fn run_with(
    controller: &mut Controller,
    sensor: &mut Sensor,
    ticks: u32,
    battery_volts: f32,
    forced_duty: Option<f32>,
) -> Commands {
    for _ in 1..ticks {
        tick_with(controller, sensor, battery_volts, forced_duty);
    }
    tick_with(controller, sensor, battery_volts, forced_duty)
}

fn run(controller: &mut Controller, sensor: &mut Sensor, ticks: u32) -> Commands {
    run_with(controller, sensor, ticks, BATTERY_VOLTS, None)
}

fn closed_loop() -> (Controller, Sensor) {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    let commands = run(&mut controller, &mut sensor, 30_000);
    assert_eq!(commands.state, State::ClosedLoop);

    (controller, sensor)
}

fn heater_volts(commands: &Commands, battery_volts: f32) -> f32 {
    commands.heater_duty.sqrt() * battery_volts
}

fn assert_outputs_off(commands: &Commands) {
    assert_eq!(commands.heater_duty, 0.0);
    assert_eq!(commands.pump_ma, 0.0);
    assert_eq!(commands.lambda, None);
}

#[test]
fn htr_001_enable_applies_condensation_voltage() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    let commands = tick(&mut controller, &mut sensor);

    assert_eq!(commands.state, State::Condensation);
    assert!((heater_volts(&commands, BATTERY_VOLTS) - 1.5).abs() < 0.001);
}

#[test]
fn htr_002_ramp_starts_after_5_seconds() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    let commands = run(&mut controller, &mut sensor, 4_900);
    assert_eq!(commands.state, State::Condensation);

    let commands = run(&mut controller, &mut sensor, 200);
    assert_eq!(commands.state, State::Ramp);
}

#[test]
fn htr_003_ramp_rises_from_8_5_volts() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    let mut commands = tick(&mut controller, &mut sensor);
    while commands.state == State::Condensation {
        commands = tick(&mut controller, &mut sensor);
    }
    assert_eq!(commands.state, State::Ramp);
    let start = heater_volts(&commands, BATTERY_VOLTS);

    let commands = run(&mut controller, &mut sensor, 1_000);
    let rise = heater_volts(&commands, BATTERY_VOLTS) - start;

    assert!((start - 8.5).abs() < 0.001, "start {start}");
    assert!(rise > 0.0 && rise <= 0.4 * 1.01, "rise {rise}");
}

#[test]
fn htr_004_never_exceeds_13_volts() {
    let battery_volts = 16.5;
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();
    let mut highest: f32 = 0.0;

    for _ in 0..36_000 {
        let commands = tick_with(&mut controller, &mut sensor, battery_volts, Some(0.0));
        highest = highest.max(heater_volts(&commands, battery_volts));
    }

    assert!((highest - 13.0).abs() < 0.001, "highest {highest}");
}

#[test]
fn htr_005_closed_loop_starts_at_300_ohms() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    for _ in 0..30_000 {
        let ri = sensor.ri_ohms();
        let commands = tick(&mut controller, &mut sensor);

        if commands.state == State::ClosedLoop {
            assert!(ri <= 300.0, "entered at {ri}");
            return;
        }
        assert!(ri > 300.0, "still {:?} at {ri}", commands.state);
    }

    panic!("closed loop not reached");
}

#[test]
fn htr_006_cold_sensor_times_out() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    let commands = run_with(
        &mut controller,
        &mut sensor,
        36_000,
        BATTERY_VOLTS,
        Some(0.0),
    );

    assert_eq!(commands.state, State::Fault(Fault::Timeout));
    assert_outputs_off(&commands);
}

#[test]
fn htr_007_holds_ri_at_300_ohms() {
    let (_, sensor) = closed_loop();

    let ri = sensor.ri_ohms();

    assert!((ri - 300.0).abs() < 1.0, "ri {ri}");
}

#[test]
fn htr_008_closed_loop_voltage_stays_in_limits() {
    let (mut controller, mut sensor) = closed_loop();
    let mut highest: f32 = 0.0;

    for _ in 0..3_000 {
        let commands = tick_with(&mut controller, &mut sensor, BATTERY_VOLTS, Some(0.0));
        assert_eq!(commands.state, State::ClosedLoop);

        let volts = heater_volts(&commands, BATTERY_VOLTS);
        assert!((3.499..=11.501).contains(&volts), "volts {volts}");
        highest = highest.max(volts);
    }

    assert!((highest - 11.5).abs() < 0.001, "highest {highest}");
}

#[test]
fn htr_009_overheat_when_heater_sticks_on() {
    let (mut controller, mut sensor) = closed_loop();

    let commands = run_with(
        &mut controller,
        &mut sensor,
        3_000,
        BATTERY_VOLTS,
        Some(1.0),
    );

    assert_eq!(commands.state, State::Fault(Fault::Overheat));
    assert_outputs_off(&commands);
}

#[test]
fn htr_010_lost_heat_after_heater_fails() {
    let (mut controller, mut sensor) = closed_loop();

    let commands = run_with(
        &mut controller,
        &mut sensor,
        7_000,
        BATTERY_VOLTS,
        Some(0.0),
    );

    assert_eq!(commands.state, State::Fault(Fault::LostHeat));
    assert_outputs_off(&commands);
}

#[test]
fn htr_012_warms_up_across_battery_range() {
    for battery_volts in [10.8, 16.5] {
        let mut controller = Controller::new();
        let mut sensor = Sensor::new();

        let commands = run_with(&mut controller, &mut sensor, 30_000, battery_volts, None);

        assert_eq!(commands.state, State::ClosedLoop, "{battery_volts} V");
        let ri = sensor.ri_ohms();
        assert!((ri - 300.0).abs() < 1.0, "{battery_volts} V: ri {ri}");
    }
}

#[test]
fn gen_002_fault_stays_after_sensor_recovers() {
    let (mut controller, mut sensor) = closed_loop();
    run_with(
        &mut controller,
        &mut sensor,
        3_000,
        BATTERY_VOLTS,
        Some(1.0),
    );

    let commands = run(&mut controller, &mut sensor, 20_000);

    assert_eq!(commands.state, State::Fault(Fault::Overheat));
    assert_outputs_off(&commands);
}

#[test]
fn pwr_001_outputs_off_within_one_update() {
    for battery_volts in [8.0, 17.0] {
        let (mut controller, mut sensor) = closed_loop();

        let commands = tick_with(&mut controller, &mut sensor, battery_volts, None);

        assert_outputs_off(&commands);
    }
}

#[test]
fn pwr_002_battery_fault_after_half_a_second() {
    let (mut controller, mut sensor) = closed_loop();

    let commands = run_with(&mut controller, &mut sensor, 490, 8.0, None);
    assert_eq!(commands.state, State::ClosedLoop);

    let commands = run_with(&mut controller, &mut sensor, 20, 8.0, None);
    assert_eq!(commands.state, State::Fault(Fault::Battery));
    assert_outputs_off(&commands);
}

#[test]
fn pwr_003_heating_resumes_after_short_dip() {
    let (mut controller, mut sensor) = closed_loop();
    run_with(&mut controller, &mut sensor, 100, 8.0, None);

    let commands = run(&mut controller, &mut sensor, 10_000);

    assert_eq!(commands.state, State::ClosedLoop);
    let ri = sensor.ri_ohms();
    assert!((ri - 300.0).abs() < 1.0, "ri {ri}");
}

#[test]
fn pmp_001_pump_is_off_before_closed_loop() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    for _ in 0..30_000 {
        let commands = tick(&mut controller, &mut sensor);
        if commands.state != State::ClosedLoop {
            assert_eq!(commands.pump_ma, 0.0);
        }
    }

    assert_eq!(tick(&mut controller, &mut sensor).state, State::ClosedLoop);
}

#[test]
fn pmp_003_pump_current_stays_in_limits() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();

    for _ in 0..30_000 {
        let commands = tick(&mut controller, &mut sensor);
        assert!((-2.0..=2.25).contains(&commands.pump_ma));
    }
}

#[test]
fn pmp_004_holds_nernst_at_450_millivolts() {
    let (mut controller, mut sensor) = closed_loop();

    let commands = tick(&mut controller, &mut sensor);

    let nernst = sensor.nernst_volts();
    assert!((nernst - 0.45).abs() < 0.001, "nernst {nernst}");
    let lambda = commands.lambda.unwrap();
    assert!((lambda - 1.304).abs() < 0.001, "lambda {lambda}");
}

#[test]
fn lam_001_lambda_only_after_nernst_settles() {
    let mut controller = Controller::new();
    let mut sensor = Sensor::new();
    let mut settled_ticks = 0;
    let mut reported = false;

    for _ in 0..30_000 {
        let nernst = sensor.nernst_volts();
        let commands = tick(&mut controller, &mut sensor);

        if commands.state == State::ClosedLoop && (nernst - 0.45).abs() <= 0.02 {
            settled_ticks += 1;
        } else {
            settled_ticks = 0;
        }

        if commands.lambda.is_some() {
            assert!(settled_ticks >= 99, "after {settled_ticks} ticks");
            reported = true;
        }
    }

    assert!(reported);
}
