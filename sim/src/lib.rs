#![no_std]

const AMBIENT_C: f32 = 20.0;
const DEGREES_PER_VOLT_SQUARED: f32 = 760.0 / 56.25;
const HEAT_TIME_CONSTANT_SECS: f32 = 10.0;
const NERNST_BALANCE_VOLTS: f32 = 0.45;
const BALANCE_PUMP_MA: f32 = 0.5;
const NERNST_VOLTS_PER_MA: f32 = 0.2;
const HOT_C: f32 = 780.0;
const HOT_RI_OHMS: f32 = 300.0;

pub struct Sensor {
    temp_c: f32,
    nernst_volts: f32,
}

impl Sensor {
    pub fn new() -> Self {
        Self {
            temp_c: AMBIENT_C,
            nernst_volts: NERNST_BALANCE_VOLTS - NERNST_VOLTS_PER_MA * BALANCE_PUMP_MA,
        }
    }

    pub fn step(&mut self, heater_duty: f32, battery_volts: f32, pump_ma: f32, dt: f32) {
        let v2 = heater_duty * battery_volts * battery_volts;
        let target_c = AMBIENT_C + DEGREES_PER_VOLT_SQUARED * v2;
        self.temp_c += (target_c - self.temp_c) / HEAT_TIME_CONSTANT_SECS * dt;
        self.nernst_volts =
            NERNST_BALANCE_VOLTS + NERNST_VOLTS_PER_MA * (pump_ma - BALANCE_PUMP_MA);
    }

    pub fn temp_c(&self) -> f32 {
        self.temp_c
    }

    pub fn ri_ohms(&self) -> f32 {
        let ratio = HOT_C / self.temp_c;
        HOT_RI_OHMS * ratio * ratio * ratio * ratio
    }

    pub fn nernst_volts(&self) -> f32 {
        self.nernst_volts
    }
}

impl Default for Sensor {
    fn default() -> Self {
        Self::new()
    }
}
