use crate::electrical::{
    BatteryFlow, Bus, BusSectionId, ConsumerSupply, DcBusSource, ElectricalPower, State,
};
use std::io::{self, Write};

const WIDTH: usize = 90;
const HEIGHT: usize = 30;

const RESET: &str = "\x1B[0m";
const FG_CYAN_BOLD: &str = "\x1B[1;36m";
const FG_GREEN_BOLD: &str = "\x1B[1;32m";
const FG_YELLOW_BOLD: &str = "\x1B[1;33m";
const FG_RED_BOLD: &str = "\x1B[1;31m";
const FG_WHITE: &str = "\x1B[37m";
const FG_GRAY: &str = "\x1B[90m";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Normal,
    Title,
    Accent,
    Online,
    Offline,
    Failed,
    Dim,
}

impl Style {
    fn ansi(self) -> &'static str {
        match self {
            Style::Normal => FG_WHITE,
            Style::Title => FG_CYAN_BOLD,
            Style::Accent => FG_YELLOW_BOLD,
            Style::Online => FG_GREEN_BOLD,
            Style::Offline => FG_YELLOW_BOLD,
            Style::Failed => FG_RED_BOLD,
            Style::Dim => FG_GRAY,
        }
    }
}

#[derive(Clone, Copy)]
struct Cell {
    ch: char,
    style: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: Style::Normal,
        }
    }
}

struct Canvas {
    grid: Vec<Vec<Cell>>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            grid: vec![vec![Cell::default(); WIDTH]; HEIGHT],
        }
    }

    fn put_char(&mut self, row: usize, col: usize, ch: char, style: Style) {
        if row < HEIGHT && col < WIDTH {
            self.grid[row][col] = Cell { ch, style };
        }
    }

    fn put(&mut self, row: usize, col: usize, text: &str, style: Style) {
        if row >= HEIGHT {
            return;
        }

        for (i, ch) in text.chars().enumerate() {
            let dst = col + i;
            if dst >= WIDTH {
                break;
            }
            self.put_char(row, dst, ch, style);
        }
    }

    fn put_centered(&mut self, row: usize, center_col: usize, text: &str, style: Style) {
        let len = text.chars().count();
        let start = center_col.saturating_sub(len / 2);
        self.put(row, start, text, style);
    }

    fn hline(&mut self, row: usize, col_start: usize, col_end: usize, ch: char, style: Style) {
        for col in col_start..=col_end {
            self.put_char(row, col, ch, style);
        }
    }

    fn vline(&mut self, col: usize, row_start: usize, row_end: usize, ch: char, style: Style) {
        for row in row_start..=row_end {
            self.put_char(row, col, ch, style);
        }
    }

    fn box_outline(&mut self, row: usize, col: usize, width: usize, height: usize, style: Style) {
        if width < 2 || height < 2 {
            return;
        }

        let right = col + width - 1;
        let bottom = row + height - 1;

        self.put_char(row, col, '┌', style);
        self.put_char(row, right, '┐', style);
        self.put_char(bottom, col, '└', style);
        self.put_char(bottom, right, '┘', style);

        self.hline(row, col + 1, right - 1, '─', style);
        self.hline(bottom, col + 1, right - 1, '─', style);
        self.vline(col, row + 1, bottom - 1, '│', style);
        self.vline(right, row + 1, bottom - 1, '│', style);
    }

    fn flush(self) {
        let mut output = String::new();
        output.push_str("\x1B[2J\x1B[H");

        for (row_index, row) in self.grid.into_iter().enumerate() {
            let last_non_space = row.iter().rposition(|cell| cell.ch != ' ').unwrap_or(0);

            let mut line = String::new();
            let mut current_style = Style::Normal;
            line.push_str(current_style.ansi());

            for cell in row.into_iter().take(last_non_space + 1) {
                if cell.style != current_style {
                    current_style = cell.style;
                    line.push_str(current_style.ansi());
                }
                line.push(cell.ch);
            }

            line.push_str(RESET);
            output.push_str(&line);

            if row_index + 1 < HEIGHT {
                output.push_str("\r\n");
            }
        }

        let _ = io::stdout().write_all(output.as_bytes());
        let _ = io::stdout().flush();
    }
}

