# Software Requirements Data

## 1. Introduction

### 1.1 Purpose

This document defines the requirements for the controller software.

### 1.2 Scope

The software heats a Bosch LSU 4.9 sensor, drives its pump cell and reports lambda.

### 1.3 Reference documents

| Ref | Document |
| --- | --- |
| R1 | [Bosch LSU 4.9 datasheet](https://www.bosch-motorsport.com/content/downloads/Raceparts/Resources/pdf/Data%20Sheet_69034379_Lambda_Sensor_LSU_4.9.pdf) |
| R2 | [AEM 30-0300 X-Series UEGO gauge manual](https://documents.aemelectronics.com/techlibrary_30-0300_x-series_wideband_uego_afr_sensor_gauge.pdf#page=11), 10-0300 |

### 1.4 Terms

| Term | Meaning |
| --- | --- |
| Ri | Nernst cell internal resistance |
| Heater voltage | Effective (RMS) voltage across the heater |
| Outputs off | Heater duty 0, pump current 0 and lambda not available |
| Latched fault | Outputs stay off until the software is disabled |
| Derived requirement | A requirement that does not trace to a system requirement |

## 2. System requirements

| ID | Requirement |
| --- | --- |
| SR-1 | The system shall bring the sensor to operating temperature without damaging it |
| SR-2 | The system shall turn its outputs off on a fault or unsafe condition |
| SR-3 | The system shall operate the pump cell within its limits |
| SR-4 | The system shall report lambda only when it is valid |
| SR-5 | The system shall accept an enable command and report its status |

## 3. Interfaces

| Signal | Direction | Unit | Valid range |
| --- | --- | --- | --- |
| Enable | Input | none | on, off |
| Battery voltage | Input | V | 10.8 to 16.5 |
| Ri | Input | Ω | finite, above 0 |
| Nernst voltage | Input | V | finite |
| Heater PWM duty | Output | none | 0 to 1 |
| Pump current | Output | mA | -2.0 to 2.25 |
| Lambda | Output | none | 0.650 to 10.119, or not available |
| Status | Output | none | operating phase and fault cause |

## 4. Operating phases

Off -> Condensation -> Ramp -> Closed loop. Any of the last three can end in Fault.

## 5. High-level requirements

**Verify:** T is test (unit, SIL or HIL), A is analysis, R is review.

### 5.1 General

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| GEN-001 | While disabled, the software shall be in the Off phase with outputs off | SR-5 | T: unit |
| GEN-002 | The software shall latch every fault | SR-2 | T: unit, SIL |
| GEN-003 | Disabling shall clear a fault, and enabling again shall restart from condensation | Derived | T: unit |
| GEN-004 | If the software stops running or fails, the heater and pump shall turn off | SR-2 | T: HIL, A |
| GEN-005 | The software shall update its outputs every 1 ms | Derived | T: HIL, A |
| GEN-006 | The software shall report its operating phase and the cause of any fault | SR-5 | T: unit, HIL |
| GEN-007 | After a watchdog reset, the software shall start in the Fault phase and stay there until disabled | SR-2 | T: unit, HIL |

### 5.2 Heater

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| HTR-001 | When enabled, the software shall enter condensation and apply 1.5 V | SR-1 | T: unit, SIL |
| HTR-002 | Condensation shall last 5 s, followed by the ramp | SR-1 | T: unit, SIL |
| HTR-003 | The ramp shall start at 8.5 V and rise by no more than 0.4 V/s | SR-1 | T: unit, SIL |
| HTR-004 | Heater voltage shall never exceed 13.0 V | SR-1 | T: unit, SIL, A |
| HTR-005 | During the ramp, Ri of 300 Ω or less shall start closed-loop control | SR-1 | T: unit, SIL |
| HTR-006 | If closed loop is not reached within 30 s of ramp, the software shall raise a timeout fault | SR-2 | T: unit, SIL |
| HTR-007 | In closed loop, the software shall regulate Ri to 300 Ω | SR-1 | T: SIL, HIL |
| HTR-008 | In closed loop, heater voltage shall stay within 3.5 V to 11.5 V | SR-1 | T: unit, SIL |
| HTR-009 | In closed loop, Ri below 200 Ω for 1 s continuously shall raise an overheat fault | SR-2 | T: unit, SIL, HIL |
| HTR-010 | In closed loop, Ri above 450 Ω for 5 s continuously shall raise a lost-heat fault | SR-2 | T: unit, SIL, HIL |
| HTR-011 | While enabled with the battery in range, an invalid Ri shall raise a sensor fault within one update | SR-2 | T: unit |
| HTR-012 | Heater duty shall be (heater voltage / battery voltage)², limited to 0 to 1 | SR-1 | T: unit |
| HTR-013 | Heater duty shall be 0 if either voltage is not a finite positive number | SR-2 | T: unit |
| HTR-014 | Heater PWM frequency shall be at least 100 Hz | SR-1 | T: HIL, R |
| HTR-015 | The software shall change operating phase at most once per update | Derived | T: unit |

### 5.3 Battery

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| PWR-001 | While the battery is outside 10.8 V to 16.5 V, outputs shall be off within one update | SR-2 | T: unit, SIL |
| PWR-002 | A battery outside range for 0.5 s continuously shall raise a battery fault | SR-2 | T: unit, SIL |
| PWR-003 | After a shorter battery dip, heating shall resume where it stopped | Derived | T: unit, SIL |

### 5.4 Pump

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| PMP-001 | Pump current shall be 0 outside closed loop | SR-2, SR-3 | T: unit, SIL |
| PMP-002 | Pump current shall be 0 while the Nernst voltage is invalid | SR-2, SR-3 | T: unit |
| PMP-003 | Pump current shall stay within -2.0 mA to 2.25 mA | SR-3 | T: unit, SIL, A |
| PMP-004 | In closed loop, the software shall adjust pump current to hold the Nernst voltage at 0.45 V | SR-3 | T: SIL, HIL |

### 5.5 Lambda

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| LAM-001 | Lambda shall be available only after the Nernst voltage has stayed within 0.45 ± 0.02 V for 0.1 s | SR-4 | T: unit, SIL |
| LAM-002 | The software shall derive lambda from pump current using the table in R1, with linear interpolation between points | SR-4 | T: unit, R |
| LAM-003 | Lambda shall not be available for a pump current outside the table | SR-4 | T: unit |

### 5.6 CAN status

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| CAN-001 | The status frame shall use extended identifier 0x180 plus the unit number minus 1, for unit numbers 1 to 16 | SR-5 | T: unit |
| CAN-002 | The status frame shall have 8 data bytes in the layout of R2 and be sent every 10 ms at 500 kbit/s | SR-5 | T: HIL |
| CAN-003 | Bytes 0 and 1 shall carry lambda × 10000 as a big-endian unsigned integer, limited to 65535 | SR-5 | T: unit |
| CAN-004 | Byte 4 shall carry battery voltage in 0.1 V steps as an unsigned integer, limited to 0 to 255 | SR-5 | T: unit |
| CAN-005 | Byte 6 bit 7 shall be set only while lambda is available, and bytes 0 and 1 shall be 0 otherwise | SR-5 | T: unit |
| CAN-006 | Byte 7 bit 6 shall be set only while in the Fault phase | SR-5 | T: unit |
| CAN-007 | Reserved bytes and bits, and the free-air calibration bit (byte 6 bit 5), shall be 0 | SR-5 | T: unit |
| CAN-008 | Scaled values shall be rounded to the nearest integer | SR-5 | T: unit |
| CAN-009 | Bytes 2 and 3 shall carry oxygen percentage in 0.001 % steps as a big-endian signed integer, equal to 20.95 × (1 - 1 / lambda) for lambda above 1 and 0 otherwise | SR-5 | T: unit |
| CAN-010 | Byte 6 bit 1 (Bosch LSU 4.9 detected) shall be set | SR-5 | T: unit |

### 5.7 Tolerances

Times have a tolerance of ±1 %.

## 6. Low-level requirements

### 6.1 PID

| ID | Requirement | Trace | Verify |
| --- | --- | --- | --- |
| PID-001 | The proportional term shall be kp × (setpoint - measurement) | HTR-007, PMP-004 | T: unit |
| PID-002 | The output shall be limited to the configured minimum and maximum | HTR-007, PMP-004 | T: unit |
| PID-003 | Each update shall add ki × (setpoint - measurement) × dt to the integral term | HTR-007, PMP-004 | T: unit |
| PID-004 | The integral term shall be limited to the configured minimum and maximum | HTR-007, PMP-004 | T: unit |
| PID-005 | The derivative term shall be -kd × (change in measurement) / dt, and 0 on the first update | HTR-007, PMP-004 | T: unit |

## 7. Traceability

| System requirement | Software requirements |
| --- | --- |
| SR-1 | HTR-001 to HTR-005, HTR-007, HTR-008, HTR-012, HTR-014 |
| SR-2 | GEN-002, GEN-004, GEN-007, HTR-006, HTR-009 to HTR-011, HTR-013, PWR-001, PWR-002, PMP-001, PMP-002 |
| SR-3 | PMP-001 to PMP-004 |
| SR-4 | LAM-001 to LAM-003 |
| SR-5 | GEN-001, GEN-006, CAN-001 to CAN-010 |
| None (derived) | GEN-003, GEN-005, HTR-015, PWR-003 |
