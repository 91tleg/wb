use embassy_stm32::Peripherals;
use embassy_stm32::gpio::OutputType;
use embassy_stm32::peripherals::TIM3;
use embassy_stm32::time::khz;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};

pub type HeaterPwm = SimplePwm<'static, TIM3>;

pub struct Board {
    pub heater_pwm: HeaterPwm,
}

impl Board {
    pub fn new(p: Peripherals) -> Self {
        let pin = PwmPin::new(p.PA6, OutputType::PushPull);
        let heater_pwm = SimplePwm::new(
            p.TIM3,
            Some(pin),
            None,
            None,
            None,
            khz(10),
            Default::default(),
        );

        Self { heater_pwm }
    }
}
