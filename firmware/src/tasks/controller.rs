use crate::board::{HeaterAdc, HeaterPwm, HeaterSensePin, Watchdog};
use crate::tasks::can::STATUS;
use control::can::encode_status;
use control::controller::{Controller, Readings};
use defmt::{Debug2Format, info};
use embassy_time::{Duration, Ticker};

const PERIOD_MS: u64 = 1;
const DT_SECS: f32 = 0.001;
const TICKS_PER_LOG: u32 = 1000;
const BATTERY_VOLTS: f32 = 12.0;

#[embassy_executor::task]
pub async fn run(
    mut pwm: HeaterPwm,
    _adc: HeaterAdc,
    _sense: HeaterSensePin,
    mut wdt: Watchdog,
    watchdog_reset: bool,
) {
    let mut controller = if watchdog_reset {
        Controller::after_watchdog_reset()
    } else {
        Controller::new()
    };
    let mut ticker = Ticker::every(Duration::from_millis(PERIOD_MS));
    let mut ticks: u32 = 0;

    let mut ch = pwm.ch1();
    ch.set_duty_cycle_fully_off();
    ch.enable();

    wdt.unleash();

    loop {
        let ri_ohms = if ticks < 10_000 { 1000.0 } else { 300.0 };
        let readings = Readings {
            enable: true,
            battery_volts: BATTERY_VOLTS,
            ri_ohms,
            nernst_volts: 0.45,
        };

        let commands = controller.update(readings, DT_SECS);
        ch.set_duty_cycle((commands.heater_duty * ch.max_duty_cycle() as f32) as u32);
        STATUS.signal(encode_status(&commands, BATTERY_VOLTS));

        if ticks % TICKS_PER_LOG == 0 {
            info!(
                "state {} duty {} lambda {}",
                Debug2Format(&commands.state),
                commands.heater_duty,
                commands.lambda
            );
        }
        ticks = ticks.wrapping_add(1);
        ticker.next().await;
        wdt.pet();
    }
}
