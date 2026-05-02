mod electrical;
mod printer;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode},
};
use std::{
    io, thread,
    time::{Duration, Instant},
};

const DT: Duration = Duration::from_millis(50); // 20 Hz

fn main() -> io::Result<()> {
    let _terminal = TerminalSession::enter()?;

    let generator = electrical::new_generator();
    let battery = electrical::new_battery();
    let consumers = vec![true, false, true];

    let consumers = consumers
        .into_iter()
        .enumerate()
        .map(|(index, required_power)| {
            let section = if index % 2 == 0 {
                electrical::BusSectionId::Left
            } else {
                electrical::BusSectionId::Right
            };

            electrical::new_consumer_on(required_power, section)
        })
        .collect::<Vec<_>>();

    let mut bus = electrical::build_bus(generator, battery, consumers);

    bus.update();
    printer::print_ecam(&bus);

    let mut last = Instant::now();

    loop {
        if !handle_input(&mut bus)? {
            break;
        }

        let now = Instant::now();

        if now - last >= DT {
            bus.update();
            //update_fuel()
            printer::print_ecam(&bus);
            last += DT;
        }

        thread::sleep(Duration::from_millis(5));
    }

    Ok(())
}

struct TerminalSession;

impl TerminalSession {
    fn enter() -> io::Result<TerminalSession> {
        enable_raw_mode()?;
        execute!(io::stdout(), cursor::Hide)?;
        Ok(TerminalSession)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), cursor::Show);
    }
}

fn handle_input(bus: &mut electrical::Bus) -> io::Result<bool> {
    while event::poll(Duration::from_millis(0))? {
        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('g') | KeyCode::Char('G') => bus.toggle_generator(),
                KeyCode::Char('b') | KeyCode::Char('B') => bus.toggle_battery_master(),
                KeyCode::Char('t') | KeyCode::Char('T') => bus.cycle_bus_tie_mode(),
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => return Ok(false),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(false);
                }
                _ => {}
            }
        }
    }

    Ok(true)
}
