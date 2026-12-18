# Razer Synapse 4 feature map for Razer mice, and what freenapse does with it

Sources: the behaviour of Synapse 4 with the author's mice (a Viper V3 Pro
and a Basilisk V2) as observed on one machine (studied for interoperability
only; freenapse contains no Razer code, files or assets), the GPL OpenRazer
driver, the razerqdhid protocol notes, and the `freenapse probe` outputs
owners of other mice posted in issues.
Everything marked *verified* was exercised against a real mouse: the Viper V3
Pro through the HyperPolling dongle unless the line names another one. Which
mice freenapse writes to, and what each accepts, is under "Supported mice".

## What Synapse costs

| | Synapse 4 (measured) |
|---|---|
| Processes | 11 x `RazerAppEngine.exe` (Electron) + `razer_elevation_service` + `Razer Game Manager Service 3` |
| Working set | ~1.5 GB total (largest process 260 MB) |
| CPU | the "background-manager" renderer polls the device and runs a game-detection engine continuously |
| Storage | 220 MB Electron runtime plus per-product modules downloaded on demand |

freenapse: one `freenapse.exe` (~0.9 MB: tray icon, settings window and CLI), no services, no installer, no runtime.

### The settings window

`freenapse.exe` carries a settings window with the controls of Synapse's mouse
page in a game-client layout: a navigation sidebar (Customize / Performance /
Calibration / Power / Games / Roadmap, Settings, and a device card with the
battery), a page header, and flat cards of settings rows following the
Windows 11 / Fluent 2 guidance written down in DESIGN.md (tokens, type ramp,
spacing, states).
It is pure Win32 + GDI (cards, toggles, segmented chips, sliders, the game
tiles and the mouse drawing are painted by hand with GradientFill / AlphaBlend
for the subtle gradients, the tile hover shadow and the battery reflection; icons are glyphs of Segoe Fluent
Icons; game covers are decoded with GDI+; only the text boxes are real EDIT
controls), dark themed, per-monitor DPI aware. Like Synapse it has no apply
button: each control writes its setting to the mouse (and to the config file)
the moment it changes; while the mouse is asleep the change stays pending and
is pushed when it wakes. Open it by clicking the tray icon, with
`freenapse ui`, or by launching the tray executable a second time.

## Supported mice

The device table in `src/device.rs` decides how a product id is addressed and
what it accepts. Only verified rows are written to; the others are read-only
until an owner confirms them (`CONTRIBUTING.md`, "Adding a mouse"). Facts for
the unverified rows come from OpenRazer's device list.

