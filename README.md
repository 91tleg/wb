# wb

A wideband oxygen sensor controller for the Bosch LSU 4.9, written in Rust with embassy. 

## Layout

| Path | Contents |
| --- | --- |
| `control/` | `no_std` control logic with no hardware dependencies |
| `firmware/` | Embassy firmware |
| `firmware/src/board/` | Board-specific clocks, pins and peripherals |
| `firmware/src/tasks/` | Async tasks |

## Hardware

| Part | Model |
| --- | --- |
| Board | ST Nucleo-H753ZI |
| Sensor | Bosch LSU 4.9 |

[Bosch LSU 4.9 datasheet](https://www.bosch-motorsport.com/content/downloads/Raceparts/Resources/pdf/Data%20Sheet_69034379_Lambda_Sensor_LSU_4.9.pdf)

## Setup

```sh
rustup target add thumbv7em-none-eabihf
cargo install probe-rs-tools --locked
```

## Test

Runs on the host, from the repository root:

```sh
cargo test
```

## Flash

With the board connected over USB:

```sh
cd firmware
cargo run
```

Run firmware commands from `firmware/`, where the embedded target and runner are configured.
