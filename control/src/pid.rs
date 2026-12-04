pub struct Pid {
    kp: f32,
    ki: f32,
    kd: f32,
    prev_measurement: Option<f32>,
    integral: f32,
    out_min: f32,
    out_max: f32,
}

impl Pid {
    pub fn new(kp: f32, ki: f32, kd: f32, out_min: f32, out_max: f32) -> Self {
        assert!(out_min <= out_max);
        Self {
            kp,
            ki,
            kd,
            prev_measurement: None,
            integral: 0.0,
            out_min,
            out_max,
        }
    }

    pub fn update(&mut self, setpoint: f32, measurement: f32, dt: f32) -> f32 {
        let error = setpoint - measurement;
        self.integral += self.ki * error * dt;
        self.integral = self.integral.clamp(self.out_min, self.out_max);
        let d = match self.prev_measurement {
            Some(previous) => -self.kd * (measurement - previous) / dt,
            None => 0.0,
        };
        self.prev_measurement = Some(measurement);
        let output = self.kp * error + self.integral + d;

        output.clamp(self.out_min, self.out_max)
    }

    pub fn reset(&mut self) {
        self.integral = 0.0;
        self.prev_measurement = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_001_proportional_output() {
        let mut p = Pid::new(3.0, 0.0, 0.0, -100.0, 100.0);
        let output = p.update(10.0, 8.0, 0.1);
        assert_eq!(output, 6.0);
    }

    #[test]
    fn pid_002_clamps_high() {
        let mut p = Pid::new(3.0, 0.0, 0.0, 0.0, 1.0);
        let output = p.update(10.0, 0.0, 0.1);
        assert_eq!(output, 1.0);
    }

    #[test]
    fn pid_002_clamps_low() {
        let mut p = Pid::new(3.0, 0.0, 0.0, 0.0, 1.0);
        let output = p.update(0.0, 10.0, 0.1);
        assert_eq!(output, 0.0);
    }

    #[test]
    fn pid_003_integral_accumulates() {
        let mut p = Pid::new(0.0, 2.0, 0.0, -100.0, 100.0);
        assert_eq!(p.update(1.0, 0.0, 0.5), 1.0);
        assert_eq!(p.update(1.0, 0.0, 0.5), 2.0);
        assert_eq!(p.update(1.0, 0.0, 0.5), 3.0);
    }

    #[test]
    fn pid_004_integral_recovers_after_saturation() {
        let mut p = Pid::new(0.0, 2.0, 0.0, 0.0, 1.0);
        for _ in 0..100 {
            p.update(1.0, 0.0, 0.5);
        }
        let output = p.update(0.0, 1.0, 0.5);

        assert_eq!(output, 0.0);
        assert_eq!(p.integral, 0.0);
    }

    #[test]
    fn pid_005_d_opposes_rising_measurement() {
        let mut p = Pid::new(0.0, 0.0, 1.0, -100.0, 100.0);
        assert_eq!(p.update(0.0, 0.0, 0.5), 0.0);
        assert_eq!(p.update(0.0, 2.0, 0.5), -4.0);
    }

    #[test]
    fn pid_005_d_ignores_setpoint_jump() {
        let mut p = Pid::new(0.0, 0.0, 1.0, -100.0, 100.0);
        assert_eq!(p.update(0.0, 5.0, 0.5), 0.0);
        assert_eq!(p.update(50.0, 5.0, 0.5), 0.0);
    }
}
