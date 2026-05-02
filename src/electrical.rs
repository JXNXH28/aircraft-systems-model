#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum State {
    On,
    Off,
    Failed,
}

const BATTERY_DISCHARGE_PERCENT_PER_TICK: f32 = 0.05;
const BATTERY_CHARGE_PERCENT_PER_TICK: f32 = 0.10;

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum CurrentType {
    Ac,
    Dc,
}

impl CurrentType {
    pub fn label(self) -> &'static str {
        match self {
            CurrentType::Ac => "AC",
            CurrentType::Dc => "DC",
        }
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub struct ElectricalPower {
    pub current_type: CurrentType,
    pub voltage: u16,
    pub amperage: u16,
}

impl ElectricalPower {
    const fn new(current_type: CurrentType, voltage: u16, amperage: u16) -> ElectricalPower {
        ElectricalPower {
            current_type,
            voltage,
            amperage,
        }
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum BusSectionId {
    Left,
    Right,
}

impl BusSectionId {
    fn index(self) -> usize {
        match self {
            BusSectionId::Left => 0,
            BusSectionId::Right => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BusSectionId::Left => "AC BUS L",
            BusSectionId::Right => "AC BUS R",
        }
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum ElectricalNode {
    Generator,
    Tru,
    Battery,
    DcBus,
    BusSection(BusSectionId),
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum BusTieMode {
    Auto,
    Open,
    Closed,
}

impl BusTieMode {
    pub fn label(self) -> &'static str {
        match self {
            BusTieMode::Auto => "AUTO",
            BusTieMode::Open => "OPEN",
            BusTieMode::Closed => "CLSD",
        }
    }

    fn next(self) -> BusTieMode {
        match self {
            BusTieMode::Auto => BusTieMode::Open,
            BusTieMode::Open => BusTieMode::Closed,
            BusTieMode::Closed => BusTieMode::Auto,
        }
    }
}

pub struct Battery {
    pub charge: u8,
    pub state: State,
    pub output: ElectricalPower,
    pub flow: BatteryFlow,
    charge_percent: f32,
}

pub fn new_battery() -> Battery {
    Battery {
        charge: 100,
        state: State::Off,
        output: ElectricalPower::new(CurrentType::Dc, 28, 50),
        flow: BatteryFlow::Idle,
        charge_percent: 100.0,
    }
}

impl Battery {
    fn update(&mut self, flow: BatteryFlow) {
        if self.state == State::Failed {
            self.flow = BatteryFlow::Idle;
            return;
        }

        self.flow = flow;

        match self.flow {
            BatteryFlow::Charging => {
                self.charge_percent =
                    (self.charge_percent + BATTERY_CHARGE_PERCENT_PER_TICK).min(100.0);
            }
            BatteryFlow::Discharging => {
                self.charge_percent =
                    (self.charge_percent - BATTERY_DISCHARGE_PERCENT_PER_TICK).max(0.0);
            }
            BatteryFlow::Idle => {}
        }

        self.sync_charge();
    }

    fn sync_charge(&mut self) {
        self.charge = self.charge_percent.floor() as u8;
    }

    pub fn available(&self) -> bool {
        self.state != State::Failed && self.charge_percent > 0.0
    }

    #[allow(dead_code)]
    pub fn charge_percent(&self) -> f32 {
        self.charge_percent
    }

    #[allow(dead_code)]
    pub fn set_charge(&mut self, charge_percent: f32) {
        self.charge_percent = charge_percent.clamp(0.0, 100.0);
        self.sync_charge();
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum BatteryFlow {
    Idle,
    Charging,
    Discharging,
}

impl BatteryFlow {
    pub fn label(self) -> &'static str {
        match self {
            BatteryFlow::Idle => "IDLE",
            BatteryFlow::Charging => "CHG",
            BatteryFlow::Discharging => "DISCHG",
        }
    }
}

pub struct Generator {
    pub state: State,
    pub output: ElectricalPower,
}

pub fn new_generator() -> Generator {
    Generator {
        state: State::On,
        output: ElectricalPower::new(CurrentType::Ac, 115, 400),
    }
}

impl Generator {
    fn update(&mut self) {}

    pub fn available(&self) -> bool {
        self.state == State::On
    }
}

pub struct Tru {
    pub state: State,
    pub input: ElectricalPower,
    pub output: ElectricalPower,
}

pub fn new_tru() -> Tru {
    Tru {
        state: State::Off,
        input: ElectricalPower::new(CurrentType::Ac, 115, 100),
        output: ElectricalPower::new(CurrentType::Dc, 28, 100),
    }
}

impl Tru {
    fn update(&mut self, generator_available: bool) {
        if self.state == State::Failed {
            return;
        }

        self.state = if generator_available {
            State::On
        } else {
            State::Off
        };
    }

    pub fn active(&self) -> bool {
        self.state == State::On
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum DcBusSource {
    None,
    Tru,
    Battery,
}

impl DcBusSource {
    pub fn label(self) -> &'static str {
        match self {
            DcBusSource::None => "NONE",
            DcBusSource::Tru => "TRU",
            DcBusSource::Battery => "BAT",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DcBus {
    pub powered: bool,
    pub source: DcBusSource,
    pub power: Option<ElectricalPower>,
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum ConsumerSupply {
    AcBus(BusSectionId),
    DcBus,
}

impl ConsumerSupply {
    pub fn label(self) -> &'static str {
        match self {
            ConsumerSupply::AcBus(section) => section.label(),
            ConsumerSupply::DcBus => "DC BUS",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Relay {
    pub normally_open: bool,
    pub coil_energized: bool,
}

impl Relay {
    pub fn normally_open() -> Relay {
        Relay {
            normally_open: true,
            coil_energized: false,
        }
    }

    pub fn contact_closed(&self) -> bool {
        if self.normally_open {
            self.coil_energized
        } else {
            !self.coil_energized
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Contactor {
    pub name: &'static str,
    pub from: ElectricalNode,
    pub to: ElectricalNode,
    pub relay: Relay,
}

impl Contactor {
    fn new(name: &'static str, from: ElectricalNode, to: ElectricalNode) -> Contactor {
        Contactor {
            name,
            from,
            to,
            relay: Relay::normally_open(),
        }
    }

    pub fn closed(&self) -> bool {
        self.relay.contact_closed()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BusSection {
    pub id: BusSectionId,
    pub powered: bool,
    pub power: Option<ElectricalPower>,
}

pub struct Bus {
    pub powered: bool,
    pub generator: Generator,
    pub tru: Tru,
    pub battery: Battery,
    pub dc_bus: DcBus,
    pub sections: [BusSection; 2],
    pub generator_contactor: Contactor,
    pub tru_contactor: Contactor,
    pub battery_contactor: Contactor,
    pub bus_tie: Contactor,
    pub bus_tie_mode: BusTieMode,
    pub battery_master_on: bool,
    pub fault_isolation_active: bool,
    pub consumers: Vec<Consumer>,
}

pub fn build_bus(generator: Generator, battery: Battery, consumers: Vec<Consumer>) -> Bus {
    Bus {
        powered: false,
        generator,
        tru: new_tru(),
        battery,
        dc_bus: DcBus {
            powered: false,
            source: DcBusSource::None,
            power: None,
        },
        sections: [
            BusSection {
                id: BusSectionId::Left,
                powered: false,
                power: None,
            },
            BusSection {
                id: BusSectionId::Right,
                powered: false,
                power: None,
            },
        ],
        generator_contactor: Contactor::new(
            "GEN LINE",
            ElectricalNode::Generator,
            ElectricalNode::BusSection(BusSectionId::Left),
        ),
        tru_contactor: Contactor::new("TRU LINE", ElectricalNode::Tru, ElectricalNode::DcBus),
        battery_contactor: Contactor::new(
            "BAT LINE",
            ElectricalNode::Battery,
            ElectricalNode::DcBus,
        ),
        bus_tie: Contactor::new(
            "BUS TIE",
            ElectricalNode::BusSection(BusSectionId::Left),
            ElectricalNode::BusSection(BusSectionId::Right),
        ),
        bus_tie_mode: BusTieMode::Auto,
        battery_master_on: true,
        fault_isolation_active: false,
        consumers,
    }
}

impl Bus {
    pub fn update(&mut self) {
        self.generator.update();
        self.tru.update(self.generator.available());

        let generator_available = self.generator.available();
        let tru_available = self.tru.active();
        let battery_failed = self.battery.state == State::Failed;
        let battery_can_connect = self.battery_master_on && !battery_failed;
        let battery_can_discharge = battery_can_connect && self.battery.available();

        self.generator_contactor.relay.coil_energized = generator_available;
        self.tru_contactor.relay.coil_energized = tru_available;

        // Keep the battery tied to the DC bus when it can either supply the bus
        // or receive charge from the TRU.
        self.battery_contactor.relay.coil_energized =
            battery_can_connect && (battery_can_discharge || tru_available);

        let left_has_local_feed = generator_available && self.generator_contactor.closed();
        let right_has_local_feed = false;
        self.bus_tie.relay.coil_energized = match self.bus_tie_mode {
            BusTieMode::Auto => {
                !self.fault_isolation_active && (left_has_local_feed ^ right_has_local_feed)
            }
            BusTieMode::Open => false,
            BusTieMode::Closed => !self.fault_isolation_active,
        };

        let powered_nodes =
            self.powered_nodes(generator_available, tru_available, battery_can_discharge);

        for section in self.sections.iter_mut() {
            section.powered = powered_nodes.contains(&ElectricalNode::BusSection(section.id));
            section.power = section.powered.then_some(self.generator.output);
        }

        self.dc_bus.source = if self.tru_contactor.closed() && tru_available {
            DcBusSource::Tru
        } else if self.battery_contactor.closed() && battery_can_discharge {
            DcBusSource::Battery
        } else {
            DcBusSource::None
        };
        self.dc_bus.powered = self.dc_bus.source != DcBusSource::None;
        self.dc_bus.power = match self.dc_bus.source {
            DcBusSource::None => None,
            DcBusSource::Tru => Some(self.tru.output),
            DcBusSource::Battery => Some(self.battery.output),
        };

        self.powered = self.sections.iter().any(|section| section.powered) || self.dc_bus.powered;

        self.battery.state = if battery_failed {
            State::Failed
        } else if self.battery_contactor.closed() {
            State::On
        } else {
            State::Off
        };

        let battery_flow = if battery_failed || !battery_can_connect {
            BatteryFlow::Idle
        } else if self.dc_bus.source == DcBusSource::Tru && self.battery.charge < 100 {
            BatteryFlow::Charging
        } else if self.dc_bus.source == DcBusSource::Battery {
            BatteryFlow::Discharging
        } else {
            BatteryFlow::Idle
        };

        self.battery.update(battery_flow);

        let dc_bus_power = self.dc_bus.power;
        let section_power = self.sections.map(|section| section.power);

        for consumer in self.consumers.iter_mut() {
            let supply_power = match consumer.supply {
                ConsumerSupply::AcBus(section) => section_power[section.index()],
                ConsumerSupply::DcBus => dc_bus_power,
            };
            consumer.update(supply_power);
        }
    }

    pub fn toggle_generator(&mut self) {
        self.generator.state = match self.generator.state {
            State::On => State::Off,
            State::Off => State::On,
            State::Failed => State::Failed,
        };
    }

    pub fn toggle_battery_master(&mut self) {
        self.battery_master_on = !self.battery_master_on;
    }

    pub fn cycle_bus_tie_mode(&mut self) {
        self.bus_tie_mode = self.bus_tie_mode.next();
    }

    #[allow(dead_code)]
    pub fn add_consumer(&mut self, consumer: Consumer) {
        self.consumers.push(consumer);
    }

    #[allow(dead_code)]
    pub fn section_powered(&self, section: BusSectionId) -> bool {
        self.sections[section.index()].powered
    }

    pub fn contactors(&self) -> [&Contactor; 4] {
        [
            &self.generator_contactor,
            &self.tru_contactor,
            &self.battery_contactor,
            &self.bus_tie,
        ]
    }

    #[allow(dead_code)]
    pub fn print_status(&self) {
        println!("--- ELECTRICAL SYSTEM ---");

        println!(
            "Bus: {}",
            if self.powered {
                "POWERED"
            } else {
                "NOT POWERED"
            }
        );

        for section in self.sections {
            println!("{}: powered={}", section.id.label(), section.powered);
        }

        println!(
            "Generator: {:?} {} {}V {}A",
            self.generator.state,
            self.generator.output.current_type.label(),
            self.generator.output.voltage,
            self.generator.output.amperage
        );

        println!(
            "TRU: {:?} input={} {}V output={} {}V {}A",
            self.tru.state,
            self.tru.input.current_type.label(),
            self.tru.input.voltage,
            self.tru.output.current_type.label(),
            self.tru.output.voltage,
            self.tru.output.amperage
        );

        println!(
            "DC Bus: powered={} source={}",
            self.dc_bus.powered,
            self.dc_bus.source.label()
        );

        println!(
            "Battery: state={:?}, type={}, charge={}%, flow={}",
            self.battery.state,
            self.battery.output.current_type.label(),
            self.battery.charge,
            self.battery.flow.label()
        );

        println!("Contactors:");
        for contactor in self.contactors() {
            println!(
                "  {}: coil={} closed={}",
                contactor.name,
                contactor.relay.coil_energized,
                contactor.closed()
            );
        }

        println!("Consumers:");

        for (i, consumer) in self.consumers.iter().enumerate() {
            println!(
                "  [{}] {} source={} load={} {}V {}A required={} powered={}",
                i,
                consumer.name,
                consumer.supply.label(),
                consumer.demand.current_type.label(),
                consumer.demand.voltage,
                consumer.demand.amperage,
                consumer.required_power,
                consumer.is_powered
            );
        }

        println!("-------------------------\n");
    }

    fn powered_nodes(
        &self,
        generator_available: bool,
        tru_available: bool,
        battery_can_discharge: bool,
    ) -> Vec<ElectricalNode> {
        let mut powered = Vec::new();

        if generator_available {
            powered.push(ElectricalNode::Generator);
        }

        if tru_available {
            powered.push(ElectricalNode::Tru);
        }

        if battery_can_discharge {
            powered.push(ElectricalNode::Battery);
        }

        loop {
            let mut changed = false;

            for contactor in self.contactors() {
                if !contactor.closed() {
                    continue;
                }

                let from_powered = powered.contains(&contactor.from);
                let to_powered = powered.contains(&contactor.to);

                if from_powered && !to_powered {
                    powered.push(contactor.to);
                    changed = true;
                }

                if to_powered && !from_powered {
                    powered.push(contactor.from);
                    changed = true;
                }
            }

            if !changed {
                break;
            }
        }

        powered
    }
}

pub struct Consumer {
    pub name: &'static str,
    pub required_power: bool,
    pub is_powered: bool,
    pub supply: ConsumerSupply,
    pub demand: ElectricalPower,
}

#[allow(dead_code)]
pub fn new_consumer(required_power: bool) -> Consumer {
    new_consumer_on(required_power, BusSectionId::Left)
}

pub fn new_consumer_on(required_power: bool, section: BusSectionId) -> Consumer {
    new_ac_consumer_on("AC LOAD", required_power, section, 5)
}

pub fn new_ac_consumer_on(
    name: &'static str,
    required_power: bool,
    section: BusSectionId,
    amperage: u16,
) -> Consumer {
    Consumer {
        name,
        required_power,
        is_powered: false,
        supply: ConsumerSupply::AcBus(section),
        demand: ElectricalPower::new(CurrentType::Ac, 115, amperage),
    }
}

pub fn new_dc_consumer(name: &'static str, required_power: bool, amperage: u16) -> Consumer {
    Consumer {
        name,
        required_power,
        is_powered: false,
        supply: ConsumerSupply::DcBus,
        demand: ElectricalPower::new(CurrentType::Dc, 28, amperage),
    }
}

impl Consumer {
    fn update(&mut self, bus_power: Option<ElectricalPower>) {
        self.is_powered = bus_power.is_some_and(|power| {
            power.current_type == self.demand.current_type && power.voltage == self.demand.voltage
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_feeds_ac_buses_and_tru_powers_dc_bus() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.battery.set_charge(50.0);

        bus.update();

        assert!(bus.section_powered(BusSectionId::Left));
        assert!(bus.section_powered(BusSectionId::Right));
        assert!(bus.generator_contactor.closed());
        assert!(bus.tru_contactor.closed());
        assert!(bus.battery_contactor.closed());
        assert!(bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
        assert_eq!(bus.generator.output.current_type, CurrentType::Ac);
        assert_eq!(bus.tru.output.current_type, CurrentType::Dc);
        assert_eq!(bus.battery.output.current_type, CurrentType::Dc);
        assert_eq!(bus.battery.state, State::On);
        assert_eq!(bus.battery.flow, BatteryFlow::Charging);
        assert!(bus.battery.charge_percent() > 50.0);
    }

    #[test]
    fn battery_powers_only_dc_bus_when_generator_is_off() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.generator.state = State::Off;
        bus.battery.set_charge(80.0);

        bus.update();

        assert!(!bus.section_powered(BusSectionId::Left));
        assert!(!bus.section_powered(BusSectionId::Right));
        assert!(!bus.generator_contactor.closed());
        assert!(!bus.tru_contactor.closed());
        assert!(bus.battery_contactor.closed());
        assert!(!bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert_eq!(bus.battery.state, State::On);
        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
        assert!(bus.battery.charge_percent() < 80.0);
    }

    #[test]
    fn fault_isolation_keeps_split_bus_sections_separate() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.fault_isolation_active = true;

        bus.update();

        assert!(bus.section_powered(BusSectionId::Left));
        assert!(!bus.section_powered(BusSectionId::Right));
        assert!(!bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
    }

    #[test]
    fn battery_master_prevents_dc_battery_feed() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.generator.state = State::Off;
        bus.battery_master_on = false;

        bus.update();

        assert!(!bus.section_powered(BusSectionId::Left));
        assert!(!bus.section_powered(BusSectionId::Right));
        assert!(!bus.dc_bus.powered);
        assert!(!bus.battery_contactor.closed());
        assert_eq!(bus.battery.state, State::Off);
        assert_eq!(bus.battery.flow, BatteryFlow::Idle);
    }

    #[test]
    fn bus_tie_open_mode_overrides_auto_connection() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.bus_tie_mode = BusTieMode::Open;

        bus.update();

        assert!(bus.section_powered(BusSectionId::Left));
        assert!(!bus.section_powered(BusSectionId::Right));
        assert!(!bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
    }

    #[test]
    fn bus_tie_closed_mode_connects_sections() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.bus_tie_mode = BusTieMode::Closed;

        bus.update();

        assert!(bus.section_powered(BusSectionId::Left));
        assert!(bus.section_powered(BusSectionId::Right));
        assert!(bus.bus_tie.closed());
    }

    #[test]
    fn battery_charge_is_clamped_at_full() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.battery.set_charge(99.95);

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
        assert_eq!(bus.battery.charge, 100);
        assert_eq!(bus.battery.charge_percent(), 100.0);
    }

    #[test]
    fn empty_battery_cannot_power_dc_bus_without_tru() {
        let mut bus = build_bus(new_generator(), new_battery(), Vec::new());
        bus.generator.state = State::Off;
        bus.battery.set_charge(0.0);

        bus.update();

        assert!(!bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::None);
        assert_eq!(bus.battery.flow, BatteryFlow::Idle);
    }

    #[test]
    fn ac_consumer_is_powered_by_matching_ac_bus() {
        let consumers = vec![new_ac_consumer_on("PUMP", true, BusSectionId::Left, 12)];
        let mut bus = build_bus(new_generator(), new_battery(), consumers);

        bus.update();

        assert_eq!(bus.consumers[0].demand.current_type, CurrentType::Ac);
        assert_eq!(bus.consumers[0].demand.voltage, 115);
        assert_eq!(bus.consumers[0].demand.amperage, 12);
        assert!(bus.consumers[0].is_powered);
    }

    #[test]
    fn dc_battery_bus_does_not_power_ac_consumers() {
        let consumers = vec![new_ac_consumer_on("FAN", false, BusSectionId::Right, 7)];
        let mut bus = build_bus(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;

        bus.update();

        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert!(!bus.consumers[0].is_powered);
    }

    #[test]
    fn dc_consumer_is_powered_by_tru_when_generator_is_on() {
        let consumers = vec![new_dc_consumer("LIGHTS", true, 4)];
        let mut bus = build_bus(new_generator(), new_battery(), consumers);

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
        assert_eq!(bus.consumers[0].supply, ConsumerSupply::DcBus);
        assert_eq!(bus.consumers[0].demand.current_type, CurrentType::Dc);
        assert_eq!(bus.consumers[0].demand.voltage, 28);
        assert_eq!(bus.consumers[0].demand.amperage, 4);
        assert!(bus.consumers[0].is_powered);
    }

    #[test]
    fn battery_powers_dc_consumers_when_generator_is_off() {
        let consumers = vec![new_dc_consumer("RADIO", true, 6)];
        let mut bus = build_bus(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
        assert!(bus.consumers[0].is_powered);
    }

    #[test]
    fn dc_consumers_are_unpowered_when_dc_bus_is_offline() {
        let consumers = vec![new_dc_consumer("CABIN", false, 3)];
        let mut bus = build_bus(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;
        bus.battery_master_on = false;

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::None);
        assert!(!bus.consumers[0].is_powered);
    }
}
