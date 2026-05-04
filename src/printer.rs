use crate::electrical::{
    BatteryFlow, BusId, ConsumerSupply, DcBusSource, ElectricalBusSystem, PowerMeasurement, State,
};
use std::io::{self, Write};

const WIDTH: usize = 112;
const HEIGHT: usize = 42;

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

    fn hline_between(&mut self, row: usize, col_a: usize, col_b: usize, ch: char, style: Style) {
        self.hline(row, col_a.min(col_b), col_a.max(col_b), ch, style);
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
    battery_row: usize,
    battery_col: usize,
    battery_width: usize,
    card_height: usize,
    dc_bus_row: usize,
    dc_bus_col: usize,
    dc_bus_width: usize,
    converter_row: usize,
    tru_col: usize,
    inv_col: usize,
    converter_width: usize,
    ac_bus_row: usize,
    ac_ess_col: usize,
    ac_r_col: usize,
    bus_width: usize,
    generator_row: usize,
    generator_col: usize,
    generator_width: usize,
    loads_left_col: usize,
    loads_dc_col: usize,
    loads_right_col: usize,
    loads_start_row: usize,
    footer_rule_row: usize,
    footer_row: usize,
    controls_row: usize,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            // Hand-tuned terminal coordinates for a fixed-width ECAM-style layout
            frame_left: 1,
            frame_top: 0,
            frame_width: WIDTH - 2,
            frame_height: HEIGHT,
            center_col: WIDTH / 2,
            battery_row: 3,
            battery_col: 35,
            battery_width: 42,
            card_height: 5,
            dc_bus_row: 10,
            dc_bus_col: 36,
            dc_bus_width: 40,
            converter_row: 15,
            tru_col: 12,
            inv_col: 62,
            converter_width: 36,
            ac_bus_row: 23,
            ac_ess_col: 24,
            ac_r_col: 66,
            bus_width: 28,
            generator_row: 28,
            generator_col: 39,
            generator_width: 34,
            loads_left_col: 3,
            loads_dc_col: 39,
            loads_right_col: 78,
            loads_start_row: 35,
            footer_rule_row: HEIGHT - 4,
            footer_row: HEIGHT - 3,
            controls_row: HEIGHT - 2,
        }
    }
}

pub fn print_ecam(bus: &ElectricalBusSystem) {
    let layout = Layout::default();
    let mut canvas = Canvas::new();

    draw_frame(&mut canvas, &layout);
    draw_header(&mut canvas, &layout);
    draw_diagram(&mut canvas, &layout, bus);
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
        "GEN / TRU / BATTERY / INVERTER POWER FLOW",
        Style::Dim,
    );
}

fn draw_diagram(canvas: &mut Canvas, layout: &Layout, bus: &ElectricalBusSystem) {
    draw_battery_card(
        canvas,
        layout.battery_row,
        layout.battery_col,
        layout.battery_width,
        layout.card_height,
        bus,
    );

    draw_dc_bus_section(
        canvas,
        layout.dc_bus_row,
        layout.dc_bus_col,
        layout.dc_bus_width,
        bus,
    );

    draw_tru_card(
        canvas,
        layout.converter_row,
        layout.tru_col,
        layout.converter_width,
        layout.card_height,
        bus,
    );

    draw_inverter_card(
        canvas,
        layout.converter_row,
        layout.inv_col,
        layout.converter_width,
        layout.card_height,
        bus,
    );

    draw_bus_section(
        canvas,
        layout.ac_bus_row,
        layout.ac_ess_col,
        layout.bus_width,
        bus.ac_busses[0].id.label(),
        bus.ac_busses[0].powered,
        bus.ac_busses[0].source.label(),
    );

    draw_bus_section(
        canvas,
        layout.ac_bus_row,
        layout.ac_r_col,
        layout.bus_width,
        bus.ac_busses[1].id.label(),
        bus.ac_busses[1].powered,
        bus.ac_busses[1].source.label(),
    );

    draw_power_source_card(
        canvas,
        layout.generator_row,
        layout.generator_col,
        layout.generator_width,
        layout.card_height,
        "GENERATOR",
        bus.generator.state,
        bus.generator.actual_output,
    );

    draw_power_lines(canvas, layout, bus);
}

