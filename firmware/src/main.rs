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
    let p = embassy_stm32::init(Default::default());
    let board = board::Board::new(p);

    spawner.spawn(tasks::heater::run(board.heater_pwm).unwrap());
}
