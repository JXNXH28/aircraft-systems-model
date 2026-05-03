#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum State {
    On,
    Off,
    Failed,
}

// Reference values for the simple battery charge / discharge model
const BATTERY_REFERENCE_DISCHARGE_PERCENT_PER_TICK: f32 = 0.05;
const BATTERY_REFERENCE_DISCHARGE_WATTS: f32 = 2_500.0;
const BATTERY_REFERENCE_CHARGE_PERCENT_PER_TICK: f32 = 0.10;
const BATTERY_REFERENCE_CHARGE_WATTS: f32 = 280.0;
const BATTERY_EMPTY_VOLTAGE: f32 = 22.0;
const BATTERY_FULL_VOLTAGE: f32 = 25.2;
const BATTERY_CHARGE_CURRENT_AMPS: f32 = 10.0;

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

#[derive(PartialEq, Debug, Clone, Copy)]
pub struct PowerMeasurement {
    pub current_type: CurrentType,
    pub voltage: f32,
    pub amperage: f32,
}

impl PowerMeasurement {
    pub const fn new(current_type: CurrentType, voltage: f32, amperage: f32) -> PowerMeasurement {
        PowerMeasurement {
            current_type,
            voltage,
            amperage,
        }
    }

    pub const fn zero(current_type: CurrentType) -> PowerMeasurement {
        PowerMeasurement::new(current_type, 0.0, 0.0)
    }
}

// Different Busses
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum BusId {
    AcEss,
    AcBus1,
}

impl BusId {
    fn index(self) -> usize {
        match self {
            BusId::AcEss => 0,
            BusId::AcBus1 => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BusId::AcEss => "AC ESS BUS",
            BusId::AcBus1 => "AC BUS 1",
        }
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum ElectricalNode {
    Generator,
    Inverter,
    Tru,
    Battery,
    DcBus,
    BusSection(BusId),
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
            // Simplified Auto behaviour, more refined in ElectricalBusSystem::update
            BusTieMode::Auto => BusTieMode::Open,
            BusTieMode::Open => BusTieMode::Closed,
            BusTieMode::Closed => BusTieMode::Auto,
        }
    }
}

pub struct Battery {
    pub charge: u8,
    pub state: State,
    pub voltage: f32,
    pub actual_input: PowerMeasurement,
    pub actual_output: PowerMeasurement,
    pub output: ElectricalPower,
    pub flow: BatteryFlow,
    charge_percent: f32,
}

pub fn new_battery() -> Battery {
    Battery {
        charge: 100,
        state: State::Off,
        voltage: BATTERY_FULL_VOLTAGE,
        actual_input: PowerMeasurement::zero(CurrentType::Dc),
        actual_output: PowerMeasurement::zero(CurrentType::Dc),
        output: ElectricalPower::new(CurrentType::Dc, 28, 50),
        flow: BatteryFlow::Idle,
        charge_percent: 100.0,
    }
}

impl Battery {
    fn update(&mut self, flow: BatteryFlow, charging_power: Option<ElectricalPower>) {
        if self.state == State::Failed {
            self.flow = BatteryFlow::Idle;
            self.voltage = 0.0;
            return;
        }

        self.flow = flow;
        self.sync_voltage(charging_power);
    }

    fn apply_power_flow(
        &mut self,
        input_watts: f32,
        output_watts: f32,
        charging_power: Option<ElectricalPower>,
    ) {
        if self.state == State::Failed {
            self.flow = BatteryFlow::Idle;
            self.voltage = 0.0;
            return;
        }

        // Charge movement is scaled by actual watts, so voltage and load both affect the rate
        let charge_delta = match self.flow {
            BatteryFlow::Charging => percent_delta_for_watts(
                input_watts,
                BATTERY_REFERENCE_CHARGE_WATTS,
                BATTERY_REFERENCE_CHARGE_PERCENT_PER_TICK,
            ),
            BatteryFlow::Discharging => -percent_delta_for_watts(
                output_watts,
                BATTERY_REFERENCE_DISCHARGE_WATTS,
                BATTERY_REFERENCE_DISCHARGE_PERCENT_PER_TICK,
            ),
            BatteryFlow::Idle => 0.0,
        };

        self.charge_percent = (self.charge_percent + charge_delta).clamp(0.0, 100.0);
        self.sync_charge();
        self.sync_voltage(charging_power);
    }

