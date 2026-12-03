use crate::board::{HeaterAdc, HeaterPwm, HeaterSensePin};
use control::heater::{Heater, Input, duty};
use embassy_time::{Duration, Ticker};

const PERIOD_MS: u64 = 100;
const DT_SECS: f32 = 0.1;

#[embassy_executor::task]
pub async fn run(mut pwm: HeaterPwm, _adc: HeaterAdc, _sense: HeaterSensePin) {
    let mut heater = Heater::new();
    let mut ticker = Ticker::every(Duration::from_millis(PERIOD_MS));
    let mut ticks: u32 = 0;

    let mut ch = pwm.ch1();
    ch.set_duty_cycle_fully_off();
    ch.enable();

    loop {
        let ri_ohms = if ticks < 100 { 1000.0 } else { 300.0 };

        let input = Input {
            enable: true,
            battery_volts: 12.0,
            ri_ohms,
        };

        let volts = heater.update(input, DT_SECS);
        let duty = duty(volts, input.battery_volts);
        ch.set_duty_cycle((duty * ch.max_duty_cycle() as f32) as u32);

        ticks = ticks.wrapping_add(1);
        ticker.next().await;
    }
}
