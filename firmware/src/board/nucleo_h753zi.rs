use embassy_stm32::adc::Adc;
use embassy_stm32::gpio::OutputType;
use embassy_stm32::peripherals::{ADC1, PA3, TIM3};
use embassy_stm32::rcc::mux::Adcsel;
use embassy_stm32::time::khz;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_stm32::{Config, Peri};

pub type HeaterPwm = SimplePwm<'static, TIM3>;
pub type HeaterAdc = Adc<'static, ADC1>;
pub type HeaterSensePin = Peri<'static, PA3>;

pub struct Board {
    pub heater_pwm: HeaterPwm,
    pub heater_adc: HeaterAdc,
    pub heater_sense: HeaterSensePin,
}

impl Board {
    pub fn init() -> Self {
        let mut config = Config::default();
        config.rcc.mux.adcsel = Adcsel::PER;
        let p = embassy_stm32::init(config);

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

        let heater_adc = Adc::new(p.ADC1);

        Self {
            heater_pwm,
            heater_adc,
            heater_sense: p.PA3,
        }
    }
}
