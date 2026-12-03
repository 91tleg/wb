use crate::board::{HeaterAdc, HeaterPwm, HeaterSensePin};
use defmt::info;
use embassy_stm32::adc::SampleTime;
use embassy_time::Timer;

#[embassy_executor::task]
pub async fn run(mut pwm: HeaterPwm, mut adc: HeaterAdc, mut sense: HeaterSensePin) {
    let mut ch = pwm.ch1();
    ch.enable();

    loop {
        ch.set_duty_cycle_percent(50);
        ch.max_duty_cycle();
        Timer::after_secs(2).await;

        let raw = adc.blocking_read(&mut sense, SampleTime::CYCLES387_5);

        info!("v: {}", raw as f32 * 3.3 / 65535.0);
    }
}