struct Layout {
    frame_left: usize,
    frame_top: usize,
    frame_width: usize,
    frame_height: usize,
    center_col: usize,
    gen_col: usize,
    tru_col: usize,
    bat_col: usize,
    source_row: usize,
    source_width: usize,
    source_height: usize,
    ac_feed_row: usize,
    bus_row: usize,
    dc_feed_row: usize,
    dc_bus_row: usize,
    bus_left_col: usize,
    bus_right_col: usize,
    bus_width: usize,
    loads_start_row: usize,
    footer_rule_row: usize,
    footer_row: usize,
    controls_row: usize,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            frame_left: 1,
            frame_top: 0,
            frame_width: WIDTH - 2,
            frame_height: HEIGHT,
            center_col: WIDTH / 2,
            gen_col: 4,
            tru_col: 33,
            bat_col: 62,
            source_row: 3,
            source_width: 24,
            source_height: 8,
            ac_feed_row: 12,
            bus_row: 14,
            dc_feed_row: 18,
            dc_bus_row: 19,
            bus_left_col: 18,
            bus_right_col: 50,
            bus_width: 22,
            loads_start_row: 23,
            footer_rule_row: HEIGHT - 4,
            footer_row: HEIGHT - 3,
            controls_row: HEIGHT - 2,
        }
    }
}

pub fn print_ecam(bus: &Bus) {
    let layout = Layout::default();
    let mut canvas = Canvas::new();

    draw_frame(&mut canvas, &layout);
    draw_header(&mut canvas, &layout);
    draw_sources(&mut canvas, &layout, bus);
    draw_bus(&mut canvas, &layout, bus);
    draw_consumers(&mut canvas, &layout, bus);
    draw_footer(&mut canvas, &layout, bus);

    canvas.flush();
}

fn draw_frame(canvas: &mut Canvas, layout: &Layout) {
    canvas.box_outline(
        layout.frame_top,
        layout.frame_left,
        layout.frame_width,
        layout.frame_height,
        Style::Dim,
    );
}

fn draw_header(canvas: &mut Canvas, layout: &Layout) {
    canvas.put_centered(1, layout.center_col, "ELECTRICAL", Style::Title);
    canvas.put_centered(
        2,
        layout.center_col,
        "AC GENERATOR / TRU DC CONVERSION / BATTERY",
        Style::Dim,
    );
}

fn draw_sources(canvas: &mut Canvas, layout: &Layout, bus: &Bus) {
    draw_power_source_card(
        canvas,
        layout.source_row,
        layout.gen_col,
        layout.source_width,
        layout.source_height,
        "GENERATOR",
        bus.generator.state,
        bus.generator.output,
    );

    draw_tru_card(
        canvas,
        layout.source_row,
        layout.tru_col,
        layout.source_width,
        layout.source_height,
        bus,
    );

    draw_battery_card(
        canvas,
        layout.source_row,
        layout.bat_col,
        layout.source_width,
        layout.source_height,
        bus,
    );

    let left_drop_col = layout.gen_col + layout.source_width / 2;
    let tru_drop_col = layout.tru_col + layout.source_width / 2;
    let right_drop_col = layout.bat_col + layout.source_width / 2;
    let drop_start = layout.source_row + layout.source_height;

    canvas.vline(
        left_drop_col,
        drop_start,
        layout.ac_feed_row - 1,
        '│',
        Style::Dim,
    );
    canvas.vline(
        right_drop_col,
        drop_start,
        layout.dc_feed_row - 1,
        '│',
        Style::Dim,
    );
    let left_bus_center = layout.bus_left_col + layout.bus_width / 2;

    canvas.hline(
        layout.ac_feed_row,
        left_drop_col,
        left_bus_center,
        '─',
        Style::Dim,
    );
    canvas.put_char(layout.ac_feed_row, left_drop_col, '┴', Style::Dim);
    canvas.put_char(layout.ac_feed_row, left_bus_center, '┬', Style::Dim);
    canvas.put(layout.ac_feed_row, left_drop_col + 3, "AC", Style::Dim);

    canvas.hline(drop_start, tru_drop_col, right_drop_col, '─', Style::Dim);
    canvas.put_char(drop_start, tru_drop_col, '└', Style::Dim);
    canvas.put_char(drop_start, right_drop_col, '┤', Style::Dim);

    canvas.hline(
        layout.dc_feed_row,
        tru_drop_col,
        right_drop_col,
        '─',
        Style::Dim,
    );
    canvas.put_char(layout.dc_feed_row, tru_drop_col, '┌', Style::Dim);
    canvas.put_char(layout.dc_feed_row, right_drop_col, '┘', Style::Dim);
    canvas.put(layout.dc_feed_row, tru_drop_col + 3, "DC", Style::Dim);
}

