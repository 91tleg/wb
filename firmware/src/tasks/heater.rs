use crate::board::HeaterPwm;
use defmt::info;
use embassy_time::Timer;

#[embassy_executor::task]
pub async fn run(mut pwm: HeaterPwm) {
    let mut ch = pwm.ch1();
    ch.enable();

    loop {
        ch.set_duty_cycle_percent(50);
        let value = ch.max_duty_cycle();
        info!("max {}", value);
        Timer::after_secs(2).await;
    }
}