| Mouse | Product id | Transaction id | Polling command | Rates (Hz) | DPI max | Tracking page | Dongle pairing | Verified by |
|---|---|---|---|---|---|---|---|---|
| Viper V3 Pro, wired | 0x00C0 | 0x1f | classic `00/05` | 125, 500, 1000 | 35000 | ✅ | — | the author |
| Viper V3 Pro, HyperSpeed / HyperPolling dongle | 0x00C1 | 0x1f | HyperPolling `00/40` | 125 .. 8000 | 35000 | ✅ | ✅ | the author |
| Viper V3 Pro SE, wired | 0x00DE | 0x1f | classic `00/05` | 125, 500, 1000 | 35000 | ❓ | — | yumo953 (issue 8) |
| Viper V3 Pro SE, HyperSpeed 1000 Hz receiver | 0x00DF | 0x1f | classic `00/05` | 125, 500, 1000 | 35000 | ❓ | — | yumo953 (issue 8) |
| HyperPolling wireless dongle (standalone) | 0x00B3 | 0x1f | HyperPolling | 125 .. 8000 | 30000 | ❓ | ✅ | nobody yet |
| DeathAdder V4 Pro, wired / wireless | 0x00BE / 0x00BF | 0x1f | HyperPolling | 125 .. 8000 | 45000 | ❓ | wireless | nobody yet |
| DeathAdder V3 Pro, wired | 0x00B6 | 0x1f | classic `00/05` | 125, 500, 1000 | 30000 | ❓ (smart lift only) | — | — |
| DeathAdder V3 Pro, wireless | 0x00B7 | 0x1f | classic | 125, 500, 1000 | 35000 | ❓ | — | nobody yet |
| DeathAdder V3 (wired, 8K) | 0x00B2 | 0x1f | HyperPolling | 125 .. 8000 | 30000 | ❓ | — | nobody yet |
| Viper V2 Pro, bundled receiver | 0x00A6 | 0x1f | classic `00/05` | 125, 500, 1000 | 30000 | ❓ | — | systmrrr (issue 6) |
| Viper V2 Pro, wired | 0x00A5 | 0x1f | classic | 125, 500, 1000 | 30000 | ❓ | — | 625045508 (cable, issue 13) |
| Viper V3 HyperSpeed | 0x00B8 | 0x1f | classic | 125, 500, 1000 | 30000 | ❓ | — | nobody yet |
| Viper Mini SE, wired / wireless | 0x009E / 0x009F | 0x1f | HyperPolling | 125, 500, 1000 / 125 .. 8000 | 30000 | ❓ | wireless | nobody yet |
| Viper 8KHz | 0x0091 | 0xff | HyperPolling | 125, 500 .. 8000 | 20000 | ❓ | — | 625045508 (cable, issue 14) |
| Cobra Pro, wired / wireless | 0x00AF / 0x00B0 | 0x1f | classic | 125, 500, 1000 | 30000 | ❓ | — | nobody yet |
| Pro Click V2 Vertical, HyperSpeed dongle | 0x00C8 | 0x1f | classic | 125, 500, 1000 | 30000 | ❓ | — | Kosminaut13 (issue 4) |
| Pro Click V2 Vertical, wired | 0x00C7 | 0x1f | classic | 125, 500, 1000 | 30000 | ❓ | — | nobody yet (shares the dongle row's config file) |
| Basilisk V2 (wired) | 0x0085 | 0x1f | classic `00/05` | 125, 500, 1000 | 20000 | — | — | the author |
| Basilisk V3 (wired) | 0x0099 | 0x1f | classic `00/05` | 125, 500, 1000 | 26000 | — | — | YiQuSi (issue 5) |
| Basilisk V3 Pro, wired | 0x00AA | 0x1f | classic `00/05` | 125, 500, 1000 | 30000 | ❓ | — | eXtreme (issue 9) |
| Basilisk V3 Pro, Mouse Dock Pro | 0x00A4 | 0x1f | HyperPolling `00/40` | 125, 500 .. 8000 | 30000 | ❓ | ❓ | eXtreme (issue 9) |
| Basilisk V3 Pro, HyperSpeed dongle | 0x00AB | 0x1f | classic | 125, 500, 1000 | 30000 | ❓ | — | nobody yet |
| Naga V2 HyperSpeed, receiver | 0x00B4 | 0x1f | classic `00/05` | 125, 500, 1000 | 30000 | — | — | CuriousOctopus (receiver, issue 12) |
| Basilisk Ultimate (wired) | 0x0086 | 0x1f | classic `00/05` | 125, 500, 1000 | 20000 | — | — | nobody yet (not probed) |
| Basilisk Ultimate (wireless receiver) | 0x0088 | 0x1f | classic `00/05` | 125, 500, 1000 | 20000 | — | — | ProGaMEr110521 |
| Any other Razer mouse (vendor 0x1532, 90-byte control report) | — | 0x1f | classic | 125, 500, 1000 | 30000 | — | — | read-only; `freenapse probe` |

"Tracking page" is the Focus Pro lift-off page of `src/sensor.rs`; ❓ means
nobody has checked whether that mouse has it, so the Calibration page is
hidden. `freenapse probe` prints what any of these answers. The owner of an
unverified mouse can let freenapse write to it, at their own risk, with the
"Allow writes to this mouse" switch on the window's Devices page. The opt-in
is per product id: it is stored as `[device] allow_unverified = [0x00aa]` in
that mouse's config file, so any other unverified mouse stays read-only, and
the cable and the dongle of one mouse are allowed separately. The older
`allow_unverified = true` still allows every unverified mouse using the file.

The wired probe and write/read-back report are in [issue #2](https://github.com/MatthewSaintBull/freenapse/issues/2).

**Basilisk V2.** Probed and written on the author's mouse (firmware 1.3). Its
13 buttons are in `BASILISK_V2_BUTTONS`: the seven clicks plus DPI up `0x0b`,
DPI down `0x0c`, wheel tilt left `0x34` and right `0x35`, the sensitivity
clutch `0x0f` and the profile button `0x0e`. The defaults are what an
untouched layer reports (tilts: scroll repeated every 20 ms; clutch: 788 DPI
while held; profile: cycle up). It stores macros onboard (id list `0x06/0x8b`,
up to 92160 bytes) but no macro names, has no battery (so no idle sleep or
low-battery mode, and the tray shows it as wired), rejects rotation and
Dynamic Sensitivity, and keeps its settings in `config-basilisk-v2.toml`.
Lighting: logo LED `0x04` and wheel LED `0x01`, effects `0x0f/0x02`
(off `00`, static `01`, breathing `02`, spectrum `03`), brightness `0x0f/0x04`.

**Basilisk Ultimate.** Listed from my probe through the wireless
receiver (firmware 1.7): classic polling only (the HyperPolling getter answers
NotSupported), a battery with idle sleep and low-battery threshold, angle and
Dynamic Sensitivity getters answer Failure, macro memory (ids up to 100,
360448 bytes), five onboard profiles (one stored, the active-profile get
answers). Its 13 buttons are the Basilisk V2's (`BASILISK_V2_BUTTONS`), with
the same factory defaults the probe read, clutch 788 DPI included. The
receiver's paired list (tid `0xff`, `00/bf`) answers NotSupported, so pairing
stays off. Lighting is not listed: its zones' commands have not been probed.
The wired row (0x0086, from OpenRazer's list) was not probed — I
could not connect the cable — and shares its config, `config-basilisk-ultimate.toml`.
The Mouse Dock that charges this mouse (0x007e) is a separate accessory whose
USB port takes the receiver; it is not a mouse row. I confirmed DPI
stages, polling and button writes on both layers through the receiver, so
that row is verified; onboard macros, profile switching and the Power
settings were not tried.

**Basilisk V3.** Listed from its owner's probe over the cable in
[issue #5](https://github.com/MatthewSaintBull/freenapse/issues/5) (firmware
1.0) and verified by that owner: DPI stages, polling rate and button
assignments on both layers. Onboard macros, profile switching and the wheel
tilts were not tried on that mouse.
Classic polling only, no battery, angle and Dynamic Sensitivity refused,
macro memory (ids up to 100, 92160 bytes), five onboard profiles. Its 13
buttons are in `BASILISK_V3_BUTTONS`: the seven clicks, wheel tilt left
`0x34` and right `0x35` (wheel-left `0x68` / wheel-right `0x69` every 20 ms),
the scroll-mode button `0x6a` (function class `0x12`), the sensitivity clutch
`0x0f` (400 DPI while held) and the profile button `0x0e`. Code `0x60`
is the DPI button: the probe read no function stored there, and with none
the button does nothing, so its default is the stage cycle; `0x0b` and `0x0c` (the Basilisk V2's DPI up and down)
do not exist. The scroll-mode function and the wheel-left / wheel-right
repeats have no config value yet, so they can only be kept as the default.
Lighting (logo, wheel, underglow) is not listed: its commands have not been
probed. It keeps its settings in `config-basilisk-v3.toml`.

**Viper V3 Pro SE.** Listed from its owner's probes in
[issue #8](https://github.com/MatthewSaintBull/freenapse/issues/8) (firmware
1.0), through the HyperSpeed 1000 Hz receiver and over the cable, and
verified by that owner on both: DPI stages, polling rate and button
assignments on both layers, with the same writes accepted either way. Idle
sleep, the low-battery threshold, rotation and Dynamic Sensitivity were not
tried. Both links answer the classic
polling command only (`00/c0` not supported) and the getters for DPI stages,
the sensor, angle, Dynamic Sensitivity, battery, idle sleep and low-battery
mode, and have the common eight buttons with the DPI button at `0x60`. The
35000 DPI maximum is OpenRazer's figure. No macro memory, one onboard
profile. The receiver answers the paired list (`00/bf`, tid ff) but not the
dongle firmware or serial; over the cable it is the other way round. The
sensor reads look like the Viper V3 Pro's, but the tracking writes have not
been tried, so the Calibration page stays hidden. Razer sells a HyperPolling
dongle for it separately; nobody has probed the mouse through that one.

**Basilisk V3 Pro.** Listed from its owner's probes over the cable and
through the Mouse Dock Pro in
[issue #9](https://github.com/MatthewSaintBull/freenapse/issues/9) (firmware
3.0) and verified by that owner on those two links: DPI stages, polling
rate and a button assignment. Onboard macros and profile switching were not
tried. The dock has its
own product id, 0x00A4, and its paired list names the mouse (0x00AB). Over
the cable the classic polling command answers and the HyperPolling one is
not supported; through the dock it is the other way round. Its owner set
4000 Hz through the dock and read it back; 8000 Hz is Razer's specification
for the dock and was not tried. Same 13 buttons
and defaults as the Basilisk V3 (`BASILISK_V3_BUTTONS`), a battery, idle
sleep and low-battery mode, angle and Dynamic Sensitivity refused, macro
memory (ids up to 100, 311296 bytes), five onboard profiles. The dock
answers the paired list `00/bf`, but pairing and the dock's LED were not
tried, so the pairing controls stay hidden. The HyperSpeed dongle row
(0x00AB) has not been probed and stays read-only. Lighting is not listed. The three links share
`config-basilisk-v3-pro.toml`.

**DeathAdder V3 Pro, wired.** Being tested by its owner (issue #2 above).
The 30000 DPI limit follows [Razer's Focus Pro 30K specification](https://mysupport.razer.com/app/answers/detail/a_id/6125/kw/mice).
Angle and Dynamic Sensitivity getters failed on that unit, so those commands
and controls are disabled. Full sensor tracking and wireless 0x00B7 remain
unverified. Both rows require the owner's opt-in (`[device] allow_unverified`) for writes;
re-import preserves the choice. The shipped 8000 Hz in-game setting stays valid
on a wired Viper V3 Pro but fails if a classic-polling mouse switches to it.

**Viper V2 Pro.** Probed by its owner through the bundled receiver in
[issue #6](https://github.com/MatthewSaintBull/freenapse/issues/6) (firmware
2.1) and verified by that owner on the same link: DPI stages, polling rate,
idle sleep, the low-battery threshold and a button assignment. The Hypershift
layer was not tried. The angle and Dynamic Sensitivity getters answer Failure,
so those commands and controls are disabled on both rows. One onboard
profile, no macro memory (macros are played in software). Its six buttons are
in `VIPER_V2_PRO_BUTTONS`: the five clicks and the DPI button. The wheel is
not listed: codes `0x09` and `0x0a` answer with no function stored while the
wheel scrolls, so a `scroll-up` or `scroll-down` line in the config is
ignored on this mouse. The wired row was probed on the cable in
[issue #13](https://github.com/MatthewSaintBull/freenapse/issues/13) and
verified by the same owner there: polling rate, DPI stages and a
normal-layer button assignment write and read back; a Hypershift-layer
write, macros and pairing were not tried.

**Naga V2 HyperSpeed.** Listed from its owner's probe through the receiver
in [issue #12](https://github.com/MatthewSaintBull/freenapse/issues/12)
(firmware 1.0) and verified by that owner on the same link. Classic polling
only (`00/c0` not supported), one onboard profile, no macro memory; the angle
and Dynamic Sensitivity getters answer Failure, so those controls are off.
It runs on a replaceable cell: the level, idle sleep and the low-battery
threshold answer, and the charging read (`07/84`) is not supported, which
the battery read takes as "not charging". The product id and the 30000 DPI
maximum match OpenRazer's device list. Its receiver answers the paired list (`00/bf`, tid ff) but
not the dongle firmware or serial. Its 21 buttons are in
`NAGA_V2_HYPERSPEED_BUTTONS`: the three clicks, the wheel, the two buttons
beside the left click at `0x0b` and `0x0c` (`dpi-up`, `dpi-down`), the wheel
tilts `0x34` and `0x35`, and the twelve keys of the thumb grid at `0x40` to
`0x4b` (`side-1` to `side-12`). There is no back or forward button (`0x04`,
`0x05`) and no `0x60`. Those 21 are the 21 programmable controls Razer's
product page lists. The probed mouse had been customised, so the defaults in
the table are not read from it: DPI stage up and down is what Razer's page
calls the two buttons, the keys 1 to 9, 0, - and = on the grid are as its
owner remembers them, and scroll left and right on the tilts is still
assumed. Its owner confirmed the order of the grid (`side-1` at `0x40`), the
left tilt at `0x34` and the right at `0x35`, `0x0b` as the front one of the
two buttons on the outer edge of the left click, and the AA cell; two grid
keys assigned with the test build held, and so did the polling rate (1000
and 125 Hz), a stage's DPI and the active stage, all still there after the
receiver was unplugged and plugged back in. Codes `0x06`, `0x0d`, `0x14`, `0x15`, `0x27`,
`0x58`, `0x59`, `0x71` and `0x72` also answered with a function, but match
no button the mouse has, and are not listed. It keeps its settings in
`config-naga-v2-hyperspeed.toml`.

**Viper 8KHz.** Wired only, probed and verified by its owner on the cable in
[issue #14](https://github.com/MatthewSaintBull/freenapse/issues/14) (firmware
1.0): polling, DPI, DPI stages and a button assignment written and read back.
It has no battery at all — `battery_level`, `charging`, `idle sleep` and the
low-battery threshold all answer `NotSupported` — so the row carries
`battery: false` and `status`/`apply` skip those three. HyperPolling only
(the classic command answers unsupported), six rates up to 8000 Hz, two
onboard profiles, macro storage with 23808 of 131072 bytes free, and no
sensor page: angle and Dynamic Sensitivity are refused. Its ten buttons are
in `VIPER_8K_BUTTONS`: the five clicks, the wheel, the DPI button `0x60` and
the two right-flank buttons `0x06` and `0x07`. Those two answer get and set
over the cable and ship as back and forward, the same two functions as `0x04`
and `0x05`; "default" plus `apply` (or picking the default binding in the
window) puts those back/forward bindings back, which is also how a volume
binding from [issue #15](https://github.com/MatthewSaintBull/freenapse/issues/15)
is undone — those media keys were the owner's own remap, not the factory
state.

**Pro Click V2 Vertical.** Verified by its owner through the HyperSpeed
dongle in [issue #4](https://github.com/MatthewSaintBull/freenapse/issues/4):
import, apply, status, DPI, idle sleep and the low-battery threshold written
and read back (firmware 1.0). Classic polling only (HyperPolling answers
unsupported), one onboard profile, no macro memory (the tray plays macros),
angle and Dynamic Sensitivity refused. The probe found the eight buttons of
the common layout, the DPI button `0x60` (on top of this mouse) included. It
keeps its settings in
`config-pro-click-v2-vertical.toml`, over the dongle and over the cable
(product id 0x00C7 per OpenRazer, listed unverified until a probe over the
cable confirms it). With the dongle still plugged in while the mouse is on
its cable, the dongle's interface answers every mouse command with a
timeout; freenapse opens the listed interface whose mouse answers, so the
cable wins in that case.

## Feature map

Legend: ✅ replicated, 🟡 partially / different approach, ❌ not replicated.
Status at a glance and the release roadmap: [ROADMAP.md](ROADMAP.md).

### Performance (Synapse "Performance" tab)

| Synapse feature | Where it lives | freenapse | Command |
|---|---|---|---|
| Sensitivity stages (up to 5), active stage | onboard | ✅ verified read. The stage picked with the DPI button is kept: apply writes `dpi.active` only with a changed stage list, and the Performance page re-reads the stage every 2 s while the mouse is in use (the mouse sends no notification) | `0x04/0x06` set stages, `0x04/0x86` get (VARSTORE, 7 bytes per stage) |
| Live DPI X/Y, from 100 up to the mouse's maximum (20000..45000, see the table above) in 1 DPI steps | onboard | ✅ | `0x04/0x05` / `0x04/0x85` |
| Independent X/Y sensitivity | onboard | ✅ CLI `dpi x y`, config `dpi.y_stages`, window toggle | same |
| Polling rate 125..8000 Hz | onboard | ✅ verified read (1000 Hz) | `0x00/0x40` set (sent twice, arg 0x00 then 0x01), `0x00/0xC0` get. Codes 8000=0x01 4000=0x02 2000=0x04 1000=0x08 500=0x10 250=0x20 125=0x40 |
| In-game polling rate (boost while a game runs) | software | ✅ tray app switches while a game with a profile owns the foreground window; the game list is filled from the launchers (see below) | config `polling.game_rate`, `[[games]]` |
| Dynamic Sensitivity (acceleration curve) | onboard | ✅ verified: state and mode read back, a custom curve written in 32 packets reads back exactly | `0x0b/0x10` state `[1, on]`, `0x0b/0x11` mode `[1, 0..3]`, `0x0b/0x13` curve `[1, mode, 250, offset, count, 8 x f32 LE]`; Synapse's order: state, then mode, then the curve (15 ms between packets). Presets Classic 0 / Natural 1 / Jump 2 are in the firmware; Custom 3 takes 250 multipliers indexed by speed 1..250, computed from control points with Synapse's monotone cubic spline (`src/accel.rs`) |
| Rotation (angle tune) | onboard | ✅ verified read (`[01, 00, f6]` = off, -10°) | `0x0b/0x14` `[1, enabled, degrees as i8]`, get `0x0b/0x94 [1]` |
| Sensitivity Matcher (match another mouse's DPI) | software only | ❌ (set the DPI you want) | |

### Calibration (Synapse "Calibration" tab)

| Synapse feature | freenapse | Command |
|---|---|---|
| Smart Tracking, symmetric 1/2/3 mm | ✅ on mice with the tracking page | `0x0b/0x03` state `[0, 4, 0]`, then `0x0b/0x0b` lift setting `[0, 4, mode=1, height=mm-1]` |
| Asymmetric Cut-off (lift-off 2..26, landing 1..25, Synapse default 13 / 12) | ✅ every step answers Success; the same sequence Synapse 4 sends for this mouse | state `[0, 4, 1]`, lift `[0, 4, mode=4, 0]`, then `0x0b/0x05` config `[0, 4, lift-off - 1, landing - 1]` |
| Razer mouse-mat presets, custom surface calibration, mini calibration | 🚫 not offered by Synapse 4 for the Viper V3 Pro. The commands it uses for other mice (`0x0b/0x09` control, `0x0c`/`0x0d` tables) answer status 0x03 on firmware 1.11, wired, wireless, in driver mode and with the left button held | |

All sensor commands start with class id 0 and PixArt sensor id 4 (`CALIBRATION_SENSOR_ID.Avago_Proximity_sensor` in Synapse).

### Power (Synapse "Power" tab)

| Synapse feature | freenapse | Command |
|---|---|---|
| Battery level, charging state | ✅ verified (37% matched Synapse) | `0x07/0x80` → byte 1 on a 0..255 scale; `0x07/0x84` → byte 1 |
| Idle sleep timer ("powerSavingValue", minutes in the UI) | ✅ seconds 60..900 | `0x07/0x03` big-endian seconds, get `0x07/0x83` |
| Low power mode threshold ("When wireless, enter Low Power Mode if the battery level is below (%)") | ✅ 5..100 %; like Synapse the control is greyed out above 1000 Hz because the firmware ignores it there | `0x07/0x01` byte on 0..255 scale, get `0x07/0x81`; current state `0x07/0x95` |
| Battery notifications on the desktop | ✅ tray balloon at `tray.notify_percent` | |
| Wireless dongle LED (`indicatorLedStatus`) | ✅ | `0x07/0x10` to transaction id 0xff (the dongle), get `0x07/0x90` |

### Customize (Synapse "Customize" tab)

| Synapse feature | freenapse | Command |
|---|---|---|
| Button remapping, every button of the mouse's layout (8 on the common one, 13 on the Basilisk V2) x 2 layers (normal / Hypershift) | ✅ onboard profile 1, verified read | `0x02/0x0c` `[profile, button, hypershift, category, len, data[5]]`, get `0x02/0x8c` |
| Mouse functions, keyboard keys + modifiers, media keys, DPI stage/cycle, Hypershift | ✅ | categories 0x01, 0x02, 0x0a, 0x06, 0x0c |
| Double-click, turbo, sleep/power/wake keys | ✅ verified read-back; config `double-click`, `turbo:<button>:<per second>`, `turbo-key:<combo>:<per second>`, `system:sleep|power|wake` | 0x0b `[01]`; 0x0e `[button, delayHi, delayLo]` with delay = 1000 / rate ms; 0x0d `[mods, key, delayHi, delayLo]`; 0x09 `[0x82 sleep, 0x81 power, 0x83 wake]` |
| Profile switch button | 🟡 `profile-next`, `profile-prev`, `profile-cycle-up`, `profile-cycle-down` can be bound and are decoded by `buttons` (0x07: 1 next, 2 previous, 3 + id, 4/5 cycle); they do nothing on a mouse that holds one profile | 0x07 |
| Macros | ✅ recorded in the window or written as steps in `[[macros]]`; bound with `macro:<id>[:<n>]`, `macro-held:<id>`, `macro-toggle:<id>`, `macro-seq:<id>`. A mouse with macro memory (Basilisk V2) gets them stored onboard. The Viper V3 Pro and the Pro Click V2 Vertical have none: every class 0x06 command answers 0x05 (not supported) and Synapse's device spec for the Viper says `OBMSpecs.supportedFeature.macros: false`, so Synapse plays its macros in software. freenapse does the same for such a mouse: each distinct binding gets a key F13..F24 (HID 0x68..0x73) in the mouse and the tray app's `WH_KEYBOARD_LL` hook swallows it and plays the events with `SendInput` | software on a mouse without macro memory; with it: class 0x06 (see below) and button categories 0x03 `[idHi, idLo, times]`, 0x04 held, 0x05 toggle, 0x0f sequence `[idHi, idLo]` |
| Software-side bindings (launch program, type text, Windows shortcuts) | ✅ the Program and Text functions of the Customize page make a one-step macro (`launch:<path or URL>`, `text:<text>`) and bind it; the tray app plays it like any software macro (ShellExecute, or Unicode key events so any layout and any character work). Such a macro is never stored in the mouse, even on mice with macro memory. Windows shortcuts are plain onboard keys: `key:win+d` | software only (F13..F24 slot key in the mouse) |
| Scroll settings (smart reel, scroll acceleration) | ❌ not implemented; no verified mouse has them | |

### Profiles, lighting, other

| Synapse feature | freenapse |
|---|---|
| Onboard profiles 1..5, profile selection | ✅ `profile.active`, `freenapse profile <n>`, gear page: creates the slot (`0x05/0x02`) when missing and activates it (`0x05/0x04`), then every button / acceleration command carries that id. The Viper V3 Pro reports 1 existing profile and a maximum of 1 (`0x05/0x80`, `0x05/0x8a`; list `0x05/0x81` = `[1, 1]`) and answers Failure to create, activate and get-active, so it accepts profile 1 only |
| Cloud profiles | ❌ one config file |
| Per-game automatic profile switching | ✅ `[[games]]`: DPI stage, polling rate and a button layout per game, written by the tray app while that game owns the foreground window and reverted when it ends (software-side, like Synapse). A game is matched by its install folder (`dir`: any program started from inside it) or by its program name (`exe`) |
| Game library | ✅ local scan, no account: Steam (`libraryfolders.vdf` + `appmanifest_*.acf`), Epic Games (`ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item`, games only, no DLC), GOG Galaxy (`HKLM\SOFTWARE\WOW6432Node\GOG.com\Games`), EA app / Battle.net / Riot / Ubisoft Connect / Rockstar (their uninstall entries, by publisher, launchers excluded), Xbox app (`X:\XboxGames\*\Content\MicrosoftGame.config` on fixed drives); one entry per install folder, shown as cover tiles (Steam `appcache\librarycache` art, Xbox `MicrosoftGame.config` logos, otherwise the program's icon). Other programs: "Add a program..." file dialog. `src/library.rs`, `src/ui/art.rs`, `freenapse games` |
| Chroma lighting | ✅ on mice with LEDs (Basilisk V2: logo and wheel): off, static, breathing (one colour or random) and spectrum per zone, one brightness, stored in the mouse. `[lighting]`, `freenapse lighting`, Performance page. Wave, reactive and per-key frames are not written. A mouse without LEDs gets no lighting section |
| Firmware update | ❌ use Razer's updater once if needed |
| Firmware version, serial number (mouse and dongle) | ✅ verified: dongle fw 1.11, serials |
| Dongle pairing / unpairing | ✅ gear page and `freenapse pair / pair-cancel / unpair --yes / pair-status`, with Synapse's bytes: pairing mode `0x00/0x41` `[1 start / 4 cancel, pidHi, pidLo]`, unpair `0x00/0x42` `[pidHi, pidLo]`, scan `0x00/0x46` `[mode]`, auto-pairing `0x00/0x55` set / `0xd5` get, paired list `0x00/0xbf` `[count, (state, pidHi, pidLo)...]`, all addressed to the dongle |
| Bluetooth | ❌ not implemented: freenapse talks to the cable or the 2.4 GHz dongle |
| Razer account, telemetry, Razer Central | ❌ by design (the game library is read locally from the launchers instead) |

## Protocol reference

90-byte feature report on HID interface 0 (`mi_00`, usage page 1 usage 2). On
Windows the buffer is 91 bytes: report id 0 + report.

```
offset  0  status            request: 0x00. response: 01 busy, 02 ok, 03 failure, 04 timeout, 05 not supported
        1  transaction id    0x1f = mouse (via dongle), 0xff = dongle itself
        2  remaining packets (u16 BE, 0)
        4  protocol type     0
        5  data size         number of argument bytes
        6  command class
        7  command id        bit 7 = read
        8  arguments[80]
       88  crc               XOR of bytes 2..87
       89  reserved
```

Timing, as measured here:

* Wait ≥150 ms between `HidD_SetFeature` and `HidD_GetFeature`. Reading earlier returns status 0x04 and the exchange is lost (OpenRazer waits 60 ms on Linux; through this dongle on Windows that was not enough).
* The wireless mouse stops answering when it has been idle for a while (status 0x04 from the dongle), even though Synapse keeps showing it as connected. In one session it went silent within seconds of the last input, in another it kept answering for 30 s of idle. Synapse gets its updates from hardware-event input reports (report id 5 on the vendor collection) instead of polling. freenapse treats 0x04 as "asleep", keeps the last known values, and retries writes when `GetLastInputInfo` shows fresh input.
* The parameter getters `0x0b/0x8c`, `0x0b/0x8d` and `0x0b/0x86` answered status 0x03 (failure) on this firmware (1.11); the setters are what Synapse uses. The sensor config getter `0x0b/0x85` answered but with a payload that matched no table while a mat preset was active, so `freenapse import` falls back to `tracking = "keep"` rather than guessing.
* Synapse and freenapse can share the dongle; each response is matched against its request (class, id, transaction id) and resent if another client's reply shows up.

Command table (class / id / size / argument bytes):

| Purpose | Get | Set | Args |
|---|---|---|---|
| Firmware version | `00/81/02` | | → major, minor |
| Serial | `00/82/16` | | → ASCII |
| Device mode | `00/84/02` | `00/04/02` | mode (0 normal, 3 driver), 0 |
| Polling (HyperPolling) | `00/C0/01` | `00/40/02` | arg, code (see above) |
| Polling (wired legacy) | `00/85/01` | `00/05/01` | 1=1000 2=500 8=125 |
| DPI X/Y | `04/85/07` | `04/05/07` | varstore, xH, xL, yH, yL, 0, 0 |
| DPI stages | `04/86/26` | `04/06/26` | varstore, active, count, then per stage: idx, xH, xL, yH, yL, 0, 0 |
| Battery | `07/80/02` | | → [_, level] |
| Charging | `07/84/02` | | → [_, charging] |
| Idle sleep | `07/83/02` | `07/03/02` | seconds BE |
| Low battery | `07/81/01` | `07/01/01` | level 0..255 |
| Dongle LED | `07/90/01` (tid ff) | `07/10/01` (tid ff) | 1..3 |
| Button | `02/8c/0a` | `02/0c/0a` | profile, button, hypershift, category, len, data[5] |
| Sensor state | `0b/83/03` | `0b/03/03` | 0, 4, state |
| Lift setting | `0b/8b/04` | `0b/0b/04` | 0, 4, mode, height |
| Sensor config | `0b/85/0b` | `0b/05/0b` | 0, 4, bytes (asymmetric cut-off: lift-off - 1, landing - 1); the getter does not return the levels |
| Angle tune (rotation) | `0b/94/03` | `0b/14/03` | 1, enabled, degrees |
| Acceleration state | `0b/90/02` | `0b/10/02` | profile (1), on |
| Acceleration mode | `0b/91/02` | `0b/11/02` | profile, mode (0 classic 1 natural 2 jump 3 custom) |
| Acceleration curve setting | `0b/92/03` | `0b/12/03` | profile, mode, input offset (unused by Synapse's task runner) |
| Acceleration curve data | `0b/93/25` | `0b/13/25` | profile, mode (3), total points (250), point offset, point count (<= 8), 8 x f32 little-endian |
| Profile count / max / list | `05/80/01`, `05/8a/01`, `05/81/50` | | → count; → max; → [count, ids...] |
| Active profile / create / delete | `05/84/01` | `05/04/01`, `05/02/01`, `05/03/01` | id (all four answer Failure on the Viper V3 Pro, which holds one profile) |
| Macro storage info | `06/8e/0e` | | → maxId u16, total u32, available u32, recyclable u32 (bytes) |
| Macro count / id list | `06/80/02`, `06/81/50` | | → count u16; → [offset u16, count u16, id u16...] |
| Macro allocate / delete | | `06/08/06`, `06/03/02` | id u16, size u32; id u16 |
| Macro name structure | `06/84/50` | `06/04/<6+n>` | id u16, offset u16, total u16 (250), bytes (64 per packet): GUID[16], item count u32 LE, name[100], 0[16], timestamp[16], hash[32], 0[66] |
| Macro data | `06/89/50`, size `06/88/06` | `06/09/<7+n>` | id u16, offset u32, count, bytes (72 per packet) |
| Dongle pairing mode | | `00/41/03` (tid ff) | 1 start / 4 cancel, pid u16. Verified: start answers `[01, 00c1]`, cancel `[04, 00c1]`, the mouse stays paired |
| Dongle unpair / scan | | `00/42/02`, `00/46/01` (tid ff) | pid u16; scan mode |
| Dongle auto-pairing / paired list | `00/d5/01`, `00/bf/50` (tid ff) | `00/55/01` | on; → [count, (state, pid u16)...]. Verified on the HyperPolling dongle: `[02, 00 00c1, 00 ffff]` = the Viper V3 Pro (state 0 while asleep, 1 when connected) and an empty slot. The auto-pairing getter is not answered by this dongle (timeout) and the mouse says not supported, so the toggle stays hidden |
| Dongle primary device | `00/c5/03` (tid ff) | | → [count, pid u16]; verified `[01, 00c1]` |

Macro event bytes (Synapse's onboard macro format): `01 usage` key down, `02
usage` key up, `08 mask` mouse buttons held (bit 0 left .. bit 4 forward), `0a
01` wheel up / `0a ff` wheel down, `11 ms` / `12 ms(u16)` / `13 ms(u24)` / `14
ms(u32)` delay, `15 dx(i16) dy(i16)` cursor move. A macro needs
`ceil((len + 256) / 256) * 256` bytes of macro memory.

Button codes: left 01, right 02, middle 03, back 04, forward 05, scroll up 09,
scroll down 0a. Function categories: 00 disabled, 01 mouse button, 02 key
(modifier bitmask, HID usage), 0a consumer usage (BE), 06 DPI (01 up, 02 down,
03 + stage), 07 profile (01 next, 02 previous, 03 + id, 04/05 cycle), 0c
Hypershift, 0b double click (`[01]`), 0e turbo button (button, interval ms BE),
0d turbo key (modifiers, usage, interval ms BE), 09 system key (81 power, 82
sleep, 83 wake). Synapse computes the turbo interval as 1000 / presses per
second.