fn draw_power_lines(canvas: &mut Canvas, layout: &Layout, bus: &ElectricalBusSystem) {
    // Draw top to bottom so the terminal schematic follows the power path.
    let battery_center = layout.battery_col + layout.battery_width / 2;
    let dc_center = layout.dc_bus_col + layout.dc_bus_width / 2;
    let tru_center = layout.tru_col + layout.converter_width / 2;
    let inv_center = layout.inv_col + layout.converter_width / 2;
    let ess_center = layout.ac_ess_col + layout.bus_width / 2;
    let gen_center = layout.generator_col + layout.generator_width / 2;

    let battery_bottom = layout.battery_row + layout.card_height - 1;
    let dc_top = layout.dc_bus_row;
    let dc_bottom = layout.dc_bus_row + 2;
    let converter_top = layout.converter_row;
    let converter_bottom = layout.converter_row + layout.card_height - 1;
    let ac_top = layout.ac_bus_row;
    let ac_bottom = layout.ac_bus_row + 2;
    let generator_top = layout.generator_row;

    let battery_style = if bus.battery_contactor.closed() {
        battery_flow_style(bus.battery.flow)
    } else {
        Style::Dim
    };
    let dc_style = if bus.dc_bus.powered {
        Style::Online
    } else {
        Style::Dim
    };
    let tru_dc_style = if bus.tru_contactor.closed() {
        Style::Online
    } else {
        Style::Dim
    };
    let tru_ac_style = if bus.tru_input_contactor.closed() {
        Style::Online
    } else {
        Style::Dim
    };
    let inv_style = if bus.inverter_contactor.closed() {
        Style::Online
    } else {
        Style::Dim
    };
    let gen_style = if bus.generator_contactor.closed() {
        Style::Online
    } else {
        Style::Dim
    };
    let ess_style = if bus.ac_busses[0].powered {
        Style::Online
    } else {
        Style::Dim
    };
    let tie_style = if bus.bus_tie.closed() {
        Style::Online
    } else {
        Style::Offline
    };

    // Connection BAT -> DC BUS
    canvas.vline(battery_center, battery_bottom, dc_top, '│', battery_style);
    canvas.put_char(battery_bottom, battery_center, '┬', battery_style);
    canvas.put_char(dc_top, dc_center, '┴', battery_style);
    canvas.put(
        layout.battery_row + layout.card_height,
        dc_center + 2,
        "BAT DC",
        battery_style,
    );

    let dc_branch_row = dc_bottom + 1;
    let dc_drop_row = converter_top - 1;
    let dc_label_row = dc_branch_row + 1;
    let tru_ac_row = converter_bottom + 2;
    let inv_ac_row = converter_bottom + 3;
    let gen_feed_row = ac_bottom + 2;
    let tie_row = layout.ac_bus_row + 1;
    let tie_start = layout.ac_ess_col + layout.bus_width;
    let tie_end = layout.ac_r_col - 1;

    canvas.vline(dc_center, dc_bottom, dc_branch_row, '│', dc_style);

    // Connection DC BUS -> TRU
    canvas.hline_between(dc_branch_row, tru_center, dc_center, '─', tru_dc_style);
    canvas.vline(tru_center, dc_branch_row, dc_drop_row, '│', tru_dc_style);
    canvas.put_char(dc_branch_row, tru_center, '┌', tru_dc_style);
    canvas.put(dc_label_row, tru_center + 2, "TRU DC", tru_dc_style);

    // Connection DC BUS -> INV
    canvas.hline_between(dc_branch_row, dc_center, inv_center, '─', inv_style);
    canvas.vline(inv_center, dc_branch_row, dc_drop_row, '│', inv_style);
    canvas.put_char(dc_branch_row, inv_center, '┐', inv_style);
    canvas.put(dc_label_row, inv_center - 10, "DC TO INV", inv_style);

    // Adaptors
    canvas.put_char(dc_bottom, dc_center, '┬', dc_style);
    canvas.put_char(dc_branch_row, dc_center, '┴', dc_style);
    canvas.put_char(converter_top, tru_center, '┴', tru_dc_style);
    canvas.put_char(converter_top, inv_center, '┴', inv_style);

    // Connection AC ESS (Branch) -> TRU
    canvas.vline(tru_center, converter_bottom, tru_ac_row, '│', tru_ac_style);
    canvas.hline_between(tru_ac_row, tru_center, ess_center, '─', tru_ac_style);
    canvas.put_char(converter_bottom, tru_center, '┬', tru_ac_style);
    canvas.put_char(tru_ac_row, tru_center, '└', tru_ac_style);
    canvas.put(tru_ac_row, tru_center - 11, "AC TO TRU", tru_ac_style);

    // Connection INV -> AC ESS (Branch)
    canvas.vline(inv_center, converter_bottom, inv_ac_row, '│', inv_style);
    canvas.hline_between(inv_ac_row, ess_center, inv_center, '─', inv_style);
    canvas.put_char(converter_bottom, inv_center, '┬', inv_style);
    canvas.put_char(inv_ac_row, inv_center, '┘', inv_style);
    canvas.put(tru_ac_row, inv_center - 8, "INV AC", inv_style);

    // Connection AC ESS (Branch) -> AC ESS
    canvas.vline(ess_center, tru_ac_row, ac_top, '│', ess_style);
    canvas.put_char(inv_ac_row, ess_center, '├', ess_style);
    canvas.put_char(tru_ac_row, ess_center, '┐', tru_ac_style);
    canvas.put_char(ac_top, ess_center, '┴', ess_style);

    canvas.vline(ess_center, ac_bottom, gen_feed_row, '│', gen_style);
    canvas.hline_between(gen_feed_row, ess_center, gen_center, '─', gen_style);
    canvas.vline(gen_center, gen_feed_row, generator_top, '│', gen_style);
    canvas.put_char(ac_bottom, ess_center, '┬', gen_style);
    canvas.put_char(gen_feed_row, ess_center, '└', gen_style);
    canvas.put_char(gen_feed_row, gen_center, '┐', gen_style);
    canvas.put_char(generator_top, gen_center, '┴', gen_style);
    canvas.put(gen_feed_row - 1, ess_center + 2, "GEN AC", gen_style);

    canvas.hline(tie_row, tie_start, tie_end, '─', tie_style);
    canvas.put_centered(
        tie_row,
        tie_start + (tie_end - tie_start) / 2,
        if bus.bus_tie.closed() {
            " TIE CLSD "
        } else {
            " TIE OPEN "
        },
        tie_style,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_power_source_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    title: &str,
    state: State,
    actual_output: PowerMeasurement,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, title, Style::Accent);
    canvas.put(row + 2, col + 2, "STATE:", Style::Dim);
    canvas.put(
        row + 2,
        col + 10,
        state_text(state),
        style_from_state(state),
    );
    canvas.put(row + 3, col + 2, "OUT:", Style::Dim);
    canvas.put(
        row + 3,
        col + 7,
        &format_measurement(actual_output),
        Style::Normal,
    );
}

