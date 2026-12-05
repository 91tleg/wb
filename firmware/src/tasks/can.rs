use crate::board::CanBus;
use control::can::frame_id;
use defmt::{info, warn};
use embassy_stm32::can::Frame;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Ticker};

const UNIT: u8 = 1;
const ID: u32 = frame_id(UNIT).unwrap();
const PERIOD_MS: u64 = 10;
const FRAMES_PER_LOG: u32 = 100;

pub static STATUS: Signal<CriticalSectionRawMutex, [u8; 8]> = Signal::new();

#[embassy_executor::task]
pub async fn run(can: CanBus) {
    let mut can = can.into_internal_loopback_mode();
    let mut data = STATUS.wait().await;
    let mut ticker = Ticker::every(Duration::from_millis(PERIOD_MS));
    let mut frames: u32 = 0;

    loop {
        if let Some(latest) = STATUS.try_take() {
            data = latest;
        }

        let Ok(frame) = Frame::new_extended(ID, &data) else {
            continue;
        };
        can.write(&frame).await;

        match can.read().await {
            Ok(envelope) => {
                if frames % FRAMES_PER_LOG == 0 {
                    info!("can data: {}", envelope.frame.data());
                }
            }
            Err(_) => warn!("read error"),
        }

        frames = frames.wrapping_add(1);
        ticker.next().await;
    }
}
