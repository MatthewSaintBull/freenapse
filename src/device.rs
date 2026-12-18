//! High-level API for a Razer mouse (wired, or through its wireless dongle),
//! driven by the [`DeviceSpec`] table below. Rows marked verified were tested
//! write by write by an owner of that mouse; the others carry facts from
//! OpenRazer's device list and refuse writes until an owner confirms them.

use std::borrow::Cow;
use std::thread;
use std::time::Duration;

use crate::accel;
use crate::hid::{HidDevice, HidError, Result};
use crate::lighting;
use crate::macros::{self, Playback};
use crate::protocol::{HID_BUF_LEN, Report, TID_DONGLE, TID_MOUSE, cmd};
use crate::sensor::{self, SensorPlan};

pub const VENDOR_RAZER: u16 = 0x1532;

pub const DPI_MIN: u16 = 100;
/// The rates the extended (HyperPolling) command can carry.
pub const RATES_HYPERPOLLING: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// The rates of the classic polling command.
pub const RATES_CLASSIC: [u16; 3] = [125, 500, 1000];
/// What the HyperPolling command carries on a wired link (the Viper Mini SE, per OpenRazer).
const RATES_HYPERPOLLING_WIRED: [u16; 3] = [125, 500, 1000];
/// The extended command without 250 Hz: the Viper 8KHz (OpenRazer) and the Mouse Dock Pro.
const RATES_VIPER_8K: [u16; 6] = [125, 500, 1000, 2000, 4000, 8000];

/// Which polling-rate command a mouse answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollingStyle {
    /// `00/40` set (sent twice, with argument 0x00 then 0x01), `00/C0` get; codes 8000=0x01 .. 125=0x40.
    HyperPolling,
    /// `00/05` set, `00/85` get; codes 1000=0x01, 500=0x02, 250=0x04, 125=0x08.
    Classic,
}

/// What freenapse knows about one product id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSpec {
    pub product_id: u16,
    pub name: Cow<'static, str>,
    /// The mouse talks through a wireless dongle (dongle firmware, serial and LED commands apply).
    pub wireless: bool,
    /// Transaction id that addresses the mouse (0x1f on current firmware; 0x3f and 0xff on older lines).
    pub transaction_id: u8,
    pub polling: PollingStyle,
    pub polling_rates: &'static [u16],
    pub dpi_max: u16,
    /// The Focus Pro tracking page of `src/sensor.rs` (Smart Tracking / asymmetric cut-off) is known to apply.
    pub sensor_tracking: bool,
    /// Dynamic Sensitivity commands are available on this row.
    pub supports_acceleration: bool,
    /// Sensor angle commands are available on this row.
    pub supports_rotation: bool,
    /// The mouse has a battery (and with it idle sleep and the low-battery mode).
    pub battery: bool,
    /// LED zones: (config name, LED id of the lighting commands). Empty: no lights.
    pub lighting: &'static [(&'static str, u8)],
    /// Its own config file, `config-<name>.toml`; None shares `config.toml`.
    pub config: Option<&'static str>,
    /// Dongle pairing (and the dongle indicator LED) as Synapse offers them for the HyperPolling dongle.
    pub pairing: bool,
    /// An owner confirmed writes on this mouse. Until then every write is refused
    /// unless `[device] allow_unverified` in the config names its product id.
    pub verified: bool,
    /// The physical buttons, with the function each one has out of the box.
    pub buttons: &'static [PhysicalButton],
}

macro_rules! spec {
    ($pid:expr, $name:expr, wireless $w:expr, tid $tid:expr, $style:ident, $rates:expr, dpi $dpi:expr, sensor $s:expr, pairing $p:expr, verified $v:expr) => {
        spec!($pid, $name, wireless $w, tid $tid, $style, $rates, dpi $dpi, sensor $s, pairing $p, verified $v, acceleration true, rotation true)
    };
    ($pid:expr, $name:expr, wireless $w:expr, tid $tid:expr, $style:ident, $rates:expr, dpi $dpi:expr, sensor $s:expr, pairing $p:expr, verified $v:expr, acceleration $a:expr, rotation $r:expr) => {
        spec!($pid, $name, wireless $w, tid $tid, $style, $rates, dpi $dpi, sensor $s, pairing $p, verified $v, acceleration $a, rotation $r, buttons BUTTONS)
    };
    ($pid:expr, $name:expr, wireless $w:expr, tid $tid:expr, $style:ident, $rates:expr, dpi $dpi:expr, sensor $s:expr, pairing $p:expr, verified $v:expr, acceleration $a:expr, rotation $r:expr, buttons $b:expr) => {
        DeviceSpec {
            product_id: $pid,
            name: Cow::Borrowed($name),
            wireless: $w,
            transaction_id: $tid,
            polling: PollingStyle::$style,
            polling_rates: &$rates,
            dpi_max: $dpi,
            sensor_tracking: $s,
            supports_acceleration: $a,
            supports_rotation: $r,
            battery: true,
            lighting: &[],
            config: None,
            pairing: $p,
            verified: $v,
            buttons: $b,
        }
    };
}