fn draw_power_source_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    title: &str,
    state: State,
    power: ElectricalPower,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, title, Style::Accent);
    canvas.hline(row + 2, col + 1, col + width - 2, '─', Style::Dim);

    let state_text = state_text(state);
    let state_style = style_from_state(state);
    canvas.put(row + 3, col + 2, "STATE:", Style::Dim);
    canvas.put(row + 3, col + 10, state_text, state_style);

    canvas.put(row + 4, col + 2, "TYPE:", Style::Dim);
    canvas.put(row + 4, col + 9, power.current_type.label(), Style::Normal);

    canvas.put(row + 5, col + 2, "VOLTS:", Style::Dim);
    canvas.put(
        row + 5,
        col + 10,
        &format!("{:>3}V", power.voltage),
        Style::Normal,
    );

    canvas.put(row + 6, col + 2, "AMPS:", Style::Dim);
    canvas.put(
        row + 6,
        col + 9,
        &format!("{:>3}A", power.amperage),
        Style::Normal,
    );
}

fn draw_tru_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    bus: &Bus,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, "TRU", Style::Accent);
    canvas.hline(row + 2, col + 1, col + width - 2, '─', Style::Dim);

    canvas.put(row + 3, col + 2, "STATE:", Style::Dim);
    canvas.put(
        row + 3,
        col + 10,
        state_text(bus.tru.state),
        style_from_state(bus.tru.state),
    );

    canvas.put(row + 4, col + 2, "INPUT:", Style::Dim);
    canvas.put(
        row + 4,
        col + 10,
        &format_power(bus.tru.input),
        Style::Normal,
    );

    canvas.put(row + 5, col + 2, "OUTPUT:", Style::Dim);
    canvas.put(
        row + 5,
        col + 10,
        &format_power(bus.tru.output),
        Style::Normal,
    );

    canvas.put(row + 6, col + 2, "AMPS:", Style::Dim);
    canvas.put(
        row + 6,
        col + 9,
        &format!("{:>3}A", bus.tru.output.amperage),
        Style::Normal,
    );
}

fn draw_battery_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    bus: &Bus,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, "BATTERY", Style::Accent);
    canvas.hline(row + 2, col + 1, col + width - 2, '─', Style::Dim);

    canvas.put(row + 3, col + 2, "STATE:", Style::Dim);
    canvas.put(
        row + 3,
        col + 10,
        state_text(bus.battery.state),
        style_from_state(bus.battery.state),
    );

    canvas.put(row + 4, col + 2, "TYPE:", Style::Dim);
    canvas.put(
        row + 4,
        col + 9,
        bus.battery.output.current_type.label(),
        Style::Normal,
    );

    canvas.put(row + 5, col + 2, "CHARGE:", Style::Dim);
    canvas.put(
        row + 5,
        col + 11,
        &format!("{:>3}%", bus.battery.charge.min(100)),
        battery_style(bus.battery.charge),
    );

    canvas.put(row + 6, col + 2, "FLOW:", Style::Dim);
    canvas.put(
        row + 6,
        col + 9,
        bus.battery.flow.label(),
        battery_flow_style(bus.battery.flow),
    );
}

