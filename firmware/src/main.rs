#![no_std]
#![no_main]

mod board;
mod tasks;

use defmt::info;
use defmt_rtt as _;
use embassy_executor::Spawner;
use panic_probe as _;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    info!("boot");
    let board = board::Board::init();

    spawner.spawn(
        tasks::controller::run(
            board.heater_pwm,
            board.heater_adc,
            board.heater_sense,
            board.wdt,
            board.watchdog_reset,
        )
        .unwrap(),
    );
    spawner.spawn(tasks::can::run(board.can).unwrap());
}