fn draw_tru_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    bus: &ElectricalBusSystem,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, "TRU", Style::Accent);
    canvas.put(row + 2, col + 2, "STATE:", Style::Dim);
    canvas.put(
        row + 2,
        col + 10,
        state_text(bus.tru.state),
        style_from_state(bus.tru.state),
    );
    canvas.put(row + 2, col + 16, "IN:", Style::Dim);
    canvas.put(
        row + 2,
        col + 20,
        &format_measurement(bus.tru.actual_input),
        Style::Normal,
    );

    canvas.put(row + 3, col + 2, "OUT:", Style::Dim);
    canvas.put(
        row + 3,
        col + 7,
        &format_measurement(bus.tru.actual_output),
        Style::Normal,
    );
}

fn draw_inverter_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    bus: &ElectricalBusSystem,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, "INVERTER", Style::Accent);
    canvas.put(row + 2, col + 2, "STATE:", Style::Dim);
    canvas.put(
        row + 2,
        col + 10,
        state_text(bus.inverter.state),
        style_from_state(bus.inverter.state),
    );
    canvas.put(row + 2, col + 16, "IN:", Style::Dim);
    canvas.put(
        row + 2,
        col + 20,
        &format_measurement(bus.inverter.actual_input),
        Style::Normal,
    );

    canvas.put(row + 3, col + 2, "OUT:", Style::Dim);
    canvas.put(
        row + 3,
        col + 7,
        &format_measurement(bus.inverter.actual_output),
        Style::Normal,
    );
}

