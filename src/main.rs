mod electrical;
mod printer;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{self, disable_raw_mode, enable_raw_mode},
};
use std::{
    io, thread,
    time::{Duration, Instant},
};

const DT: Duration = Duration::from_millis(50); // 20 Hz

fn main() -> io::Result<()> {
    let _terminal = TerminalSession::enter()?;

    // Demo setup for the terminal electrical system model

    let generator = electrical::new_generator();
    let battery = electrical::new_battery();
    let consumers = vec![
        electrical::new_ac_consumer_on("PUMP", true, electrical::BusId::AcEss, 12),
        electrical::new_ac_consumer_on("AVIONICS", true, electrical::BusId::AcEss, 9),
        electrical::new_ac_consumer_on("GALLEY", false, electrical::BusId::AcBus1, 18),
        electrical::new_ac_consumer_on("FAN", false, electrical::BusId::AcBus1, 7),
        electrical::new_dc_consumer("LIGHTS", true, 4),
        electrical::new_dc_consumer("RADIO", true, 6),
        electrical::new_dc_consumer("CABIN", false, 3),
    ];

    let mut bus = electrical::build_bus_system(generator, battery, consumers);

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
        execute!(
            io::stdout(),
            terminal::EnterAlternateScreen,
            terminal::Clear(terminal::ClearType::All),
            cursor::Hide
        )?;
        Ok(TerminalSession)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), cursor::Show, terminal::LeaveAlternateScreen);
    }
}

// Control interface via buttons
fn handle_input(bus: &mut electrical::ElectricalBusSystem) -> io::Result<bool> {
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