fn draw_bus(canvas: &mut Canvas, layout: &Layout, bus: &Bus) {
    draw_bus_section(
        canvas,
        layout.bus_row,
        layout.bus_left_col,
        layout.bus_width,
        "AC BUS L",
        bus.sections[0].powered,
    );

    draw_bus_section(
        canvas,
        layout.bus_row,
        layout.bus_right_col,
        layout.bus_width,
        "AC BUS R",
        bus.sections[1].powered,
    );

    let left_center = layout.bus_left_col + layout.bus_width / 2;

    canvas.vline(
        left_center,
        layout.ac_feed_row + 1,
        layout.bus_row - 1,
        '│',
        Style::Dim,
    );

    let tie_style = if bus.bus_tie.closed() {
        Style::Online
    } else {
        Style::Offline
    };
    let tie_row = layout.bus_row + 1;
    let left_edge = layout.bus_left_col + layout.bus_width;
    let right_edge = layout.bus_right_col - 1;

    canvas.hline(tie_row, left_edge, right_edge, '─', tie_style);
    let tie_label = format!(
        "{} {}",
        bus.bus_tie.name,
        if bus.bus_tie.closed() {
            "CLOSED"
        } else {
            "OPEN"
        }
    );
    canvas.put_centered(layout.bus_row - 1, layout.center_col, &tie_label, tie_style);

    draw_dc_bus_section(
        canvas,
        layout.dc_bus_row,
        layout.center_col.saturating_sub(layout.bus_width / 2),
        layout.bus_width,
        bus,
    );

    canvas.put(
        layout.loads_start_row - 1,
        layout.gen_col,
        "AC L CONSUMERS",
        Style::Dim,
    );
    canvas.put(
        layout.loads_start_row - 1,
        layout.tru_col,
        "DC CONSUMERS",
        Style::Dim,
    );
    canvas.put(
        layout.loads_start_row - 1,
        layout.bat_col,
        "AC R CONSUMERS",
        Style::Dim,
    );
}

fn draw_bus_section(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    label: &str,
    powered: bool,
) {
    canvas.box_outline(row, col, width, 3, Style::Accent);

    let bus_center_row = row + 1;
    let status = if powered { "POWERED" } else { "OFFLINE" };
    let status_style = if powered {
        Style::Online
    } else {
        Style::Offline
    };

    canvas.put(bus_center_row, col + 2, label, Style::Accent);
    canvas.put(bus_center_row, col + 11, status, status_style);
}

fn draw_dc_bus_section(canvas: &mut Canvas, row: usize, col: usize, width: usize, bus: &Bus) {
    canvas.box_outline(row, col, width, 3, Style::Accent);
    canvas.put_char(row, col + width / 2, '┬', Style::Dim);

    let status_style = if bus.dc_bus.powered {
        Style::Online
    } else {
        Style::Offline
    };
    let source = match bus.dc_bus.source {
        DcBusSource::None => "OFF",
        DcBusSource::Tru => "TRU",
        DcBusSource::Battery => "BAT",
    };
    let status = if let Some(power) = bus.dc_bus.power {
        format!("{} {}", source, format_power(power))
    } else {
        source.to_string()
    };

    canvas.put(row + 1, col + 2, "DC BUS", Style::Accent);
    canvas.put(row + 1, col + 10, &status, status_style);
}