fn draw_battery_card(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    bus: &ElectricalBusSystem,
) {
    canvas.box_outline(row, col, width, height, Style::Accent);

    let inner_center = col + width / 2;

    canvas.put_centered(row + 1, inner_center, "BATTERY", Style::Accent);
    canvas.put(row + 2, col + 2, "STATE:", Style::Dim);
    canvas.put(
        row + 2,
        col + 10,
        state_text(bus.battery.state),
        style_from_state(bus.battery.state),
    );
    canvas.put(row + 2, col + 16, "CHG:", Style::Dim);
    canvas.put(
        row + 2,
        col + 21,
        &format!("{:>3}%", bus.battery.charge.min(100)),
        battery_style(bus.battery.charge),
    );

    canvas.put(row + 3, col + 2, "FLOW:", Style::Dim);
    canvas.put(
        row + 3,
        col + 9,
        bus.battery.flow.label(),
        battery_flow_style(bus.battery.flow),
    );
    let voltage_direction = if bus.battery.flow == BatteryFlow::Charging {
        "IN:"
    } else {
        "OUT:"
    };
    let power = if bus.battery.flow == BatteryFlow::Charging {
        bus.battery.actual_input
    } else {
        bus.battery.actual_output
    };

    canvas.put(row + 3, col + 18, voltage_direction, Style::Dim);
    canvas.put(row + 3, col + 23, &format_measurement(power), Style::Normal);
}

fn draw_bus_section(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    label: &str,
    powered: bool,
    source: &str,
) {
    canvas.box_outline(row, col, width, 3, Style::Accent);

    let bus_center_row = row + 1;
    let status = if powered { source } else { "OFF" };
    let status_style = if powered {
        Style::Online
    } else {
        Style::Offline
    };

    canvas.put(bus_center_row, col + 2, label, Style::Accent);
    canvas.put(bus_center_row, col + 15, status, status_style);
}

fn draw_dc_bus_section(
    canvas: &mut Canvas,
    row: usize,
    col: usize,
    width: usize,
    bus: &ElectricalBusSystem,
) {
    canvas.box_outline(row, col, width, 3, Style::Accent);
    let status_style = if bus.dc_bus.powered {
        Style::Online
    } else {
        Style::Offline
    };
    canvas.put_char(row, col + width / 2, '┬', status_style);

    let source = match bus.dc_bus.source {
        DcBusSource::None => "OFF",
        DcBusSource::Tru => "TRU",
        DcBusSource::Battery => "BAT",
    };
    let status = if bus.dc_bus.powered {
        let power = match bus.dc_bus.source {
            DcBusSource::None => PowerMeasurement::zero(crate::electrical::CurrentType::Dc),
            DcBusSource::Tru => bus.tru.actual_output,
            DcBusSource::Battery => bus.battery.actual_output,
        };
        format!("{} {}", source, format_measurement(power))
    } else {
        source.to_string()
    };

    canvas.put(row + 1, col + 2, "DC BUS", Style::Accent);
    canvas.put(row + 1, col + 10, &status, status_style);
}

