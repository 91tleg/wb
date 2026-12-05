use embassy_stm32::adc::Adc;
use embassy_stm32::can::{self, CanConfigurator};
use embassy_stm32::gpio::OutputType;
use embassy_stm32::peripherals::{ADC1, FDCAN1, PA3, TIM3};
use embassy_stm32::rcc::mux::{Adcsel, Fdcansel};
use embassy_stm32::rcc::{Hse, HseMode};
use embassy_stm32::time::{khz, mhz};
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_stm32::wdg::IndependentWatchdog;
use embassy_stm32::{Config, Peri, bind_interrupts, peripherals};

bind_interrupts!(struct Irqs {
    FDCAN1_IT0 => can::IT0InterruptHandler<FDCAN1>;
    FDCAN1_IT1 => can::IT1InterruptHandler<FDCAN1>;
});

pub type HeaterPwm = SimplePwm<'static, TIM3>;
pub type HeaterAdc = Adc<'static, ADC1>;
pub type HeaterSensePin = Peri<'static, PA3>;
pub type CanBus = CanConfigurator<'static>;
pub type Watchdog = IndependentWatchdog<'static, peripherals::IWDG1>;

pub struct Board {
    pub heater_pwm: HeaterPwm,
    pub heater_adc: HeaterAdc,
    pub heater_sense: HeaterSensePin,
    pub can: CanBus,
    pub wdt: Watchdog,
    pub watchdog_reset: bool,
}

impl Board {
    pub fn init() -> Self {
        let mut config = Config::default();
        config.rcc.mux.adcsel = Adcsel::PER;
        config.rcc.hse = Some(Hse {
            freq: mhz(8),
            mode: HseMode::Bypass,
        });
        config.rcc.mux.fdcansel = Fdcansel::HSE;
        let p = embassy_stm32::init(config);

        let watchdog_reset = embassy_stm32::pac::RCC.rsr().read().iwdg1rstf();
        embassy_stm32::pac::RCC.rsr().modify(|w| w.set_rmvf(true));

        let wdt = IndependentWatchdog::new(p.IWDG1, 10_000);
        let mut can = CanConfigurator::new(p.FDCAN1, p.PD0, p.PD1, Irqs);
        can.set_bitrate(500_000);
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
            can,
            wdt,
            watchdog_reset,
        }
    }
}