    fn sync_charge(&mut self) {
        self.charge = self.charge_percent.floor() as u8;
    }

    // get voltage of battery (or charging power source)
    // TODO: switch master battery state var from percentage to voltage
    fn sync_voltage(&mut self, charging_power: Option<ElectricalPower>) {
        self.voltage = if self.flow == BatteryFlow::Charging {
            charging_power
                .filter(|power| power.current_type == CurrentType::Dc)
                .map(|power| power.voltage as f32)
                .unwrap_or_else(|| self.open_circuit_voltage())
        } else {
            self.open_circuit_voltage()
        };
    }

    // calculate voltage from SOC
    fn open_circuit_voltage(&self) -> f32 {
        let charge_ratio = self.charge_percent / 100.0;
        BATTERY_EMPTY_VOLTAGE + (BATTERY_FULL_VOLTAGE - BATTERY_EMPTY_VOLTAGE) * charge_ratio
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
        self.sync_voltage(None);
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
    pub actual_output: PowerMeasurement,
}

pub fn new_generator() -> Generator {
    Generator {
        state: State::On,
        output: ElectricalPower::new(CurrentType::Ac, 115, 400),
        actual_output: PowerMeasurement::zero(CurrentType::Ac),
    }
}

impl Generator {
    fn update(&mut self) {}

    pub fn available(&self) -> bool {
        self.state == State::On
    }
}

// TODO: make more physically accurate (efficiency, different loads etc)
pub struct Inverter {
    pub state: State,
    pub input: ElectricalPower,
    pub output: ElectricalPower,
    pub actual_input: PowerMeasurement,
    pub actual_output: PowerMeasurement,
}

pub fn new_inverter() -> Inverter {
    Inverter {
        state: State::Off,
        input: ElectricalPower::new(CurrentType::Dc, 28, 30),
        output: ElectricalPower::new(CurrentType::Ac, 115, 30),
        actual_input: PowerMeasurement::zero(CurrentType::Dc),
        actual_output: PowerMeasurement::zero(CurrentType::Ac),
    }
}

impl Inverter {
    fn update(&mut self, battery_available: bool) {
        if self.state == State::Failed {
            return;
        }

        self.state = if battery_available {
            State::On
        } else {
            State::Off
        };
    }