fn draw_consumers(canvas: &mut Canvas, layout: &Layout, bus: &ElectricalBusSystem) {
    let list_start = layout.loads_start_row;
    let list_end = layout.footer_rule_row - 1;
    let list_capacity = list_end.saturating_sub(list_start) + 1;
    let header_row = list_start.saturating_sub(1);

    let left_indices = bus
        .consumers
        .iter()
        .enumerate()
        .filter_map(|(idx, consumer)| {
            (consumer.supply == ConsumerSupply::AcBus(BusId::AcEss)).then_some(idx)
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
            (consumer.supply == ConsumerSupply::AcBus(BusId::AcBus1)).then_some(idx)
        })
        .collect::<Vec<_>>();

    canvas.put(
        header_row,
        layout.loads_left_col,
        "AC ESS CONSUMERS",
        Style::Dim,
    );
    canvas.put(header_row, layout.loads_dc_col, "DC CONSUMERS", Style::Dim);
    canvas.put(
        header_row,
        layout.loads_right_col,
        "AC R CONSUMERS",
        Style::Dim,
    );

    draw_consumer_column(
        canvas,
        list_start,
        list_capacity,
        layout.loads_left_col,
        &left_indices,
        bus,
    );
    draw_consumer_column(
        canvas,
        list_start,
        list_capacity,
        layout.loads_dc_col,
        &dc_indices,
        bus,
    );
    draw_consumer_column(
        canvas,
        list_start,
        list_capacity,
        layout.loads_right_col,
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
    bus: &ElectricalBusSystem,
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

fn draw_footer(canvas: &mut Canvas, layout: &Layout, bus: &ElectricalBusSystem) {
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

    let ess_style = if bus.ac_busses[0].powered {
        Style::Online
    } else {
        Style::Offline
    };
    let right_style = if bus.ac_busses[1].powered {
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
    let inv_style = style_from_state(bus.inverter.state);

    canvas.put(layout.footer_row, 3, "ESS:", Style::Dim);
    canvas.put(
        layout.footer_row,
        8,
        if bus.ac_busses[0].powered {
            bus.ac_busses[0].source.label()
        } else {
            "OFF"
        },
        ess_style,
    );

    canvas.put(layout.footer_row, 17, "R:", Style::Dim);
    canvas.put(
        layout.footer_row,
        20,
        if bus.ac_busses[1].powered {
            bus.ac_busses[1].source.label()
        } else {
            "OFF"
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

    canvas.put(layout.footer_row, 58, "INV:", Style::Dim);
    canvas.put(
        layout.footer_row,
        63,
        state_text(bus.inverter.state),
        inv_style,
    );

    canvas.put(layout.footer_row, 72, "BAT:", Style::Dim);
    canvas.put(
        layout.footer_row,
        77,
        &format!("{:>3}%", bus.battery.charge),
        battery_style(bus.battery.charge),
    );

    canvas.put(layout.footer_row, 86, "FLOW:", Style::Dim);
    canvas.put(
        layout.footer_row,
        92,
        bus.battery.flow.label(),
        battery_flow_style(bus.battery.flow),
    );

    canvas.put(layout.footer_row, 102, "LD:", Style::Dim);
    canvas.put(
        layout.footer_row,
        106,
        &format!("{}/{}", powered_loads, bus.consumers.len()),
        if powered_required_loads == required_loads {
            Style::Online
        } else {
            Style::Offline
        },
    );

    draw_controls(canvas, layout, bus);
}

fn draw_controls(canvas: &mut Canvas, layout: &Layout, bus: &ElectricalBusSystem) {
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

    canvas.put(row, 24, "[B]", Style::Accent);
    canvas.put(row, 28, "BAT MASTER", Style::Dim);
    canvas.put(
        row,
        39,
        if bus.battery_master_on { "ON" } else { "OFF" },
        battery_style,
    );

    canvas.put(row, 53, "[T]", Style::Accent);
    canvas.put(row, 57, "BUS TIE", Style::Dim);
    canvas.put(row, 65, bus.bus_tie_mode.label(), tie_style);

    canvas.put(row, 86, "[Q]", Style::Accent);
    canvas.put(row, 90, "QUIT", Style::Dim);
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
    // R = required load, O = optional load
    let mode = if required_power { "R" } else { "O" };
    format!(
        "C{:02} {:.6} {}{}/{}A {} {}",
        index, name, current_type, voltage, amperage, power, mode
    )
}

fn format_measurement(power: PowerMeasurement) -> String {
    format!(
        "{}{}V/{}A",
        power.current_type.label(),
        format_compact_number(power.voltage),
        format_compact_number(power.amperage)
    )
}

fn format_compact_number(value: f32) -> String {
    if (value - value.round()).abs() < 0.05 {
        format!("{:.0}", value)
    } else {
        format!("{:.1}", value)
    }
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