fn draw_consumers(canvas: &mut Canvas, layout: &Layout, bus: &Bus) {
    let list_start = layout.loads_start_row;
    let list_end = layout.footer_rule_row - 1;
    let list_capacity = list_end.saturating_sub(list_start) + 1;

    let left_indices = bus
        .consumers
        .iter()
        .enumerate()
        .filter_map(|(idx, consumer)| {
            (consumer.supply == ConsumerSupply::AcBus(BusSectionId::Left)).then_some(idx)
        })
        .collect::<Vec<_>>();
    let dc_indices = bus
        .consumers
        .iter()
        .enumerate()
        .filter_map(|(idx, consumer)| (consumer.supply == ConsumerSupply::DcBus).then_some(idx))
        .collect::<Vec<_>>();
    let right_indices = bus
        .consumers
        .iter()
        .enumerate()
        .filter_map(|(idx, consumer)| {
            (consumer.supply == ConsumerSupply::AcBus(BusSectionId::Right)).then_some(idx)
        })
        .collect::<Vec<_>>();

    draw_consumer_column(
        canvas,
        list_start,
        list_capacity,
        layout.gen_col,
        &left_indices,
        bus,
    );
    draw_consumer_column(
        canvas,
        list_start,
        list_capacity,
        layout.tru_col,
        &dc_indices,
        bus,
    );
    draw_consumer_column(
        canvas,
        list_start,
        list_capacity,
        layout.bat_col,
        &right_indices,
        bus,
    );
}

fn draw_consumer_column(
    canvas: &mut Canvas,
    list_start: usize,
    list_capacity: usize,
    label_col: usize,
    indices: &[usize],
    bus: &Bus,
) {
    let mut visible = 0usize;

    for idx in indices.iter().copied() {
        if visible >= list_capacity {
            break;
        }

        let consumer = &bus.consumers[idx];
        let row = list_start + visible;
        let label = consumer_label(
            idx,
            consumer.name,
            consumer.demand.current_type.label(),
            consumer.demand.voltage,
            consumer.demand.amperage,
            consumer.is_powered,
            consumer.required_power,
        );
        let style = if consumer.is_powered {
            Style::Online
        } else if consumer.required_power {
            Style::Failed
        } else {
            Style::Offline
        };

        canvas.put(row, label_col, &label, style);
        visible += 1;
    }

    if indices.len() > visible && visible > 0 {
        let hidden = indices.len() - visible;
        let row = list_start + visible - 1;
        canvas.put(
            row,
            label_col + 22,
            &format!("+{} more", hidden),
            Style::Dim,
        );
    }
}

fn draw_footer(canvas: &mut Canvas, layout: &Layout, bus: &Bus) {
    canvas.hline(
        layout.footer_rule_row,
        layout.frame_left + 2,
        layout.frame_left + layout.frame_width - 3,
        '─',
        Style::Dim,
    );

    let powered_loads = bus.consumers.iter().filter(|c| c.is_powered).count();
    let required_loads = bus.consumers.iter().filter(|c| c.required_power).count();
    let powered_required_loads = bus
        .consumers
        .iter()
        .filter(|c| c.required_power && c.is_powered)
        .count();

    let left_style = if bus.sections[0].powered {
        Style::Online
    } else {
        Style::Offline
    };
    let right_style = if bus.sections[1].powered {
        Style::Online
    } else {
        Style::Offline
    };
    let tie_style = if bus.bus_tie.closed() {
        Style::Online
    } else {
        Style::Offline
    };
    let dc_style = if bus.dc_bus.powered {
        Style::Online
    } else {
        Style::Offline
    };

    canvas.put(layout.footer_row, 3, "L:", Style::Dim);
    canvas.put(
        layout.footer_row,
        6,
        if bus.sections[0].powered {
            "POWERED"
        } else {
            "OFFLINE"
        },
        left_style,
    );

    canvas.put(layout.footer_row, 17, "R:", Style::Dim);
    canvas.put(
        layout.footer_row,
        20,
        if bus.sections[1].powered {
            "POWERED"
        } else {
            "OFFLINE"
        },
        right_style,
    );

    canvas.put(layout.footer_row, 31, "TIE:", Style::Dim);
    canvas.put(
        layout.footer_row,
        36,
        if bus.bus_tie.closed() { "CLSD" } else { "OPEN" },
        tie_style,
    );

    canvas.put(layout.footer_row, 44, "DC:", Style::Dim);
    canvas.put(layout.footer_row, 48, bus.dc_bus.source.label(), dc_style);

    canvas.put(layout.footer_row, 56, "BAT:", Style::Dim);
    canvas.put(
        layout.footer_row,
        61,
        &format!("{:>3}%", bus.battery.charge),
        battery_style(bus.battery.charge),
    );

    canvas.put(layout.footer_row, 68, "FLOW:", Style::Dim);
    canvas.put(
        layout.footer_row,
        74,
        bus.battery.flow.label(),
        battery_flow_style(bus.battery.flow),
    );

    canvas.put(layout.footer_row, 81, "LD:", Style::Dim);
    canvas.put(
        layout.footer_row,
        85,
        &format!("{}/{}", powered_loads, bus.consumers.len()),
        if powered_required_loads == required_loads {
            Style::Online
        } else {
            Style::Offline
        },
    );

    draw_controls(canvas, layout, bus);
}