    pub fn active(&self) -> bool {
        self.state == State::On
    }
}

pub struct Tru {
    pub state: State,
    pub input: ElectricalPower,
    pub output: ElectricalPower,
    pub actual_input: PowerMeasurement,
    pub actual_output: PowerMeasurement,
}

pub fn new_tru() -> Tru {
    Tru {
        state: State::Off,
        input: ElectricalPower::new(CurrentType::Ac, 115, 100),
        output: ElectricalPower::new(CurrentType::Dc, 28, 100),
        actual_input: PowerMeasurement::zero(CurrentType::Ac),
        actual_output: PowerMeasurement::zero(CurrentType::Dc),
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
pub enum AcBusSource {
    None,
    Generator,
    Inverter,
    BusTie,
}

impl AcBusSource {
    pub fn label(self) -> &'static str {
        match self {
            AcBusSource::None => "OFF",
            AcBusSource::Generator => "GEN",
            AcBusSource::Inverter => "INV",
            AcBusSource::BusTie => "TIE",
        }
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum ConsumerSupply {
    AcBus(BusId),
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
pub struct AcBus {
    pub id: BusId,
    pub powered: bool,
    pub power: Option<ElectricalPower>,
    pub source: AcBusSource,
}

pub struct ElectricalBusSystem {
    pub powered: bool,
    pub generator: Generator,
    pub inverter: Inverter,
    pub tru: Tru,
    pub battery: Battery,
    pub dc_bus: DcBus,
    pub ac_busses: [AcBus; 2],
    pub generator_contactor: Contactor,
    pub inverter_contactor: Contactor,
    pub tru_input_contactor: Contactor,
    pub tru_contactor: Contactor,
    pub battery_contactor: Contactor,
    pub bus_tie: Contactor,
    pub bus_tie_mode: BusTieMode,
    pub battery_master_on: bool,
    pub fault_isolation_active: bool, // not used yet
    pub consumers: Vec<Consumer>,
}

// TODO: make fully customizable
pub fn build_bus_system(
    generator: Generator,
    battery: Battery,
    consumers: Vec<Consumer>,
) -> ElectricalBusSystem {
    ElectricalBusSystem {
        powered: false,
        generator,
        inverter: new_inverter(),
        tru: new_tru(),
        battery,
        dc_bus: DcBus {
            powered: false,
            source: DcBusSource::None,
            power: None,
        },
        ac_busses: [
            AcBus {
                id: BusId::AcEss,
                powered: false,
                power: None,
                source: AcBusSource::None,
            },
            AcBus {
                id: BusId::AcBus1,
                powered: false,
                power: None,
                source: AcBusSource::None,
            },
        ],
        generator_contactor: Contactor::new(
            "GEN LINE",
            ElectricalNode::Generator,
            ElectricalNode::BusSection(BusId::AcEss),
        ),
        inverter_contactor: Contactor::new(
            "INV LINE",
            ElectricalNode::Inverter,
            ElectricalNode::BusSection(BusId::AcEss),
        ),
        tru_input_contactor: Contactor::new(
            "ESS TRU",
            ElectricalNode::BusSection(BusId::AcEss),
            ElectricalNode::Tru,
        ),
        tru_contactor: Contactor::new("TRU DC LINE", ElectricalNode::Tru, ElectricalNode::DcBus),
        battery_contactor: Contactor::new(
            "BAT LINE",
            ElectricalNode::Battery,
            ElectricalNode::DcBus,
        ),
        bus_tie: Contactor::new(
            "BUS TIE",
            ElectricalNode::BusSection(BusId::AcEss),
            ElectricalNode::BusSection(BusId::AcBus1),
        ),
        bus_tie_mode: BusTieMode::Auto,
        battery_master_on: true,
        fault_isolation_active: false,
        consumers,
    }
}

impl ElectricalBusSystem {
    pub fn update(&mut self) {
        // Update AC sources first, then derive DC state, then battery flow and measurements.
        self.generator.update();

        let generator_available = self.generator.available();
        let battery_failed = self.battery.state == State::Failed;
        let battery_can_connect = self.battery_master_on && !battery_failed;
        let battery_can_discharge = battery_can_connect && self.battery.available();
        let inverter_available = !generator_available && battery_can_discharge;

        self.inverter.update(inverter_available);

        self.generator_contactor.relay.coil_energized = generator_available;
        self.inverter_contactor.relay.coil_energized = self.inverter.active();

        let left_normal_feed = generator_available && self.generator_contactor.closed();
        self.bus_tie.relay.coil_energized = match self.bus_tie_mode {
            // Auto only ties the right bus when the left side has normal generator feed.
            BusTieMode::Auto => !self.fault_isolation_active && left_normal_feed,
            BusTieMode::Open => false,
            BusTieMode::Closed => !self.fault_isolation_active,
        };

        let ess_source = if left_normal_feed {
            AcBusSource::Generator
        } else if self.inverter_contactor.closed() && self.inverter.active() {
            AcBusSource::Inverter
        } else {
            AcBusSource::None
        };
        let ess_power = match ess_source {
            AcBusSource::Generator => Some(self.generator.output),
            AcBusSource::Inverter => Some(self.inverter.output),
            AcBusSource::None | AcBusSource::BusTie => None,
        };
        let right_source = if self.bus_tie.closed() && ess_power.is_some() {
            AcBusSource::BusTie
        } else {
            AcBusSource::None
        };
        let right_power = if right_source == AcBusSource::BusTie {
            ess_power
        } else {
            None
        };

        self.ac_busses[BusId::AcEss.index()].source = ess_source;
        self.ac_busses[BusId::AcEss.index()].power = ess_power;
        self.ac_busses[BusId::AcEss.index()].powered = ess_power.is_some();
        self.ac_busses[BusId::AcBus1.index()].source = right_source;
        self.ac_busses[BusId::AcBus1.index()].power = right_power;
        self.ac_busses[BusId::AcBus1.index()].powered = right_power.is_some();

        self.tru_input_contactor.relay.coil_energized = ess_source == AcBusSource::Generator;
        let tru_available = self.tru_input_contactor.closed();
        self.tru.update(tru_available);
        self.tru_contactor.relay.coil_energized = self.tru.active();

        // Keep the battery tied to the DC bus when it can either supply the bus
        // or receive charge from the TRU.
        self.battery_contactor.relay.coil_energized =
            battery_can_connect && (battery_can_discharge || self.tru.active());

        if self.tru_contactor.closed() && self.tru.active() {
            self.dc_bus.source = DcBusSource::Tru;
            self.dc_bus.power = Some(self.tru.output);
        } else if self.battery_contactor.closed() && battery_can_discharge {
            self.dc_bus.source = DcBusSource::Battery;
            self.dc_bus.power = Some(self.battery.output);
        } else {
            self.dc_bus.source = DcBusSource::None;
            self.dc_bus.power = None;
        }
        self.dc_bus.powered = self.dc_bus.source != DcBusSource::None;

        self.powered = self.ac_busses.iter().any(|section| section.powered) || self.dc_bus.powered;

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
        } else if self.dc_bus.source == DcBusSource::Battery || self.inverter.active() {
            BatteryFlow::Discharging
        } else {
            BatteryFlow::Idle
        };

        self.battery.update(battery_flow, self.dc_bus.power);

        let dc_bus_power = self.dc_bus.power;
        let section_power = self.ac_busses.map(|section| section.power);

        let left_load = self.consumer_load(ConsumerSupply::AcBus(BusId::AcEss), ess_power);
        let right_load = self.consumer_load(ConsumerSupply::AcBus(BusId::AcBus1), right_power);
        let dc_load = self.consumer_load(ConsumerSupply::DcBus, dc_bus_power);
        let tied_ac_load = left_load
            + if right_source == AcBusSource::BusTie {
                right_load
            } else {
                0.0
            };

        let battery_charge_current = if self.battery.flow == BatteryFlow::Charging {
            BATTERY_CHARGE_CURRENT_AMPS
        } else {
            0.0
        };

        let inverter_output_current = if self.inverter.active() {
            tied_ac_load
        } else {
            0.0
        };
        let inverter_output_watts = if self.inverter.active() {
            watts(
                self.inverter.output.current_type,
                self.inverter.output.voltage as f32,
                inverter_output_current,
            )
        } else {
            0.0
        };
        let battery_dc_load_watts = if self.dc_bus.source == DcBusSource::Battery {
            watts(CurrentType::Dc, self.battery.voltage, dc_load)
        } else {
            0.0
        };
        let battery_charge_watts = if battery_charge_current > 0.0 {
            watts(
                CurrentType::Dc,
                self.battery.voltage,
                battery_charge_current,
            )
        } else {
            0.0
        };

        self.battery.apply_power_flow(
            battery_charge_watts,
            battery_dc_load_watts + inverter_output_watts,
            self.dc_bus.power,
        );

        let inverter_input_current = if inverter_output_watts > 0.0 && self.battery.voltage > 0.0 {
            inverter_output_watts / self.battery.voltage
        } else {
            0.0
        };

        let tru_output_current = if self.tru.active() {
            dc_load + battery_charge_current
        } else {
            0.0
        };
        let tru_input_current = if tru_output_current > 0.0 {
            watts(
                self.tru.output.current_type,
                self.tru.output.voltage as f32,
                tru_output_current,
            ) / self.tru.input.voltage as f32
        } else {
            0.0
        };

        let generator_bus_current = if ess_source == AcBusSource::Generator {
            tied_ac_load
        } else {
            0.0
        };
        let generator_output_current = if self.generator_contactor.closed() {
            generator_bus_current + tru_input_current
        } else {
            0.0
        };

        self.generator.actual_output = measured_power(
            self.generator.output,
            self.generator_contactor.closed(),
            generator_output_current,
        );
        self.tru.actual_input = measured_power(
            self.tru.input,
            self.tru_input_contactor.closed(),
            tru_input_current,
        );
        self.tru.actual_output = measured_power(
            self.tru.output,
            self.tru_contactor.closed(),
            tru_output_current,
        );
        self.inverter.actual_input = PowerMeasurement::new(
            CurrentType::Dc,
            if self.inverter.active() {
                self.battery.voltage
            } else {
                0.0
            },
            inverter_input_current,
        );
        self.inverter.actual_output = measured_power(
            self.inverter.output,
            self.inverter_contactor.closed(),
            inverter_output_current,
        );
        self.battery.actual_input = PowerMeasurement::new(
            CurrentType::Dc,
            if battery_charge_current > 0.0 {
                self.battery.voltage
            } else {
                0.0
            },
            battery_charge_current,
        );
        self.battery.actual_output = PowerMeasurement::new(
            CurrentType::Dc,
            if self.battery.state == State::On {
                self.battery.voltage
            } else {
                0.0
            },
            if self.battery.flow == BatteryFlow::Discharging {
                dc_load + inverter_input_current
            } else {
                0.0
            },
        );

        for consumer in self.consumers.iter_mut() {
            let supply_power = match consumer.supply {
                ConsumerSupply::AcBus(section) => section_power[section.index()],
                ConsumerSupply::DcBus => dc_bus_power,
            };
            consumer.update(supply_power);
        }
    }

    fn consumer_load(&self, supply: ConsumerSupply, bus_power: Option<ElectricalPower>) -> f32 {
        self.consumers
            .iter()
            .filter(|consumer| consumer.supply == supply)
            .filter(|consumer| {
                // Consumers only count as powered when the bus matches their exact electrical demand.
                bus_power.is_some_and(|power| {
                    power.current_type == consumer.demand.current_type
                        && power.voltage == consumer.demand.voltage
                })
            })
            .map(|consumer| consumer.demand.amperage as f32)
            .sum()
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
    pub fn section_powered(&self, section: BusId) -> bool {
        self.ac_busses[section.index()].powered
    }

    pub fn contactors(&self) -> [&Contactor; 6] {
        [
            &self.generator_contactor,
            &self.inverter_contactor,
            &self.tru_input_contactor,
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

        for section in self.ac_busses {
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
            "Inverter: {:?} input={} {}V output={} {}V {}A",
            self.inverter.state,
            self.inverter.input.current_type.label(),
            self.inverter.input.voltage,
            self.inverter.output.current_type.label(),
            self.inverter.output.voltage,
            self.inverter.output.amperage
        );

        println!(
            "DC Bus: powered={} source={}",
            self.dc_bus.powered,
            self.dc_bus.source.label()
        );

        println!(
            "Battery: state={:?}, type={}, voltage={:.1}V, charge={}%, flow={}",
            self.battery.state,
            self.battery.output.current_type.label(),
            self.battery.voltage,
            self.battery.charge,
            self.battery.flow.label()
        );

        println!("Contactors:");
        for contactor in self.contactors() {
            println!(
                "  {} {:?}->{:?}: coil={} closed={}",
                contactor.name,
                contactor.from,
                contactor.to,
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
}

fn measured_power(rating: ElectricalPower, energized: bool, amperage: f32) -> PowerMeasurement {
    PowerMeasurement::new(
        rating.current_type,
        if energized {
            rating.voltage as f32
        } else {
            0.0
        },
        amperage,
    )
}

fn percent_delta_for_watts(watts: f32, reference_watts: f32, reference_percent: f32) -> f32 {
    if watts <= 0.0 || reference_watts <= 0.0 {
        0.0
    } else {
        watts / reference_watts * reference_percent
    }
}

fn watts(_current_type: CurrentType, voltage: f32, amperage: f32) -> f32 {
    voltage * amperage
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
    new_consumer_on(required_power, BusId::AcEss)
}

pub fn new_consumer_on(required_power: bool, section: BusId) -> Consumer {
    new_ac_consumer_on("AC LOAD", required_power, section, 5)
}

pub fn new_ac_consumer_on(
    name: &'static str,
    required_power: bool,
    section: BusId,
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
        // Keep matching strict so AC / DC and voltage mismatches show clearly in the UI.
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
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.battery.set_charge(50.0);

        bus.update();

        assert!(bus.section_powered(BusId::AcEss));
        assert!(bus.section_powered(BusId::AcBus1));
        assert!(bus.generator_contactor.closed());
        assert!(!bus.inverter_contactor.closed());
        assert!(bus.tru_input_contactor.closed());
        assert!(bus.tru_contactor.closed());
        assert!(bus.battery_contactor.closed());
        assert!(bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
        assert_eq!(
            bus.ac_busses[BusId::AcEss.index()].source,
            AcBusSource::Generator
        );
        assert_eq!(
            bus.ac_busses[BusId::AcBus1.index()].source,
            AcBusSource::BusTie
        );
        assert_eq!(bus.generator.output.current_type, CurrentType::Ac);
        assert_eq!(bus.inverter.output.current_type, CurrentType::Ac);
        assert_eq!(bus.tru.output.current_type, CurrentType::Dc);
        assert_eq!(bus.battery.output.current_type, CurrentType::Dc);
        assert_eq!(bus.battery.state, State::On);
        assert_eq!(bus.battery.flow, BatteryFlow::Charging);
        assert!(bus.battery.charge_percent() > 50.0);
    }

    #[test]
    fn battery_powers_dc_bus_and_inverter_when_generator_is_off() {
        let consumers = vec![new_ac_consumer_on("AVIONICS", true, BusId::AcEss, 9)];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;
        bus.battery.set_charge(80.0);

        bus.update();

        assert!(bus.section_powered(BusId::AcEss));
        assert!(!bus.section_powered(BusId::AcBus1));
        assert!(!bus.generator_contactor.closed());
        assert!(bus.inverter_contactor.closed());
        assert!(!bus.tru_input_contactor.closed());
        assert!(!bus.tru_contactor.closed());
        assert!(bus.battery_contactor.closed());
        assert!(!bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert_eq!(
            bus.ac_busses[BusId::AcEss.index()].source,
            AcBusSource::Inverter
        );
        assert_eq!(
            bus.ac_busses[BusId::AcBus1.index()].source,
            AcBusSource::None
        );
        assert_eq!(bus.battery.state, State::On);
        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
        assert!(bus.battery.charge_percent() < 80.0);
    }

    #[test]
    fn heavier_battery_load_drains_charge_faster() {
        let light_consumers = vec![new_dc_consumer("RADIO", true, 2)];
        let heavy_consumers = vec![
            new_ac_consumer_on("PUMP", true, BusId::AcEss, 24),
            new_dc_consumer("LIGHTS", true, 8),
        ];
        let mut light_bus = build_bus_system(new_generator(), new_battery(), light_consumers);
        let mut heavy_bus = build_bus_system(new_generator(), new_battery(), heavy_consumers);
        light_bus.generator.state = State::Off;
        heavy_bus.generator.state = State::Off;
        light_bus.battery.set_charge(80.0);
        heavy_bus.battery.set_charge(80.0);

        light_bus.update();
        heavy_bus.update();

        assert_eq!(light_bus.battery.flow, BatteryFlow::Discharging);
        assert_eq!(heavy_bus.battery.flow, BatteryFlow::Discharging);
        assert!(
            heavy_bus.battery.actual_output.amperage > light_bus.battery.actual_output.amperage
        );
        assert!(heavy_bus.battery.charge_percent() < light_bus.battery.charge_percent());
    }

    #[test]
    fn fault_isolation_keeps_split_bus_sections_separate() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.fault_isolation_active = true;

        bus.update();

        assert!(bus.section_powered(BusId::AcEss));
        assert!(!bus.section_powered(BusId::AcBus1));
        assert!(!bus.bus_tie.closed());
        assert!(bus.tru_input_contactor.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
    }

    #[test]
    fn battery_master_prevents_dc_battery_feed() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.generator.state = State::Off;
        bus.battery_master_on = false;

        bus.update();

        assert!(!bus.section_powered(BusId::AcEss));
        assert!(!bus.section_powered(BusId::AcBus1));
        assert!(!bus.dc_bus.powered);
        assert!(!bus.inverter_contactor.closed());
        assert!(!bus.battery_contactor.closed());
        assert_eq!(bus.battery.state, State::Off);
        assert_eq!(bus.battery.flow, BatteryFlow::Idle);
    }

    #[test]
    fn bus_tie_open_mode_overrides_auto_connection() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.bus_tie_mode = BusTieMode::Open;

        bus.update();

        assert!(bus.section_powered(BusId::AcEss));
        assert!(!bus.section_powered(BusId::AcBus1));
        assert!(!bus.bus_tie.closed());
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
    }

    #[test]
    fn bus_tie_closed_mode_connects_sections() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.bus_tie_mode = BusTieMode::Closed;

        bus.update();

        assert!(bus.section_powered(BusId::AcEss));
        assert!(bus.section_powered(BusId::AcBus1));
        assert!(bus.bus_tie.closed());
        assert_eq!(
            bus.ac_busses[BusId::AcBus1.index()].source,
            AcBusSource::BusTie
        );
    }

    #[test]
    fn battery_charge_is_clamped_at_full() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.battery.set_charge(99.95);

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
        assert_eq!(bus.battery.charge, 100);
        assert_eq!(bus.battery.charge_percent(), 100.0);
    }

    #[test]
    fn charging_battery_uses_dc_bus_voltage() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.battery.set_charge(50.0);

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Tru);
        assert_eq!(bus.battery.flow, BatteryFlow::Charging);
        assert_eq!(bus.battery.voltage, 28.0);
        assert_eq!(bus.battery.actual_input.voltage, 28.0);
        assert_eq!(
            bus.battery.actual_input.amperage,
            BATTERY_CHARGE_CURRENT_AMPS
        );
        assert_eq!(bus.battery.actual_output.amperage, 0.0);
    }

    #[test]
    fn discharging_battery_voltage_follows_charge_level() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.generator.state = State::Off;
        bus.battery.set_charge(50.0);

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
        assert!(bus.battery.voltage > 23.5);
        assert!(bus.battery.voltage < 23.7);
    }

    #[test]
    fn empty_battery_cannot_power_dc_bus_without_tru() {
        let mut bus = build_bus_system(new_generator(), new_battery(), Vec::new());
        bus.generator.state = State::Off;
        bus.battery.set_charge(0.0);

        bus.update();

        assert!(!bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::None);
        assert_eq!(bus.battery.flow, BatteryFlow::Idle);
    }

    #[test]
    fn ac_consumer_is_powered_by_matching_ac_bus() {
        let consumers = vec![new_ac_consumer_on("PUMP", true, BusId::AcEss, 12)];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);

        bus.update();

        assert_eq!(bus.consumers[0].demand.current_type, CurrentType::Ac);
        assert_eq!(bus.consumers[0].demand.voltage, 115);
        assert_eq!(bus.consumers[0].demand.amperage, 12);
        assert!(bus.consumers[0].is_powered);
    }

    #[test]
    fn dc_battery_bus_does_not_power_right_ac_consumers() {
        let consumers = vec![new_ac_consumer_on("FAN", false, BusId::AcBus1, 7)];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;

        bus.update();

        assert!(bus.section_powered(BusId::AcEss));
        assert!(!bus.section_powered(BusId::AcBus1));
        assert!(bus.dc_bus.powered);
        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert!(!bus.consumers[0].is_powered);
    }

    #[test]
    fn inverter_powers_ac_ess_consumers_when_generator_is_off() {
        let consumers = vec![new_ac_consumer_on("AVIONICS", true, BusId::AcEss, 9)];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;

        bus.update();

        assert_eq!(
            bus.ac_busses[BusId::AcEss.index()].source,
            AcBusSource::Inverter
        );
        assert!(bus.inverter_contactor.closed());
        assert!(bus.consumers[0].is_powered);
        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
    }

    #[test]
    fn dc_consumer_is_powered_by_tru_when_generator_is_on() {
        let consumers = vec![new_dc_consumer("LIGHTS", true, 4)];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);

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
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::Battery);
        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
        assert!(bus.consumers[0].is_powered);
    }