/// The device table: one row per product id, so a mouse with a cable and a
/// dongle has two. Verified rows were tested on the mouse by an owner; the
/// other rows take product id, transaction id, polling command and DPI maximum
/// from OpenRazer's device list (facts, no code) and stay unverified until an
/// owner's `freenapse probe` output confirms them (see CONTRIBUTING.md).
pub const DEVICES: &[DeviceSpec] = &[
    spec!(0x00C0, "Razer Viper V3 Pro (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 35000, sensor true, pairing false, verified true),
    spec!(0x00C1, "Razer Viper V3 Pro (wireless)", wireless true, tid 0x1f, HyperPolling, RATES_HYPERPOLLING, dpi 35000, sensor true, pairing true, verified true),
    // From its owner's probes over the cable and through the HyperSpeed 1000 Hz receiver (issue 8):
    // classic polling on both (00/C0 not supported), angle and Dynamic Sensitivity getters answer, the
    // common eight buttons, no macro memory, one onboard profile. That owner confirmed DPI stages,
    // polling and button writes on both layers, through the receiver and over the cable.
    // The sensor reads answer like the Viper V3 Pro's, but nobody has tried the tracking writes, so
    // that page stays off.
    spec!(0x00DE, "Razer Viper V3 Pro SE (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 35000, sensor false, pairing false, verified true),
    spec!(0x00DF, "Razer Viper V3 Pro SE (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 35000, sensor false, pairing false, verified true),
    spec!(0x00B3, "Razer HyperPolling wireless dongle", wireless true, tid 0x1f, HyperPolling, RATES_HYPERPOLLING, dpi 30000, sensor false, pairing true, verified false),
    spec!(0x00BE, "Razer DeathAdder V4 Pro (wired)", wireless false, tid 0x1f, HyperPolling, RATES_HYPERPOLLING, dpi 45000, sensor false, pairing false, verified false),
    spec!(0x00BF, "Razer DeathAdder V4 Pro (wireless)", wireless true, tid 0x1f, HyperPolling, RATES_HYPERPOLLING, dpi 45000, sensor false, pairing true, verified false),
    spec!(0x00B6, "Razer DeathAdder V3 Pro (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified false, acceleration false, rotation false),
    spec!(0x00B7, "Razer DeathAdder V3 Pro (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 35000, sensor false, pairing false, verified false),
    spec!(0x00B2, "Razer DeathAdder V3", wireless false, tid 0x1f, HyperPolling, RATES_HYPERPOLLING, dpi 30000, sensor false, pairing false, verified false),
    // From its owner's probe through the bundled receiver (issue 6, firmware 2.1): the acceleration and
    // angle getters answer Failure, no macro memory, one onboard profile, the wheel is not assignable.
    // That owner confirmed DPI stages, polling, idle sleep, the low-battery threshold and a button
    // assignment through the receiver; the Hypershift layer was not tried. The cable row was probed
    // over the cable (issue 13): same transaction id 0x1f, firmware 2.1, and the owner confirmed
    // polling, DPI stages and a normal-layer button assignment there too; a Hypershift write, macros
    // and pairing were not tried.
    spec!(0x00A5, "Razer Viper V2 Pro (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons VIPER_V2_PRO_BUTTONS),
    spec!(0x00A6, "Razer Viper V2 Pro (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons VIPER_V2_PRO_BUTTONS),
    spec!(0x00B8, "Razer Viper V3 HyperSpeed", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified false),
    spec!(0x009E, "Razer Viper Mini SE (wired)", wireless false, tid 0x1f, HyperPolling, RATES_HYPERPOLLING_WIRED, dpi 30000, sensor false, pairing false, verified false),
    spec!(0x009F, "Razer Viper Mini SE (wireless)", wireless true, tid 0x1f, HyperPolling, RATES_HYPERPOLLING, dpi 30000, sensor false, pairing true, verified false),
    // Wired only: no battery, so no idle sleep or low-battery mode either.
    DeviceSpec {
        battery: false,
        ..spec!(0x0091, "Razer Viper 8KHz", wireless false, tid 0xff, HyperPolling, RATES_VIPER_8K, dpi 20000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons VIPER_8K_BUTTONS)
    },
    spec!(0x00AF, "Razer Cobra Pro (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified false),
    spec!(0x00B0, "Razer Cobra Pro (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified false),
    // The same mouse over its cable (product id from OpenRazer, no probe yet): the same config file.
    DeviceSpec {
        config: Some("pro-click-v2-vertical"),
        ..spec!(0x00C7, "Razer Pro Click V2 Vertical (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified false, acceleration false, rotation false)
    },
    // Verified by its owner over the HyperSpeed dongle (issue 4); its own config file.
    DeviceSpec {
        config: Some("pro-click-v2-vertical"),
        ..spec!(0x00C8, "Razer Pro Click V2 Vertical (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified true, acceleration false, rotation false)
    },
    // Wired only: no battery, so no idle sleep or low-battery mode either.
    DeviceSpec {
        battery: false,
        lighting: &[("logo", 0x04), ("wheel", 0x01)],
        config: Some("basilisk-v2"),
        ..spec!(0x0085, "Razer Basilisk V2", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 20000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons BASILISK_V2_BUTTONS)
    },
    // The Basilisk Ultimate, from my probe through its wireless receiver (firmware 1.7):
    // classic polling only (the HyperPolling getter answers NotSupported), a battery, the angle
    // and Dynamic Sensitivity getters answer Failure, macro memory (ids up to 100, 360448 bytes),
    // five onboard profiles (one stored). Its 13 buttons are the Basilisk V2's, with the same
    // defaults (probe scan; clutch 788 DPI). The dongle's paired list (00/bf, tid ff) answers
    // NotSupported, so pairing stays off. Its lighting zones are not listed: nobody has probed
    // their commands. The wired row was not probed (product id and DPI max from OpenRazer's list;
    // I could not connect the cable). One config file for the two links. The Mouse Dock
    // that charges it (0x007e) is a separate accessory, whose USB port takes the receiver; it is
    // not a mouse row. I confirmed DPI stages, polling and button writes on both layers
    // through the receiver, so the receiver row is verified; the wired row stays unverified.
    DeviceSpec {
        config: Some("basilisk-ultimate"),
        ..spec!(0x0086, "Razer Basilisk Ultimate (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 20000, sensor false, pairing false, verified false, acceleration false, rotation false, buttons BASILISK_V2_BUTTONS)
    },
    DeviceSpec {
        config: Some("basilisk-ultimate"),
        ..spec!(0x0088, "Razer Basilisk Ultimate (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 20000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons BASILISK_V2_BUTTONS)
    },
    // From its owner's probe over the cable (issue 5): no battery, classic polling, angle and
    // Dynamic Sensitivity refused, macro memory, five onboard profiles. That owner confirmed DPI, polling and button writes on
    // both layers; macros, profile switching and the wheel tilts were not tried.
    // Its LEDs (logo, wheel, underglow) are not listed: nobody has probed their commands.
    DeviceSpec {
        battery: false,
        config: Some("basilisk-v3"),
        ..spec!(0x0099, "Razer Basilisk V3", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 26000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons BASILISK_V3_BUTTONS)
    },
    // The Basilisk V3 Pro, from its owner's probes over the cable and through the Mouse Dock Pro
    // (issue 9, firmware 3.0): a battery, the Basilisk V3's 13 buttons with the same defaults, angle and
    // Dynamic Sensitivity refused, macro memory, five onboard profiles. One config file for the three links.
    // That owner confirmed DPI, polling and button writes over the cable and through the dock (4000 Hz
    // read back; 8000 Hz, macros and profile switching were not tried); the HyperSpeed dongle row is
    // still unverified. Its LEDs are not listed: nobody has probed their commands.
    DeviceSpec {
        config: Some("basilisk-v3-pro"),
        ..spec!(0x00AA, "Razer Basilisk V3 Pro (wired)", wireless false, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons BASILISK_V3_BUTTONS)
    },
    // Through the HyperSpeed dongle: not probed, polling command from OpenRazer.
    DeviceSpec {
        config: Some("basilisk-v3-pro"),
        ..spec!(0x00AB, "Razer Basilisk V3 Pro (wireless)", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified false, acceleration false, rotation false, buttons BASILISK_V3_BUTTONS)
    },
    // The Mouse Dock Pro's own product id (its paired list names the mouse, 0x00AB): the probe
    // answered the HyperPolling getter and refused the classic one. Its owner set 4000 Hz and read it
    // back; 8000 Hz is Razer's specification for the dock, not yet tried. The dock answers the paired
    // list, but pairing and its LED were not tried, so they stay off.
    DeviceSpec {
        config: Some("basilisk-v3-pro"),
        ..spec!(0x00A4, "Razer Basilisk V3 Pro (Mouse Dock Pro)", wireless true, tid 0x1f, HyperPolling, RATES_VIPER_8K, dpi 30000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons BASILISK_V3_BUTTONS)
    },
    // The Naga V2 HyperSpeed through its receiver, from its owner's probe (issue 12, firmware 1.0):
    // classic polling (00/C0 not supported), the angle and Dynamic Sensitivity getters answer Failure,
    // no macro memory, one onboard profile, and its own 21 buttons. It runs on a replaceable cell:
    // the level, idle sleep and the low-battery threshold answer, the charging read does not
    // (an AA cell and no USB port, its owner says). The product id and the 30000 DPI maximum
    // match OpenRazer's device list. Verified by its owner with the test build: button
    // assignments, the polling rate (1000 and 125 Hz), a stage's DPI and the active stage,
    // all still there after the receiver was unplugged and plugged back in.
    DeviceSpec {
        config: Some("naga-v2-hyperspeed"),
        ..spec!(0x00B4, "Razer Naga V2 HyperSpeed", wireless true, tid 0x1f, Classic, RATES_CLASSIC, dpi 30000, sensor false, pairing false, verified true, acceleration false, rotation false, buttons NAGA_V2_HYPERSPEED_BUTTONS)
    },
];

impl DeviceSpec {
    /// The table row for a product id.
    pub fn find(product_id: u16) -> Option<&'static DeviceSpec> {
        DEVICES.iter().find(|d| d.product_id == product_id)
    }

    /// The table row, or the generic fallback for a Razer mouse that is not listed.
    pub fn lookup(product_id: u16) -> DeviceSpec {
        let spec = DeviceSpec::find(product_id).cloned().unwrap_or_else(|| DeviceSpec::unknown(product_id));
        // Debug builds only: FREENAPSE_TREAT_UNLISTED=1 opens the mouse as one that is not in
        // the table (the generic fallback row), to try that path without owning such a mouse.
        #[cfg(all(debug_assertions, not(test)))]
        if std::env::var_os("FREENAPSE_TREAT_UNLISTED").is_some() {
            return DeviceSpec::unknown(product_id);
        }
        // Debug builds only: FREENAPSE_TREAT_AS=00b4 opens the mouse with another row of the
        // table, read-only whatever that row says, to look at the window of a mouse nobody here owns.
        // The polling command stays the connected mouse's own, or the window never loads.
        #[cfg(all(debug_assertions, not(test)))]
        if let Some(other) =
            std::env::var("FREENAPSE_TREAT_AS").ok().and_then(|v| u16::from_str_radix(v.trim_start_matches("0x"), 16).ok()).and_then(DeviceSpec::find)
        {
            return DeviceSpec { verified: false, polling: spec.polling, polling_rates: spec.polling_rates, ..other.clone() };
        }
        // Debug builds only: FREENAPSE_TREAT_UNVERIFIED=1 opens a verified mouse as an
        // unverified one, to try the read-only path and the Devices page's switch on it.
        #[cfg(all(debug_assertions, not(test)))]
        if std::env::var_os("FREENAPSE_TREAT_UNVERIFIED").is_some() {
            return DeviceSpec { verified: false, ..spec };
        }
        spec
    }

    /// A Razer mouse that is not in the table: readable, writes refused, the
    /// most common transaction id and the classic polling command.
    pub fn unknown(product_id: u16) -> DeviceSpec {
        DeviceSpec {
            product_id,
            name: Cow::Owned(format!("Razer mouse 0x{product_id:04x}")),
            wireless: false,
            transaction_id: TID_MOUSE,
            polling: PollingStyle::Classic,
            polling_rates: &RATES_CLASSIC,
            dpi_max: 30000,
            sensor_tracking: false,
            supports_acceleration: true,
            supports_rotation: true,
            battery: true,
            lighting: &[],
            config: None,
            pairing: false,
            verified: false,
            buttons: BUTTONS,
        }
    }

    /// No particular mouse: what the config file is checked against, and what
    /// the settings window shows, until a mouse is open. It accepts whatever
    /// some row of the table accepts (every polling rate, [`DPI_MAX_ANY`]) and
    /// hides nothing; the open mouse's own row then narrows that down.
    pub fn any_mouse() -> &'static DeviceSpec {
        &ANY_MOUSE
    }

    /// True for the [`DeviceSpec::any_mouse`] placeholder (no mouse was opened yet).
    pub fn is_placeholder(&self) -> bool {
        self.product_id == 0
    }

    /// True when the product id is in the table (verified or not).
    pub fn is_known(&self) -> bool {
        DeviceSpec::find(self.product_id).is_some()
    }

    pub fn dpi_ok(&self, dpi: u16) -> bool {
        (DPI_MIN..=self.dpi_max).contains(&dpi)
    }

    /// "125/250/500/1000/2000/4000/8000", for error messages.
    pub fn rates_text(&self) -> String {
        self.polling_rates.iter().map(u16::to_string).collect::<Vec<_>>().join("/")
    }

    /// Why a write to this mouse is refused, or None when it may go ahead.
    pub fn write_refusal(&self, allow_unverified: bool) -> Option<String> {
        if self.verified || allow_unverified {
            return None;
        }
        let why = if self.is_known() {
            format!("the {} is in freenapse's device table but nobody has confirmed writes on it yet", self.name)
        } else {
            format!("the {} (product id 0x{:04x}) is not in freenapse's device table", self.name, self.product_id)
        };
        Some(format!(
            "{why}, so it is read-only: run `freenapse probe` and open an issue at \
             https://github.com/MatthewSaintBull/freenapse/issues with its output. \
             To write to it anyway, at your own risk, switch on \"Allow writes to this mouse\" on the Devices page \
             of the window, or set allow_unverified = [0x{:04x}] under [device] in the config file",
            self.product_id
        ))
    }
}

/// The highest DPI maximum of any row in the table.
pub const DPI_MAX_ANY: u16 = {
    let mut max = 0;
    let mut i = 0;
    while i < DEVICES.len() {
        if DEVICES[i].dpi_max > max {
            max = DEVICES[i].dpi_max;
        }
        i += 1;
    }
    max
};

/// See [`DeviceSpec::any_mouse`]. Product id 0 is no Razer product.
static ANY_MOUSE: DeviceSpec = DeviceSpec {
    product_id: 0,
    name: Cow::Borrowed("Razer mouse"),
    wireless: true,
    transaction_id: TID_MOUSE,
    polling: PollingStyle::HyperPolling,
    polling_rates: &RATES_HYPERPOLLING,
    dpi_max: DPI_MAX_ANY,
    sensor_tracking: true,
    supports_acceleration: true,
    supports_rotation: true,
    battery: true,
    lighting: &[],
    config: None,
    pairing: true,
    verified: true,
    buttons: BUTTONS,
};

impl Default for DeviceSpec {
    fn default() -> Self {
        DeviceSpec::any_mouse().clone()
    }
}

/// Refuse a write (command id with bit 7 clear) to a mouse nobody has verified.
pub fn guard_write(spec: &DeviceSpec, allow_unverified: bool, req: &Report) -> Result<()> {
    if req.command_id & 0x80 != 0 {
        return Ok(());
    }
    match spec.write_refusal(allow_unverified) {
        Some(why) => Err(HidError::Unverified(why)),
        None => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    /// A mouse without a battery, powered by its cable (percent reads 100).
    pub wired: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiStages {
    /// 1-based index of the active stage.
    pub active: u8,
    pub stages: Vec<(u16, u16)>,
}

/// What the sensor currently reports: calibration in use, lift mode and height code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SensorStatus {
    pub use_calibration: bool,
    pub mode: u8,
    pub height: u8,
}

impl SensorStatus {
    pub fn describe(&self) -> String {
        let m = match (self.mode, self.height) {
            (0, _) => "not set".to_string(),
            (1, h) => format!("smart tracking, {} mm", h + 1),
            (2, h) => format!("universal hysteresis mode, height {h} (not used by Synapse on this mouse)"),
            (3, _) => "preset lift cut-off mode".into(),
            (4, _) => "asymmetric cut-off (lift-off / landing levels are not readable)".into(),
            (5, _) => "manual calibration mode".into(),
            (6, _) => "manual calibration mode, asymmetric".into(),
            (m, h) => format!("mode {m} height {h}"),
        };
        format!("{m}{}", if self.use_calibration && self.mode != 4 { " (calibration data active)" } else { "" })
    }
}

/// Macro memory of the mouse, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroStorage {
    pub max_id: u16,
    pub total: u32,
    pub available: u32,
    pub recyclable: u32,
}

/// A device the dongle is paired with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairedDevice {
    pub product_id: u16,
    /// Link state byte as the dongle reports it (1 = connected on this mouse).
    pub status: u8,
}

/// One onboard button assignment (7 bytes: category, length, data[5]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonFunction(pub [u8; 7]);

impl ButtonFunction {
    pub const DISABLED: ButtonFunction = ButtonFunction([0x00, 0, 0, 0, 0, 0, 0]);
    pub fn mouse_button(code: u8) -> Self {
        ButtonFunction([0x01, 1, code, 0, 0, 0, 0])
    }
    pub fn key(modifiers: u8, hid_key: u8) -> Self {
        ButtonFunction([0x02, 2, modifiers, hid_key, 0, 0, 0])
    }
    pub fn consumer(usage: u16) -> Self {
        let b = usage.to_be_bytes();
        ButtonFunction([0x0a, 2, b[0], b[1], 0, 0, 0])
    }
    /// 0x01 = next stage, 0x02 = previous (both wrap), 0x03 + level = jump to a stage,
    /// 0x06 = cycle through the stages (what the DPI button does out of the box).
    pub fn dpi_cycle_up() -> Self {
        ButtonFunction([0x06, 1, 0x01, 0, 0, 0, 0])
    }
    pub fn dpi_cycle_down() -> Self {
        ButtonFunction([0x06, 1, 0x02, 0, 0, 0, 0])
    }
    pub fn dpi_stage(level: u8) -> Self {
        ButtonFunction([0x06, 2, 0x03, level, 0, 0, 0])
    }
    pub fn dpi_cycle() -> Self {
        ButtonFunction([0x06, 1, 0x06, 0, 0, 0, 0])
    }
    /// 0x01 next, 0x02 previous, 0x03 + id, 0x04 cycle up, 0x05 cycle down.
    /// Sensitivity clutch: this DPI while the button is held.
    pub fn clutch(x: u16, y: u16) -> Self {
        let (a, b) = (x.to_be_bytes(), y.to_be_bytes());
        ButtonFunction([0x06, 5, 0x05, a[0], a[1], b[0], b[1]])
    }
    /// The clutch DPI (x, y), when this is a clutch.
    pub fn clutch_dpi(&self) -> Option<(u16, u16)> {
        let d = &self.0;
        (d[0] == 0x06 && d[2] == 0x05).then(|| (u16::from_be_bytes([d[3], d[4]]), u16::from_be_bytes([d[5], d[6]])))
    }
    /// Profile switching: 0x01 next, 0x02 previous, 0x04 cycle up, 0x05 cycle down.
    pub fn profile_op(op: u8) -> Self {
        ButtonFunction([0x07, 1, op, 0, 0, 0, 0])
    }
    pub fn profile_next() -> Self {
        ButtonFunction([0x07, 1, 0x01, 0, 0, 0, 0])
    }
    pub fn hypershift() -> Self {
        ButtonFunction([0x0c, 1, 0x01, 0, 0, 0, 0])
    }
    /// Synapse's "Double Click": two left clicks per press.
    pub fn double_click() -> Self {
        ButtonFunction([0x0b, 1, 0x01, 0, 0, 0, 0])
    }
    /// Repeat a mouse button while held, `per_second` times a second.
    pub fn turbo_button(code: u8, per_second: u8) -> Self {
        let d = turbo_delay(per_second).to_be_bytes();
        ButtonFunction([0x0e, 3, code, d[0], d[1], 0, 0])
    }
    /// Repeat a key while held.
    pub fn turbo_key(modifiers: u8, hid_key: u8, per_second: u8) -> Self {
        let d = turbo_delay(per_second).to_be_bytes();
        ButtonFunction([0x0d, 4, modifiers, hid_key, d[0], d[1], 0])
    }
    /// System keys: [`POWER_SLEEP`], [`POWER_OFF`], [`POWER_WAKE`].
    pub fn power_key(code: u8) -> Self {
        ButtonFunction([0x09, 1, code, 0, 0, 0, 0])
    }
    /// Onboard macro with one of Synapse's playback options.
    pub fn macro_play(id: u16, play: Playback) -> Self {
        let b = id.to_be_bytes();
        match play {
            Playback::Times(n) => ButtonFunction([0x03, 3, b[0], b[1], n.max(1), 0, 0]),
            Playback::Held => ButtonFunction([0x04, 2, b[0], b[1], 0, 0, 0]),
            Playback::Toggle => ButtonFunction([0x05, 2, b[0], b[1], 0, 0, 0]),
            Playback::Sequence => ButtonFunction([0x0f, 2, b[0], b[1], 0, 0, 0]),
        }
    }

    /// (macro id, playback) when this is a macro function.
    pub fn macro_binding(&self) -> Option<(u16, Playback)> {
        let d = &self.0;
        let id = u16::from_be_bytes([d[2], d[3]]);
        Some(match d[0] {
            0x03 => (id, Playback::Times(d[4].max(1))),
            0x04 => (id, Playback::Held),
            0x05 => (id, Playback::Toggle),
            0x0f => (id, Playback::Sequence),
            _ => return None,
        })
    }

    /// Repeat rate of a turbo function, in presses per second.
    pub fn turbo_rate(&self) -> Option<u8> {
        let d = &self.0;
        let delay = match d[0] {
            0x0e => u16::from_be_bytes([d[3], d[4]]),
            0x0d => u16::from_be_bytes([d[4], d[5]]),
            _ => return None,
        };
        Some(((1000.0 / delay.max(1) as f32).round() as u8).clamp(TURBO_MIN, TURBO_MAX))
    }

    pub fn describe(&self) -> String {
        let d = &self.0;
        match d[0] {
            0x00 => "disabled".into(),
            0x01 => format!("mouse button {}", mouse_button_name(d[2])),
            0x0b => "double-click".into(),
            0x0e => format!("turbo {} every {} ms", mouse_button_name(d[2]), u16::from_be_bytes([d[3], d[4]])),
            0x02 => format!("key 0x{:02x} (mods 0x{:02x})", d[3], d[2]),
            0x0d => format!("turbo key 0x{:02x} (mods 0x{:02x}) every {} ms", d[3], d[2], u16::from_be_bytes([d[4], d[5]])),
            0x09 => match d[2] {
                POWER_OFF => "system power".into(),
                POWER_SLEEP => "system sleep".into(),
                POWER_WAKE => "system wake".into(),
                x => format!("system key 0x{x:02x}"),
            },
            0x0a => format!("media key 0x{:04x}", u16::from_be_bytes([d[2], d[3]])),
            0x03..=0x05 | 0x0f => {
                let (id, play) = self.macro_binding().unwrap_or((0, Playback::Times(1)));
                format!("macro {id} ({})", play.label().to_lowercase())
            }
            0x06 => match d[2] {
                0x01 => "DPI cycle up".into(),
                0x02 => "DPI cycle down".into(),
                0x03 => format!("DPI stage {}", d[3]),
                0x06 => "DPI cycle".into(),
                0x05 => format!("sensitivity clutch {}x{} DPI", u16::from_be_bytes([d[3], d[4]]), u16::from_be_bytes([d[5], d[6]])),
                x => format!("DPI op 0x{x:02x}"),
            },
            0x07 => match d[2] {
                0x01 => "profile next".into(),
                0x02 => "profile previous".into(),
                0x03 => format!("profile {}", d[3]),
                0x04 => "profile cycle up".into(),
                0x05 => "profile cycle down".into(),
                x => format!("profile op 0x{x:02x}"),
            },
            0x0c => "hypershift".into(),
            0x12 => "scroll mode".into(),
            x => format!("unknown 0x{x:02x} {:02x?}", &d[1..]),
        }
    }
}

/// System key codes of the power-key function (Synapse: SystemPower, SystemSleep, SystemWake).
pub const POWER_OFF: u8 = 0x81;
pub const POWER_SLEEP: u8 = 0x82;
pub const POWER_WAKE: u8 = 0x83;

/// Turbo repeat rate range, presses per second.
pub const TURBO_MIN: u8 = 1;
pub const TURBO_MAX: u8 = 50;

/// Interval in ms between repeats, as Synapse computes it (`1000 / keysPerSecond`).
pub fn turbo_delay(per_second: u8) -> u16 {
    1000 / per_second.clamp(TURBO_MIN, TURBO_MAX) as u16
}

pub fn mouse_button_name(code: u8) -> &'static str {
    match code {
        0x01 => "left",
        0x02 => "right",
        0x03 => "middle",
        0x04 => "back",
        0x05 => "forward",
        0x09 => "scroll up",
        0x0a => "scroll down",
        _ => "?",
    }
}

/// The clicks a button function can emit (class 0x01), by config name: the
/// same codes on every Razer mouse.
pub const CLICK_CODES: [(&str, u8); 7] =
    [("left", 0x01), ("right", 0x02), ("middle", 0x03), ("back", 0x04), ("forward", 0x05), ("scroll-up", 0x09), ("scroll-down", 0x0a)];

pub fn button_code(name: &str) -> Option<u8> {
    CLICK_CODES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// One physical button of a mouse: its config name, the code the
/// button-mapping command addresses, and its function out of the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalButton {
    pub name: &'static str,
    pub code: u8,
    pub default: ButtonFunction,
}

const fn clicks(name: &'static str, code: u8) -> PhysicalButton {
    PhysicalButton { name, code, default: ButtonFunction([0x01, 1, code, 0, 0, 0, 0]) }
}

/// The buttons a Razer mouse has unless its row lists others: the five
/// clicks, the wheel, and the DPI button at 0x60 (under the Viper V3 Pro,
/// on top of the Pro Click V2 Vertical), which cycles the stages out of the box.
pub const BUTTONS: &[PhysicalButton] = &[
    clicks("left", 0x01),
    clicks("right", 0x02),
    clicks("middle", 0x03),
    clicks("back", 0x04),
    clicks("forward", 0x05),
    clicks("scroll-up", 0x09),
    clicks("scroll-down", 0x0a),
    PhysicalButton { name: "dpi", code: 0x60, default: ButtonFunction([0x06, 1, 0x06, 0, 0, 0, 0]) },
];

/// The Basilisk V2: the seven clicks above (no 0x60) plus DPI up and down behind the wheel,
/// the wheel tilts, the sensitivity clutch and the profile button underneath.
/// Defaults are what the mouse reports on a layer nobody has changed.
pub const BASILISK_V2_BUTTONS: &[PhysicalButton] = &[
    clicks("left", 0x01),
    clicks("right", 0x02),
    clicks("middle", 0x03),
    clicks("back", 0x04),
    clicks("forward", 0x05),
    clicks("scroll-up", 0x09),
    clicks("scroll-down", 0x0a),
    PhysicalButton { name: "dpi-up", code: 0x0b, default: ButtonFunction([0x06, 1, 0x01, 0, 0, 0, 0]) },
    PhysicalButton { name: "dpi-down", code: 0x0c, default: ButtonFunction([0x06, 1, 0x02, 0, 0, 0, 0]) },
    // Scroll up / down repeated every 20 ms while the wheel is tilted.
    PhysicalButton { name: "tilt-left", code: 0x34, default: ButtonFunction([0x0e, 3, 0x09, 0x00, 0x14, 0, 0]) },
    PhysicalButton { name: "tilt-right", code: 0x35, default: ButtonFunction([0x0e, 3, 0x0a, 0x00, 0x14, 0, 0]) },
    // 788 DPI while held.
    PhysicalButton { name: "clutch", code: 0x0f, default: ButtonFunction([0x06, 5, 0x05, 0x03, 0x14, 0x03, 0x14]) },
    PhysicalButton { name: "profile", code: 0x0e, default: ButtonFunction([0x07, 1, 0x04, 0, 0, 0, 0]) },
];

/// The Basilisk V3, from its owner's probe (issue 5): the seven clicks, the wheel tilts, the
/// scroll-mode button and the DPI button behind the wheel, the sensitivity clutch and the
/// profile button underneath. Defaults are the bytes that mouse reported.
pub const BASILISK_V3_BUTTONS: &[PhysicalButton] = &[
    clicks("left", 0x01),
    clicks("right", 0x02),
    clicks("middle", 0x03),
    clicks("back", 0x04),
    clicks("forward", 0x05),
    clicks("scroll-up", 0x09),
    clicks("scroll-down", 0x0a),
    // Wheel-left 0x68 / wheel-right 0x69 repeated every 20 ms while the wheel is tilted.
    PhysicalButton { name: "tilt-left", code: 0x34, default: ButtonFunction([0x0e, 1, 0x68, 0x00, 0x14, 0, 0]) },
    PhysicalButton { name: "tilt-right", code: 0x35, default: ButtonFunction([0x0e, 1, 0x69, 0x00, 0x14, 0, 0]) },
    // Switches the wheel between tactile and free spin.
    PhysicalButton { name: "scroll-mode", code: 0x6a, default: ButtonFunction([0x12, 1, 0x01, 0, 0, 0, 0]) },
    // The probe read no function here, and with none stored the button does nothing, so
    // "default" writes the stage cycle the button has out of the box (its owner, issue 5).
    PhysicalButton { name: "dpi", code: 0x60, default: ButtonFunction([0x06, 1, 0x06, 0, 0, 0, 0]) },
    // 400 DPI while held.
    PhysicalButton { name: "clutch", code: 0x0f, default: ButtonFunction([0x06, 5, 0x05, 0x01, 0x90, 0x01, 0x90]) },
    PhysicalButton { name: "profile", code: 0x0e, default: ButtonFunction([0x07, 1, 0x04, 0, 0, 0, 0]) },
];

/// The Viper V2 Pro, from its owner's probe (issue 6): the five clicks and the DPI button.
/// The wheel is left out: codes 0x09 and 0x0a answer with no function stored while the
/// wheel scrolls, so they are not buttons this mouse lets anyone assign.
pub const VIPER_V2_PRO_BUTTONS: &[PhysicalButton] = &[
    clicks("left", 0x01),
    clicks("right", 0x02),
    clicks("middle", 0x03),
    clicks("back", 0x04),
    clicks("forward", 0x05),
    PhysicalButton { name: "dpi", code: 0x60, default: ButtonFunction([0x06, 1, 0x06, 0, 0, 0, 0]) },
];

/// The Viper 8KHz: the five clicks, the wheel, the DPI button and the two right-flank
/// buttons (codes 0x06 and 0x07). Out of the box those two repeat back and forward, the
/// same two functions as 0x04 and 0x05; they answer get and set over the cable, so they
/// are assignable here, and "default" puts the back/forward bindings back.
pub const VIPER_8K_BUTTONS: &[PhysicalButton] = &[
    clicks("left", 0x01),
    clicks("right", 0x02),
    clicks("middle", 0x03),
    clicks("back", 0x04),
    clicks("forward", 0x05),
    clicks("scroll-up", 0x09),
    clicks("scroll-down", 0x0a),
    PhysicalButton { name: "right-front", code: 0x06, default: ButtonFunction([0x01, 1, 0x04, 0, 0, 0, 0]) },
    PhysicalButton { name: "right-rear", code: 0x07, default: ButtonFunction([0x01, 1, 0x05, 0, 0, 0, 0]) },
    PhysicalButton { name: "dpi", code: 0x60, default: ButtonFunction([0x06, 1, 0x06, 0, 0, 0, 0]) },
];

/// One key of a side grid: it types `hid_key` out of the box.
const fn grid_key(name: &'static str, code: u8, hid_key: u8) -> PhysicalButton {
    PhysicalButton { name, code, default: ButtonFunction([0x02, 2, 0x00, hid_key, 0, 0, 0]) }
}

/// The Naga V2 HyperSpeed, from its owner's probe (issue 12): the three clicks and the wheel,
/// the two buttons beside the left click (0x0b and 0x0c, the Basilisk V2's DPI up and down),
/// the wheel tilts, and the twelve keys of the thumb grid at 0x40..0x4b. It has no back or
/// forward button (0x04 and 0x05 do not exist) and no 0x60.
/// Those 21 are the 21 programmable controls Razer's product page lists for it.
/// Its owner confirmed the order of the grid (`side-1` at 0x40), the left tilt at 0x34 and the
/// right at 0x35, and that 0x0b is the front one of the two buttons on the outer edge of the
/// left click. The probed mouse had been customised, so these defaults are not what it
/// reported. DPI stage up and down is what Razer's page calls the two buttons; the keys 1 to
/// 9, 0, - and = on the grid are as its owner remembers them, and scroll left and right on
/// the tilts (the Basilisk V3's bytes) is still assumed.
pub const NAGA_V2_HYPERSPEED_BUTTONS: &[PhysicalButton] = &[
    clicks("left", 0x01),
    clicks("right", 0x02),
    clicks("middle", 0x03),
    clicks("scroll-up", 0x09),
    clicks("scroll-down", 0x0a),
    PhysicalButton { name: "dpi-up", code: 0x0b, default: ButtonFunction([0x06, 1, 0x01, 0, 0, 0, 0]) },
    PhysicalButton { name: "dpi-down", code: 0x0c, default: ButtonFunction([0x06, 1, 0x02, 0, 0, 0, 0]) },
    PhysicalButton { name: "tilt-left", code: 0x34, default: ButtonFunction([0x0e, 1, 0x68, 0x00, 0x14, 0, 0]) },
    PhysicalButton { name: "tilt-right", code: 0x35, default: ButtonFunction([0x0e, 1, 0x69, 0x00, 0x14, 0, 0]) },
    grid_key("side-1", 0x40, 0x1e),
    grid_key("side-2", 0x41, 0x1f),
    grid_key("side-3", 0x42, 0x20),
    grid_key("side-4", 0x43, 0x21),
    grid_key("side-5", 0x44, 0x22),
    grid_key("side-6", 0x45, 0x23),
    grid_key("side-7", 0x46, 0x24),
    grid_key("side-8", 0x47, 0x25),
    grid_key("side-9", 0x48, 0x26),
    grid_key("side-10", 0x49, 0x27),
    grid_key("side-11", 0x4a, 0x2d),
    grid_key("side-12", 0x4b, 0x2e),
];

const BUTTON_LISTS: [&[PhysicalButton]; 6] =
    [BUTTONS, BASILISK_V2_BUTTONS, BASILISK_V3_BUTTONS, VIPER_V2_PRO_BUTTONS, VIPER_8K_BUTTONS, NAGA_V2_HYPERSPEED_BUTTONS];

/// A physical button by config name, on any mouse in the table.
pub fn physical_button(name: &str) -> Option<&'static PhysicalButton> {
    BUTTON_LISTS.iter().flat_map(|l| l.iter()).find(|b| b.name == name)
}

/// The config name of a button code, on any mouse in the table (a name means
/// the same code everywhere, see the tests).
pub fn button_name(code: u8) -> Option<&'static str> {
    BUTTON_LISTS.iter().flat_map(|l| l.iter()).find(|b| b.code == code).map(|b| b.name)
}

pub struct Mouse {
    hid: HidDevice,
    spec: DeviceSpec,
    /// `[device] allow_unverified` of the config file names this mouse: writes to it go ahead.
    allow_unverified: bool,
    /// Onboard profile that button and acceleration commands address.
    profile: std::cell::Cell<u8>,
    /// Whether the mouse has macro memory (None until asked).
    macro_support: std::cell::Cell<Option<bool>>,
}

impl Mouse {
    /// Open the first Razer mouse that is in the device table, or failing that
    /// any Razer device with a 90-byte control report as [`DeviceSpec::unknown`].
    /// Whether writes to an unverified mouse are allowed comes from the config file.
    /// The mouse's config file becomes [`crate::config_path`].
    pub fn open() -> Result<Mouse> {
        let mut m = Mouse::open_with(false)?;
        m.allow_unverified = crate::config::Config::allow_unverified_at(&crate::config_path(), m.product_id());
        Ok(m)
    }

    /// Take the write permission from a config that changed while the mouse was open.
    pub fn set_write_access(&mut self, cfg: &crate::config::Config) {
        self.allow_unverified = cfg.device.allow_unverified.allows(self.product_id());
    }

    pub fn open_with(allow_unverified: bool) -> Result<Mouse> {
        #[allow(unused_mut)]
        let mut known: Vec<u16> = DEVICES.iter().map(|d| d.product_id).collect();
        // Debug builds only (see `DeviceSpec::lookup`): no listed id, so the mouse is found
        // the way an unlisted one is.
        #[cfg(all(debug_assertions, not(test)))]
        if std::env::var_os("FREENAPSE_TREAT_UNLISTED").is_some() {
            known.clear();
        }
        let mut candidates: Vec<Mouse> = HidDevice::open_controls(VENDOR_RAZER, &known).into_iter().map(|hid| Mouse::from_hid(hid, allow_unverified)).collect();
        let mouse = match candidates.len() {
            0 => {
                let hid = HidDevice::open_control_any(VENDOR_RAZER, |info| {
                    // Not a keyboard's control collection (usage page 1, usage 6).
                    info.feature_report_len as usize >= HID_BUF_LEN && !(info.usage_page == 1 && info.usage == 6)
                })?;
                Mouse::from_hid(hid, allow_unverified)
            }
            1 => candidates.remove(0),
            // Several listed interfaces: a dongle whose mouse is on its cable (or switched
            // off) sits next to the one that answers. Take the first that does; when none
            // does (mouse asleep), the first listed, as before.
            _ => match candidates.iter().position(|m| m.firmware().is_ok()) {
                Some(i) => candidates.swap_remove(i),
                None => candidates.remove(0),
            },
        };
        crate::set_mouse_config(mouse.spec.config);
        Ok(mouse)
    }

    fn from_hid(hid: HidDevice, allow_unverified: bool) -> Mouse {
        let spec = DeviceSpec::lookup(hid.info.product_id);
        Mouse { hid, spec, allow_unverified, profile: std::cell::Cell::new(1), macro_support: std::cell::Cell::new(None) }
    }

    /// What the table says about this mouse.
    pub fn spec(&self) -> &DeviceSpec {
        &self.spec
    }

    /// False when every write would be refused (unverified mouse, flag not set).
    pub fn writes_allowed(&self) -> bool {
        self.spec.write_refusal(self.allow_unverified).is_none()
    }

    pub fn product_id(&self) -> u16 {
        self.hid.info.product_id
    }

    pub fn vendor_id(&self) -> u16 {
        self.hid.info.vendor_id
    }

    /// True when the mouse stores macros itself. A mouse without macro memory
    /// (the Viper V3 Pro, the Pro Click V2 Vertical) answers "not supported"
    /// to every macro command, so its macros are played by the tray app
    /// instead. Errors other than NotSupported (asleep) are propagated.
    pub fn macro_support(&self) -> Result<bool> {
        if let Some(v) = self.macro_support.get() {
            return Ok(v);
        }
        let v = match self.raw(&macros::get_storage_info()) {
            Ok(_) => true,
            Err(HidError::Status(crate::protocol::Status::NotSupported)) => false,
            Err(e) => return Err(e),
        };
        self.macro_support.set(Some(v));
        Ok(v)
    }

    /// The onboard profile this handle writes to and reads from (1 until [`Mouse::select_profile`]).
    pub fn profile(&self) -> u8 {
        self.profile.get()
    }

    pub fn is_wireless(&self) -> bool {
        self.spec.wireless
    }

    pub fn path(&self) -> &str {
        &self.hid.info.path
    }

    pub fn set_wait_ms(&mut self, ms: u64) {
        self.hid.wait = Duration::from_millis(ms);
    }

    /// Send a command. A request addressed to [`TID_MOUSE`] is re-addressed to
    /// this mouse's transaction id (a no-op on current firmware, which uses that one); writes to an
    /// unverified mouse are refused, see [`DeviceSpec::write_refusal`].
    pub fn raw(&self, req: &Report) -> Result<Report> {
        if req.transaction_id == TID_MOUSE && self.spec.transaction_id != TID_MOUSE {
            let mut r = req.clone();
            r.transaction_id = self.spec.transaction_id;
            return self.raw_as_is(&r);
        }
        self.raw_as_is(req)
    }

    /// Send a command with the transaction id it carries, no re-addressing.
    pub fn raw_as_is(&self, req: &Report) -> Result<Report> {
        guard_write(&self.spec, self.allow_unverified, req)?;
        self.hid.transact(req)
    }

    fn need_dongle(&self) -> Result<()> {
        if self.is_wireless() { Ok(()) } else { Err(HidError::Unsupported("only available through the wireless dongle")) }
    }

    fn need_pairing(&self) -> Result<()> {
        self.need_dongle()?;
        if self.spec.pairing { Ok(()) } else { Err(HidError::Unsupported("dongle pairing is not known to apply to this mouse")) }
    }

    // --- identity ---

    pub fn firmware(&self) -> Result<(u8, u8)> {
        let r = self.raw(&cmd::firmware_version(TID_MOUSE))?;
        Ok((r.arguments[0], r.arguments[1]))
    }

    pub fn serial(&self) -> Result<String> {
        let r = self.raw(&cmd::serial(TID_MOUSE))?;
        Ok(ascii(&r.arguments[..22]))
    }

    pub fn dongle_firmware(&self) -> Result<(u8, u8)> {
        self.need_dongle()?;
        let r = self.raw(&cmd::firmware_version(TID_DONGLE))?;
        Ok((r.arguments[0], r.arguments[1]))
    }

    pub fn dongle_serial(&self) -> Result<String> {
        self.need_dongle()?;
        let r = self.raw(&cmd::serial(TID_DONGLE))?;
        Ok(ascii(&r.arguments[..22]))
    }

    pub fn device_mode(&self) -> Result<u8> {
        Ok(self.raw(&cmd::get_device_mode())?.arguments[0])
    }

    pub fn set_device_mode(&self, mode: u8) -> Result<()> {
        self.raw(&cmd::set_device_mode(mode)).map(drop)
    }

    // --- power ---

    /// Battery level and charging state. A mouse without a battery answers a
    /// firmware read instead, so this still tells an answering mouse from a
    /// missing one, and reports itself as wired.
    pub fn battery(&self) -> Result<Battery> {
        if !self.spec.battery {
            self.firmware()?;
            return Ok(Battery { percent: 100, charging: false, wired: true });
        }
        let level = self.raw(&cmd::get_battery_level())?;
        let charging = match self.raw(&cmd::get_charging_status()) {
            Ok(r) => r.arguments[1] != 0,
            // A mouse on a replaceable cell (the Naga V2 HyperSpeed) has no charger to ask about.
            Err(HidError::Status(crate::protocol::Status::NotSupported)) => false,
            Err(e) => return Err(e),
        };
        Ok(Battery { percent: cmd::byte_to_percent(level.arguments[1]), charging, wired: false })
    }

    /// Seconds of inactivity before the mouse sleeps (60..=900).
    pub fn idle_time(&self) -> Result<u16> {
        let r = self.raw(&cmd::get_idle_time())?;
        Ok(u16::from_be_bytes([r.arguments[0], r.arguments[1]]))
    }

    pub fn set_idle_time(&self, seconds: u16) -> Result<()> {
        self.raw(&cmd::set_idle_time(seconds)).map(drop)
    }

    /// Low battery warning threshold in percent.
    pub fn low_battery_threshold(&self) -> Result<u8> {
        Ok(cmd::byte_to_percent(self.raw(&cmd::get_low_battery_threshold())?.arguments[0]))
    }

    pub fn set_low_battery_threshold(&self, percent: u8) -> Result<()> {
        self.raw(&cmd::set_low_battery_threshold(percent)).map(drop)
    }

    // --- performance ---

    pub fn dpi(&self) -> Result<(u16, u16)> {
        let a = self.raw(&cmd::get_dpi_xy())?.arguments;
        Ok((u16::from_be_bytes([a[1], a[2]]), u16::from_be_bytes([a[3], a[4]])))
    }

    pub fn set_dpi(&self, x: u16, y: u16) -> Result<()> {
        let max = self.spec.dpi_max;
        self.raw(&cmd::set_dpi_xy(x.clamp(DPI_MIN, max), y.clamp(DPI_MIN, max))).map(drop)
    }

    pub fn dpi_stages(&self) -> Result<DpiStages> {
        let r = self.raw(&cmd::get_dpi_stages())?;
        let a = &r.arguments;
        let active = a[1];
        let count = (a[2] as usize).min(5);
        let mut stages = Vec::with_capacity(count);
        for i in 0..count {
            let o = 3 + i * 7;
            stages.push((u16::from_be_bytes([a[o + 1], a[o + 2]]), u16::from_be_bytes([a[o + 3], a[o + 4]])));
        }
        Ok(DpiStages { active, stages })
    }

    pub fn set_dpi_stages(&self, active: u8, stages: &[(u16, u16)]) -> Result<()> {
        let max = self.spec.dpi_max;
        let stages: Vec<(u16, u16)> = stages.iter().take(5).map(|(x, y)| (x.clamp(&DPI_MIN, &max).to_owned(), y.clamp(&DPI_MIN, &max).to_owned())).collect();
        let active = active.clamp(1, stages.len().max(1) as u8);
        self.raw(&cmd::set_dpi_stages(active, &stages))?;
        // Keep the live DPI in sync with the selected stage, like Synapse does.
        if let Some((x, y)) = stages.get(active as usize - 1) {
            self.set_dpi(*x, *y)?;
        }
        Ok(())
    }

    pub fn polling_rate(&self) -> Result<u16> {
        match self.spec.polling {
            PollingStyle::HyperPolling => {
                let a = self.raw(&cmd::get_polling_rate())?.arguments;
                cmd::polling_from_code(a[1]).or_else(|| cmd::polling_from_code(a[0])).ok_or(HidError::NoResponse)
            }
            PollingStyle::Classic => {
                let a = self.raw(&cmd::get_polling_rate_classic())?.arguments;
                Ok(cmd::polling_from_code_classic(a[0]).unwrap_or(0))
            }
        }
    }

    pub fn set_polling_rate(&self, hz: u16) -> Result<()> {
        if !self.spec.polling_rates.contains(&hz) {
            return Err(HidError::Invalid(format!("polling rate must be one of {} on the {}", self.spec.rates_text(), self.spec.name)));
        }
        match self.spec.polling {
            PollingStyle::HyperPolling => {
                self.raw(&cmd::set_polling_rate(hz, 0x00))?;
                self.raw(&cmd::set_polling_rate(hz, 0x01))?;
                Ok(())
            }
            PollingStyle::Classic => {
                let code = cmd::polling_code_classic(hz).ok_or(HidError::Unsupported("the classic polling command has no code for that rate"))?;
                self.raw(&cmd::set_polling_rate_classic(code)).map(drop)
            }
        }
    }

    // --- dongle ---

    pub fn dongle_led_mode(&self) -> Result<u8> {
        self.need_dongle()?;
        Ok(self.raw(&cmd::get_dongle_led_mode())?.arguments[0])
    }

    pub fn set_dongle_led_mode(&self, mode: u8) -> Result<()> {
        self.need_dongle()?;
        self.raw(&cmd::set_dongle_led_mode(mode)).map(drop)
    }

    // --- sensor ---

    pub fn sensor(&self) -> Result<SensorStatus> {
        let lift = self.raw(&sensor::get_lift())?.arguments;
        let state = self.raw(&sensor::get_state())?.arguments;
        Ok(SensorStatus { use_calibration: state[2] != 0, mode: lift[2], height: lift[3] })
    }

    /// Write a tracking plan in the order Synapse's engine for this mouse does.
    pub fn apply_tracking(&self, plan: &SensorPlan) -> Result<()> {
        if !self.spec.sensor_tracking {
            return Err(HidError::Unsupported("the sensor tracking page is not known to apply to this mouse"));
        }
        // Firmware 1.11 answers "Failure" to a lift-setting write that repeats the
        // mode it already has, although it applies it, so the status of that one
        // write is not trusted: the result is read back at the end instead.
        let tolerant = |r: &crate::protocol::Report| match self.raw(r) {
            Err(crate::hid::HidError::Status(crate::protocol::Status::Failure)) => Ok(()),
            other => other.map(drop),
        };
        if plan.state {
            // Asymmetric cut-off: state on, lift mode 4, then the two level bytes.
            self.raw(&sensor::set_state(true))?;
            tolerant(&sensor::set_lift(plan.lift.0, plan.lift.1))?;
            if let Some(cfg) = &plan.config {
                self.raw(&sensor::set_config(cfg))?;
            }
        } else {
            // Smart Tracking: state off first; with the state on the firmware
            // drops a mode-1 write to height 0 instead of applying it.
            self.raw(&sensor::set_state(false))?;
            tolerant(&sensor::set_lift(plan.lift.0, plan.lift.1))?;
        }
        let s = self.sensor()?;
        if s.mode != plan.lift.0 || s.height != plan.lift.1 || s.use_calibration != plan.state {
            return Err(crate::hid::HidError::Status(crate::protocol::Status::Failure));
        }
        Ok(())
    }

    /// Sensor rotation: (enabled, degrees).
    pub fn rotation(&self) -> Result<(bool, i8)> {
        if !self.spec.supports_rotation {
            return Err(HidError::Unsupported("sensor rotation is not supported on this mouse"));
        }
        let a = self.raw(&sensor::get_angle())?.arguments;
        Ok((a[1] != 0, a[2] as i8))
    }

    pub fn set_rotation(&self, degrees: i8) -> Result<()> {
        if !self.spec.supports_rotation {
            return Err(HidError::Unsupported("sensor rotation is not supported on this mouse"));
        }
        self.raw(&sensor::set_angle(degrees != 0, degrees)).map(drop)
    }

    // --- lighting ---

    fn led(&self, zone: &str) -> Result<u8> {
        self.spec.lighting.iter().find(|(n, _)| *n == zone).map(|(_, l)| *l).ok_or(HidError::Unsupported("this mouse has no such lighting zone"))
    }

    /// A zone's effect; None when it runs one freenapse does not write (reactive, wave...).
    pub fn lighting(&self, zone: &str) -> Result<Option<lighting::Effect>> {
        let a = self.raw(&lighting::get_effect(self.led(zone)?))?.arguments;
        Ok(lighting::decode_effect(&a))
    }

    pub fn set_lighting(&self, zone: &str, e: lighting::Effect) -> Result<()> {
        self.raw(&lighting::set_effect(self.led(zone)?, e)).map(drop)
    }

    /// A zone's brightness, 0..=100 %.
    pub fn brightness(&self, zone: &str) -> Result<u8> {
        Ok(cmd::byte_to_percent(self.raw(&lighting::get_brightness(self.led(zone)?))?.arguments[2]))
    }

    pub fn set_brightness(&self, zone: &str, percent: u8) -> Result<()> {
        self.raw(&lighting::set_brightness(self.led(zone)?, cmd::percent_to_byte(percent.min(100)))).map(drop)
    }

    /// Raw reads of every sensor register we know about, for diagnostics.
    pub fn sensor_dump(&self) -> Vec<(&'static str, Result<Vec<u8>>)> {
        let regs: [(&str, Report); 4] = [
            ("state   0b/83", sensor::get_state()),
            ("lift    0b/8b", sensor::get_lift()),
            ("config  0b/85", sensor::get_config()),
            ("angle   0b/94", sensor::get_angle()),
        ];
        regs.into_iter()
            .map(|(name, req)| {
                let n = req.data_size as usize;
                (name, self.raw(&req).map(|r| r.arguments[..n].to_vec()))
            })
            .collect()
    }

    // --- dynamic sensitivity (onboard acceleration) ---

    /// (enabled, mode) stored in the mouse.
    pub fn acceleration(&self) -> Result<(bool, accel::Mode)> {
        if !self.spec.supports_acceleration {
            return Err(HidError::Unsupported("Dynamic Sensitivity is not supported on this mouse"));
        }
        let p = self.profile();
        let st = self.raw(&accel::get_state(p))?.arguments;
        let md = self.raw(&accel::get_mode(p))?.arguments;
        Ok((st[1] != 0, accel::Mode::from_byte(md[1]).unwrap_or(accel::Mode::Classic)))
    }

    /// Write the acceleration settings in Synapse's order: state, then (when
    /// on) the mode, then the custom curve in 32 packets of 8 samples.
    pub fn set_acceleration(&self, on: bool, mode: accel::Mode, curve: Option<&[f32; accel::POINTS]>) -> Result<()> {
        if !self.spec.supports_acceleration {
            return Err(HidError::Unsupported("Dynamic Sensitivity is not supported on this mouse"));
        }
        let p = self.profile();
        self.raw(&accel::set_state(p, on))?;
        if !on {
            return Ok(());
        }
        self.raw(&accel::set_mode(p, mode))?;
        if mode == accel::Mode::Custom {
            if let Some(c) = curve {
                for (i, chunk) in c.chunks(accel::CHUNK).enumerate() {
                    self.raw(&accel::set_curve_chunk(p, mode, (i * accel::CHUNK) as u8, chunk))?;
                    thread::sleep(Duration::from_millis(15));
                }
            }
        }
        Ok(())
    }

    /// Read `count` samples of the stored custom curve starting at `offset`.
    pub fn acceleration_curve_chunk(&self, offset: u8, count: u8) -> Result<Vec<f32>> {
        if !self.spec.supports_acceleration {
            return Err(HidError::Unsupported("Dynamic Sensitivity is not supported on this mouse"));
        }
        let a = self.raw(&accel::get_curve_chunk(self.profile(), accel::Mode::Custom, offset, count))?.arguments;
        let n = (a[4] as usize).min(accel::CHUNK);
        Ok((0..n).map(|i| f32::from_le_bytes([a[5 + i * 4], a[6 + i * 4], a[7 + i * 4], a[8 + i * 4]])).collect())
    }

    /// The whole stored custom curve (32 reads).
    pub fn acceleration_curve(&self) -> Result<[f32; accel::POINTS]> {
        let mut out = [0f32; accel::POINTS];
        for i in (0..accel::POINTS).step_by(accel::CHUNK) {
            let v = self.acceleration_curve_chunk(i as u8, accel::CHUNK as u8)?;
            out[i..i + v.len()].copy_from_slice(&v);
        }
        Ok(out)
    }

    // --- onboard profiles ---

    /// (existing profiles, maximum the mouse supports).
    pub fn profiles(&self) -> Result<(u8, u8)> {
        let count = self.raw(&cmd::get_profile_count())?.arguments[0];
        let max = self.raw(&cmd::get_max_profiles())?.arguments[0];
        Ok((count, max))
    }

    /// Ids of the profiles stored in the mouse.
    pub fn profile_list(&self) -> Result<Vec<u8>> {
        let a = self.raw(&cmd::get_profile_list())?.arguments;
        let n = (a[0] as usize).min(5);
        Ok(a[1..1 + n].to_vec())
    }

    /// The profile the mouse itself reports as active (a mouse that holds a single profile answers Failure).
    pub fn active_profile(&self) -> Result<u8> {
        Ok(self.raw(&cmd::get_active_profile())?.arguments[0])
    }

    /// Make `id` the profile this handle addresses and the mouse's active one:
    /// creates the slot when it is missing and the mouse has room, and skips
    /// the activation when the mouse holds that single profile already.
    pub fn select_profile(&self, id: u8) -> Result<()> {
        if !(1..=5).contains(&id) {
            return Err(HidError::Unsupported("onboard profile id must be 1..5"));
        }
        let (_, max) = self.profiles()?;
        let list = self.profile_list()?;
        if !list.contains(&id) {
            if id > max {
                return Err(HidError::Unsupported("the mouse does not have that many onboard profiles"));
            }
            self.raw(&cmd::create_profile(id))?;
        }
        if !(list.len() == 1 && list[0] == id) {
            self.raw(&cmd::set_active_profile(id))?;
        }
        self.profile.set(id);
        Ok(())
    }

    // --- buttons ---

    pub fn button(&self, profile: u8, button: u8, hypershift: bool) -> Result<ButtonFunction> {
        let a = self.raw(&cmd::get_button_function(profile, button, hypershift))?.arguments;
        let mut f = [0u8; 7];
        f.copy_from_slice(&a[3..10]);
        Ok(ButtonFunction(f))
    }

    pub fn set_button(&self, profile: u8, button: u8, hypershift: bool, f: ButtonFunction) -> Result<()> {
        self.raw(&cmd::set_button_function(profile, button, hypershift, &f.0)).map(drop)
    }

    // --- onboard macros ---

    pub fn macro_storage(&self) -> Result<MacroStorage> {
        let a = self.raw(&macros::get_storage_info())?.arguments;
        let dw = |o: usize| u32::from_be_bytes([a[o], a[o + 1], a[o + 2], a[o + 3]]);
        Ok(MacroStorage { max_id: u16::from_be_bytes([a[0], a[1]]), total: dw(2), available: dw(6), recyclable: dw(10) })
    }

    /// Ids of the macros stored in the mouse.
    pub fn macro_ids(&self) -> Result<Vec<u16>> {
        let a = self.raw(&macros::get_id_list())?.arguments;
        let n = (u16::from_be_bytes([a[2], a[3]]) as usize).min(38);
        Ok((0..n).map(|i| u16::from_be_bytes([a[4 + 2 * i], a[5 + 2 * i]])).collect())
    }

    pub fn macro_data_size(&self, id: u16) -> Result<u32> {
        let a = self.raw(&macros::get_data_size(id))?.arguments;
        Ok(u32::from_be_bytes([a[2], a[3], a[4], a[5]]))
    }

    /// The stored event bytes of a macro.
    pub fn macro_data(&self, id: u16) -> Result<Vec<u8>> {
        let size = self.macro_data_size(id)? as usize;
        let mut out = Vec::with_capacity(size);
        while out.len() < size {
            let want = (size - out.len()).min(macros::DATA_CHUNK) as u8;
            let a = self.raw(&macros::get_data_chunk(id, out.len() as u32, want))?.arguments;
            let got = (a[6] as usize).min(macros::DATA_CHUNK);
            if got == 0 {
                break;
            }
            out.extend_from_slice(&a[7..7 + got]);
            thread::sleep(Duration::from_millis(10));
        }
        Ok(out)
    }

    /// The name stored in the macro's name structure.
    pub fn macro_name(&self, id: u16) -> Result<String> {
        let a = self.raw(&macros::get_name_chunk(id, 0))?.arguments;
        Ok(macros::name_from_structure(&a[6..]))
    }

    /// Store a macro, replacing any with the same id, in Synapse's order:
    /// allocate, name structure in 64-byte chunks, event data in 72-byte chunks.
    pub fn write_macro(&self, id: u16, name: &str, data: &[u8]) -> Result<()> {
        if self.macro_ids()?.contains(&id) {
            self.raw(&macros::delete(id))?;
            thread::sleep(Duration::from_millis(20));
        }
        let st = self.macro_storage()?;
        if macros::required_memory(data.len()) > st.available {
            return Err(HidError::Unsupported("not enough macro memory in the mouse: delete a macro first"));
        }
        self.raw(&macros::allocate(id, data.len() as u32))?;
        thread::sleep(Duration::from_millis(10));
        let s = macros::name_structure(id, name, data.len() as u32);
        for off in (0..macros::NAME_STRUCT_LEN).step_by(macros::NAME_CHUNK) {
            let end = (off + macros::NAME_CHUNK).min(macros::NAME_STRUCT_LEN);
            self.raw(&macros::set_name_chunk(id, off as u16, macros::NAME_STRUCT_LEN as u16, &s[off..end]))?;
            thread::sleep(Duration::from_millis(10));
        }
        for off in (0..data.len()).step_by(macros::DATA_CHUNK) {
            let end = (off + macros::DATA_CHUNK).min(data.len());
            self.raw(&macros::set_data_chunk(id, off as u32, &data[off..end]))?;
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    pub fn delete_macro(&self, id: u16) -> Result<()> {
        self.raw(&macros::delete(id)).map(drop)
    }

    // --- dongle pairing ---

    /// Devices the dongle is paired with.
    pub fn paired_devices(&self) -> Result<Vec<PairedDevice>> {
        self.need_pairing()?;
        let a = self.raw(&cmd::get_paired_devices(TID_DONGLE))?.arguments;
        let n = (a[0] as usize).min(8);
        // Empty slots are reported as product id 0xffff.
        Ok((0..n)
            .map(|i| PairedDevice { status: a[1 + 3 * i], product_id: u16::from_be_bytes([a[2 + 3 * i], a[3 + 3 * i]]) })
            .filter(|d| d.product_id != 0xffff && d.product_id != 0)
            .collect())
    }

    /// Put the dongle in pairing mode for a device with this product id. Returns the mode byte it answers.
    pub fn start_pairing(&self, product_id: u16) -> Result<u8> {
        self.need_pairing()?;
        Ok(self.raw(&cmd::set_pairing_mode(TID_DONGLE, cmd::PAIRING_START, product_id))?.arguments[0])
    }

    pub fn cancel_pairing(&self, product_id: u16) -> Result<()> {
        self.need_pairing()?;
        self.raw(&cmd::set_pairing_mode(TID_DONGLE, cmd::PAIRING_CANCEL, product_id)).map(drop)
    }

    /// Forget the pairing with the device that has this product id.
    pub fn unpair(&self, product_id: u16) -> Result<()> {
        self.need_pairing()?;
        self.raw(&cmd::unpair(TID_DONGLE, product_id)).map(drop)
    }

    pub fn auto_pairing(&self) -> Result<bool> {
        self.need_pairing()?;
        Ok(self.raw(&cmd::get_auto_pairing(TID_DONGLE))?.arguments[0] != 0)
    }

    pub fn set_auto_pairing(&self, on: bool) -> Result<()> {
        self.need_pairing()?;
        self.raw(&cmd::set_auto_pairing(TID_DONGLE, on)).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_lookup() {
        let wired = DeviceSpec::lookup(0x00C0);
        assert_eq!(wired.name, "Razer Viper V3 Pro (wired)");
        assert!(!wired.wireless && !wired.pairing && wired.verified);
        assert_eq!((wired.polling, wired.polling_rates), (PollingStyle::Classic, &RATES_CLASSIC[..]));
        let wireless = DeviceSpec::lookup(0x00C1);
        assert_eq!(wireless.name, "Razer Viper V3 Pro (wireless)");
        assert!(wireless.wireless && wireless.pairing && wireless.sensor_tracking && wireless.verified);
        assert_eq!(
            (wireless.polling, wireless.polling_rates, wireless.dpi_max, wireless.transaction_id),
            (PollingStyle::HyperPolling, &RATES_HYPERPOLLING[..], 35000, TID_MOUSE)
        );
        assert_eq!(wireless.rates_text(), "125/250/500/1000/2000/4000/8000");
        assert!(wireless.dpi_ok(35000) && !wireless.dpi_ok(35001) && !wireless.dpi_ok(99));
        // Every row has a distinct product id and a non-empty rate list.
        for list in BUTTON_LISTS {
            for (i, b) in list.iter().enumerate() {
                assert!(list[..i].iter().all(|o| o.code != b.code && o.name != b.name), "duplicate button {}", b.name);
                // A name means the same button on every mouse that has it.
                assert_eq!(physical_button(b.name).map(|p| p.code), Some(b.code), "{}", b.name);
            }
        }
        assert_eq!(&BASILISK_V2_BUTTONS[..7], &BUTTONS[..7], "the art and the config expect the seven clicks first");
        assert_eq!(&BASILISK_V3_BUTTONS[..7], &BUTTONS[..7]);
        // The Viper V2 Pro (issue 6): no assignable wheel, so the five clicks and the DPI button;
        // verified through its receiver and over its cable (issue 13).
        assert_eq!(&VIPER_V2_PRO_BUTTONS[..5], &BUTTONS[..5], "the art expects the five clicks first");
        assert!(VIPER_V2_PRO_BUTTONS.iter().all(|b| b.name != "scroll-up" && b.name != "scroll-down"));
        let (cable, receiver) = (DeviceSpec::find(0x00A5).unwrap(), DeviceSpec::find(0x00A6).unwrap());
        assert!(receiver.verified && cable.verified);
        for p in [cable, receiver] {
            assert!(!p.supports_acceleration && !p.supports_rotation, "{}", p.name);
            assert_eq!(p.buttons, VIPER_V2_PRO_BUTTONS, "{}", p.name);
        }
        // The Viper 8KHz (issue 14): wired only, no battery, no sensor page; the seven clicks first,
        // then the two right-flank buttons, which ship as back and forward, and the DPI button.
        let v8k = DeviceSpec::find(0x0091).unwrap();
        assert!(v8k.verified && !v8k.wireless && !v8k.battery && !v8k.supports_acceleration && !v8k.supports_rotation);
        assert_eq!((v8k.dpi_max, v8k.polling, v8k.buttons), (20000, PollingStyle::HyperPolling, VIPER_8K_BUTTONS));
        assert_eq!(&VIPER_8K_BUTTONS[..7], &BUTTONS[..7], "the art and the config expect the seven clicks first");
        assert_eq!(VIPER_8K_BUTTONS.len(), 10);
        for (flank, side) in [("right-front", "back"), ("right-rear", "forward")] {
            assert_eq!(physical_button(flank).unwrap().default, physical_button(side).unwrap().default, "{flank}");
        }
        // The Naga V2 HyperSpeed (issue 12): listed from a probe, writes confirmed by its owner.
        // No back, forward or 0x60; the art expects the three clicks first.
        let naga = DeviceSpec::find(0x00B4).unwrap();
        assert!(naga.verified && naga.wireless && naga.battery && !naga.pairing && !naga.sensor_tracking);
        assert!(!naga.supports_acceleration && !naga.supports_rotation);
        assert_eq!(
            (naga.dpi_max, naga.polling, naga.polling_rates, naga.buttons),
            (30000, PollingStyle::Classic, &RATES_CLASSIC[..], NAGA_V2_HYPERSPEED_BUTTONS)
        );
        assert_eq!(crate::config_file_name(naga.config), "config-naga-v2-hyperspeed.toml");
        assert_eq!(&NAGA_V2_HYPERSPEED_BUTTONS[..3], &BUTTONS[..3]);
        assert_eq!(NAGA_V2_HYPERSPEED_BUTTONS.len(), 21);
        assert!(NAGA_V2_HYPERSPEED_BUTTONS.iter().all(|b| !matches!(b.name, "back" | "forward" | "dpi")));
        for n in 1..=12u8 {
            let key = [0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2d, 0x2e][n as usize - 1];
            let b = physical_button(&format!("side-{n}")).unwrap();
            assert_eq!((b.code, b.default), (0x3f + n, ButtonFunction::key(0, key)), "side-{n}");
        }
        // The Basilisk V3 (issue 5): listed from a probe, writes confirmed by its owner.
        let v3 = DeviceSpec::find(0x0099).unwrap();
        assert!(v3.verified && !v3.wireless && !v3.battery && !v3.supports_acceleration && !v3.supports_rotation);
        assert_eq!((v3.dpi_max, v3.polling, v3.buttons.len()), (26000, PollingStyle::Classic, 13));
        assert_eq!(crate::config_file_name(v3.config), "config-basilisk-v3.toml");
        assert_eq!(button_name(0x6a), Some("scroll-mode"));
        // The Basilisk V3 Pro (issue 9): cable, HyperSpeed dongle and Mouse Dock Pro are one mouse.
        for pid in [0x00AA, 0x00AB, 0x00A4] {
            let p = DeviceSpec::find(pid).unwrap();
            // Its owner confirmed writes over the cable and through the dock, not the HyperSpeed dongle.
            assert_eq!(p.verified, pid != 0x00AB, "{}", p.name);
            assert!(p.battery && !p.pairing && !p.supports_acceleration && !p.supports_rotation, "{}", p.name);
            assert_eq!((p.dpi_max, p.buttons, p.wireless), (30000, BASILISK_V3_BUTTONS, pid != 0x00AA), "{}", p.name);
            assert_eq!(crate::config_file_name(p.config), "config-basilisk-v3-pro.toml");
        }
        let dock = DeviceSpec::find(0x00A4).unwrap();
        assert_eq!((dock.polling, dock.rates_text().as_str()), (PollingStyle::HyperPolling, "125/500/1000/2000/4000/8000"));
        assert_eq!(DeviceSpec::find(0x00AA).unwrap().polling, PollingStyle::Classic);
        assert_eq!(v3.buttons.iter().find(|b| b.name == "dpi").map(|b| b.default), Some(ButtonFunction::dpi_cycle()));
        assert_eq!(BUTTONS[7], PhysicalButton { name: "dpi", code: 0x60, default: ButtonFunction::dpi_cycle() });
        assert_eq!(button_name(0x60), Some("dpi"));
        assert_eq!(button_name(0x0b), Some("dpi-up"));
        assert_eq!(button_name(0x61), None);
        assert_eq!(ButtonFunction::dpi_cycle().describe(), "DPI cycle");
        // The Viper V3 Pro SE (issue 8): classic polling on both rows, both verified by its owner.
        for pid in [0x00DE, 0x00DF] {
            let se = DeviceSpec::find(pid).unwrap();
            assert!(!se.sensor_tracking && !se.pairing && se.battery && se.wireless == (pid == 0x00DF) && se.verified);
            assert_eq!((se.dpi_max, se.polling, se.polling_rates, se.buttons), (35000, PollingStyle::Classic, &RATES_CLASSIC[..], BUTTONS));
            assert_eq!(crate::config_file_name(se.config), "config.toml");
        }
        // A row that names no file keeps config.toml; the Basilisk V2 has its own file and no battery.
        let b = DeviceSpec::find(0x0085).unwrap();
        assert!(b.verified && !b.battery && b.lighting.len() == 2);
        assert_eq!(crate::config_file_name(b.config), "config-basilisk-v2.toml");
        // The Basilisk Ultimate (my probe through the receiver, firmware 1.7): one mouse
        // over the cable and through its receiver, the Basilisk V2's buttons and defaults, classic
        // polling. I confirmed writes through the receiver; the wired row is not probed yet.
        for pid in [0x0086, 0x0088] {
            let u = DeviceSpec::find(pid).unwrap();
            assert!(u.battery && !u.sensor_tracking && !u.pairing && !u.supports_acceleration && !u.supports_rotation, "{}", u.name);
            assert_eq!((u.dpi_max, u.polling, u.polling_rates, u.buttons, u.transaction_id), (20000, PollingStyle::Classic, &RATES_CLASSIC[..], BASILISK_V2_BUTTONS, 0x1f), "{}", u.name);
            assert_eq!(crate::config_file_name(u.config), "config-basilisk-ultimate.toml");
        }
        assert!(!DeviceSpec::find(0x0086).unwrap().wireless && DeviceSpec::find(0x0088).unwrap().wireless);
        assert!(!DeviceSpec::find(0x0086).unwrap().verified && DeviceSpec::find(0x0088).unwrap().verified, "only the receiver row is verified");
        assert_eq!(crate::config_file_name(DeviceSpec::find(0x00C8).unwrap().config), "config-pro-click-v2-vertical.toml");
        // Wired and wireless Pro Click are one mouse: one config file, the wired row still unverified.
        let pc_wired = DeviceSpec::find(0x00C7).unwrap();
        assert!(!pc_wired.wireless && !pc_wired.verified && pc_wired.battery);
        assert_eq!(pc_wired.config, DeviceSpec::find(0x00C8).unwrap().config);
        assert_eq!(crate::config_file_name(DeviceSpec::any_mouse().config), "config.toml");
        assert_eq!(crate::config_file_name(DeviceSpec::find(0x00C0).unwrap().config), "config.toml");
        assert_eq!(crate::config_file_name(DeviceSpec::find(0x00C1).unwrap().config), "config.toml");
        for (i, d) in DEVICES.iter().enumerate() {
            assert!(!d.polling_rates.is_empty(), "{}", d.name);
            assert!(DEVICES[..i].iter().all(|o| o.product_id != d.product_id), "duplicate 0x{:04x}", d.product_id);
        }
        // The author's Viper V3 Pro (wired and wireless) and Basilisk V2, the Pro Click V2 Vertical (issue 4)
        // the Basilisk V3 (issue 5), the Viper V3 Pro SE, wired and through its receiver (issue 8),
        // the Basilisk V3 Pro over its cable and the Mouse Dock Pro (issue 9),
        // the Viper V2 Pro through its receiver (issue 6) and over its cable (issue 13),
        // the Viper 8KHz (issue 14), the Naga V2 HyperSpeed through its receiver (issue 12),
        // and the Basilisk Ultimate through its receiver.
        assert_eq!(DEVICES.iter().filter(|d| d.verified).count(), 14);
    }

    #[test]
    fn placeholder_accepts_what_any_row_accepts() {
        let any = DeviceSpec::any_mouse();
        assert_eq!(DeviceSpec::default(), *any);
        assert!(any.is_placeholder() && !any.is_known());
        assert_eq!(any.name, "Razer mouse");
        assert_eq!(any.buttons, BUTTONS);
        assert_eq!(DPI_MAX_ANY, DEVICES.iter().map(|d| d.dpi_max).max().unwrap());
        for d in DEVICES {
            assert!(!d.is_placeholder(), "{}", d.name);
            assert!(any.dpi_ok(d.dpi_max), "{}", d.name);
            assert!(d.polling_rates.iter().all(|hz| any.polling_rates.contains(hz)), "{}", d.name);
            // Nothing a row has is hidden before a mouse is open.
            assert!(any.sensor_tracking >= d.sensor_tracking && any.pairing >= d.pairing && any.battery >= d.battery, "{}", d.name);
            assert!(any.supports_acceleration >= d.supports_acceleration && any.supports_rotation >= d.supports_rotation, "{}", d.name);
        }
        assert!(!DeviceSpec::unknown(0x0123).is_placeholder());
    }

    #[test]
    fn spec_unknown() {
        let u = DeviceSpec::lookup(0x0123);
        assert_eq!(u, DeviceSpec::unknown(0x0123));
        assert_eq!(u.name, "Razer mouse 0x0123");
        assert!(!u.is_known() && !u.verified && !u.wireless && !u.pairing && !u.sensor_tracking);
        assert_eq!((u.polling, u.dpi_max, u.transaction_id), (PollingStyle::Classic, 30000, TID_MOUSE));
        assert!(DeviceSpec::lookup(0x00B7).is_known());
    }

    #[test]
    fn deathadder_wired_capabilities_are_conservative() {
        let d = DeviceSpec::lookup(0x00B6);
        assert!(!d.verified && !d.wireless);
        assert!(!d.sensor_tracking, "successful sensor reads do not establish safe writes");
        assert!(!d.supports_acceleration && !d.supports_rotation);
        assert_eq!((d.transaction_id, d.polling, d.polling_rates, d.dpi_max), (0x1f, PollingStyle::Classic, &RATES_CLASSIC[..], 30000));
        assert!(matches!(guard_write(&d, false, &cmd::set_polling_rate_classic(1)), Err(HidError::Unverified(_))));
        assert!(guard_write(&d, true, &cmd::set_polling_rate_classic(1)).is_ok());
        let wireless = DeviceSpec::lookup(0x00B7);
        assert!(!wireless.verified && wireless.supports_acceleration && wireless.supports_rotation);
        assert_eq!(wireless.dpi_max, 35000);
        assert!(!wireless.sensor_tracking);
        // Unlike a row whose getters answered (the Viper V3 Pro's).
        let answered = DeviceSpec::lookup(0x00C1);
        assert!(answered.supports_acceleration && answered.supports_rotation);
    }

    #[test]
    fn unknown_device_refuses_writes() {
        let unknown = DeviceSpec::unknown(0x0123);
        let read = cmd::get_dpi_xy();
        let write = cmd::set_dpi_xy(800, 800);
        assert!(guard_write(&unknown, false, &read).is_ok());
        match guard_write(&unknown, false, &write) {
            Err(HidError::Unverified(why)) => {
                assert!(why.contains("freenapse probe") && why.contains("0x0123") && why.contains("allow_unverified"), "{why}");
            }
            other => panic!("{other:?}"),
        }
        assert!(guard_write(&unknown, true, &write).is_ok());
        // A table row that nobody verified is refused too, with its name.
        let listed = DeviceSpec::lookup(0x00B7);
        let why = listed.write_refusal(false).unwrap();
        assert!(why.contains("DeathAdder V3 Pro") && why.contains("not confirmed") || why.contains("nobody has confirmed"), "{why}");
        assert!(guard_write(&listed, false, &write).is_err());
        // Every verified row writes freely.
        for d in DEVICES.iter().filter(|d| d.verified) {
            assert!(guard_write(d, false, &write).is_ok(), "{}", d.name);
        }
    }
}

fn ascii(bytes: &[u8]) -> String {
    bytes.iter().take_while(|b| **b != 0).map(|b| if b.is_ascii_graphic() { *b as char } else { '?' }).collect()
}