fn draw_controls(canvas: &mut Canvas, layout: &Layout, bus: &Bus) {
    let row = layout.controls_row;
    let generator_style = style_from_state(bus.generator.state);
    let battery_style = if bus.battery_master_on {
        Style::Online
    } else {
        Style::Offline
    };
    let tie_style = if bus.bus_tie.closed() {
        Style::Online
    } else {
        Style::Offline
    };

    canvas.put(row, 3, "[G]", Style::Accent);
    canvas.put(row, 7, "GEN", Style::Dim);
    canvas.put(row, 11, state_text(bus.generator.state), generator_style);

    canvas.put(row, 19, "[B]", Style::Accent);
    canvas.put(row, 23, "BAT MASTER", Style::Dim);
    canvas.put(
        row,
        34,
        if bus.battery_master_on { "ON" } else { "OFF" },
        battery_style,
    );

    canvas.put(row, 43, "[T]", Style::Accent);
    canvas.put(row, 47, "BUS TIE", Style::Dim);
    canvas.put(row, 55, bus.bus_tie_mode.label(), tie_style);

    canvas.put(row, 68, "[Q]", Style::Accent);
    canvas.put(row, 72, "QUIT", Style::Dim);
}

fn consumer_label(
    index: usize,
    name: &str,
    current_type: &str,
    voltage: u16,
    amperage: u16,
    is_powered: bool,
    required_power: bool,
) -> String {
    let power = if is_powered { "ON" } else { "OFF" };
    let mode = if required_power { "R" } else { "O" };
    format!(
        "C{:02} {:.6} {}{}/{}A {} {}",
        index, name, current_type, voltage, amperage, power, mode
    )
}

fn format_power(power: ElectricalPower) -> String {
    format!("{} {}V", power.current_type.label(), power.voltage)
}

fn state_text(state: State) -> &'static str {
    match state {
        State::On => "ON",
        State::Off => "OFF",
        State::Failed => "FAIL",
    }
}

fn style_from_state(state: State) -> Style {
    match state {
        State::On => Style::Online,
        State::Off => Style::Offline,
        State::Failed => Style::Failed,
    }
}

fn battery_style(level: u8) -> Style {
    if level >= 60 {
        Style::Online
    } else if level >= 25 {
        Style::Offline
    } else {
        Style::Failed
    }
}

fn battery_flow_style(flow: BatteryFlow) -> Style {
    match flow {
        BatteryFlow::Idle => Style::Dim,
        BatteryFlow::Charging => Style::Online,
        BatteryFlow::Discharging => Style::Offline,
    }
}