    #[test]
    fn dc_consumers_are_unpowered_when_dc_bus_is_offline() {
        let consumers = vec![new_dc_consumer("CABIN", false, 3)];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;
        bus.battery_master_on = false;

        bus.update();

        assert_eq!(bus.dc_bus.source, DcBusSource::None);
        assert!(!bus.consumers[0].is_powered);
    }

    #[test]
    fn actual_power_tracks_consumers_and_converter_load() {
        let consumers = vec![
            new_ac_consumer_on("PUMP", true, BusId::AcEss, 12),
            new_ac_consumer_on("GALLEY", false, BusId::AcBus1, 18),
            new_dc_consumer("LIGHTS", true, 4),
        ];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);

        bus.update();

        assert_eq!(bus.generator.actual_output.voltage, 115.0);
        assert!(bus.generator.actual_output.amperage > 30.9);
        assert!(bus.generator.actual_output.amperage < 31.0);
        assert_eq!(bus.tru.actual_output.voltage, 28.0);
        assert_eq!(bus.tru.actual_output.amperage, 4.0);
        assert!(bus.tru.actual_input.amperage > 0.9);
        assert!(bus.tru.actual_input.amperage < 1.0);
        assert_eq!(bus.inverter.actual_output.voltage, 0.0);
        assert_eq!(bus.inverter.actual_output.amperage, 0.0);
    }

    #[test]
    fn battery_actual_output_includes_dc_bus_and_inverter_loads() {
        let consumers = vec![
            new_ac_consumer_on("AVIONICS", true, BusId::AcEss, 9),
            new_dc_consumer("RADIO", true, 6),
        ];
        let mut bus = build_bus_system(new_generator(), new_battery(), consumers);
        bus.generator.state = State::Off;

        bus.update();

        assert_eq!(bus.battery.flow, BatteryFlow::Discharging);
        assert_eq!(bus.inverter.actual_output.voltage, 115.0);
        assert_eq!(bus.inverter.actual_output.amperage, 9.0);
        assert_eq!(bus.inverter.actual_input.voltage, bus.battery.voltage);
        assert!(bus.inverter.actual_input.voltage < bus.inverter.input.voltage as f32);
        assert!(bus.inverter.actual_input.amperage > 41.0);
        assert!(bus.battery.actual_output.amperage > 47.0);
    }
}
