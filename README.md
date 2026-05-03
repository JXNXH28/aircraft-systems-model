# Aircraft Electrical System Modelling

Small Rust terminal simulation of a simplified aircraft electrical system.

It models a generator, TRU, battery, inverter, two AC busses, one DC bus, and a bus tie. The UI renders the current power path live in the terminal and lets you switch the generator, battery master, and bus tie mode while the system updates.

## System Model

- `GENERATOR` normally feeds the AC essential bus.
- `TRU` converts AC power from the essential bus into DC power for the DC bus.
- `BATTERY` can feed the DC bus and support the inverter when AC generation is lost.
- `INVERTER` converts battery DC into AC for the essential bus.
- `AC BUS 1` is fed through the bus tie when the tie is closed and the essential side has power.

## Simulation Rules

- Generator power has priority over inverter power on the essential AC bus.
- The TRU only runs when the essential bus is being fed by the generator in this simplified model.
- The battery charges from the DC bus when TRU power is available.
- The battery discharges when it is feeding the DC bus or supporting the inverter.
- Consumers only turn on when their bus provides the exact current type and voltage they require.

## Controls

- `G` toggle generator
- `B` toggle battery master
- `T` cycle bus tie mode
- `Q` quit

## Display Notes

- Green means powered / online
- Yellow means off / standby / discharging
- Red means failed or low battery
- Consumer labels end with `R` for required and `O` for optional

## Simplifications

This is a simplified training-style model, not a full aircraft-specific simulation. The battery charge model, component ratings, and bus tie auto logic are intentionally simple so the power flow stays easy to follow in the terminal view.
