use crate::board::CanBus;
use defmt::{info, warn};
use embassy_stm32::can::Frame;
use embassy_time::{Duration, Ticker};

#[embassy_executor::task]
pub async fn run(can: CanBus) {
    let mut can = can.into_internal_loopback_mode();
    let mut ticker = Ticker::every(Duration::from_secs(1));

    loop {
        let frame = Frame::new_standard(0x180, &[1, 2, 3, 4]).unwrap();
        can.write(&frame).await;

        match can.read().await {
            Ok(envelope) => info!("data: {}", envelope.frame.data()),
            Err(_) => warn!("read error"),
        }
        ticker.next().await;
    }
}
