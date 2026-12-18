# Changelog

## Unreleased

- The Razer Basilisk Ultimate is in the device table, from my probe
  through the wireless receiver (firmware 1.7): product ids 0x0086 (wired, not
  probed yet) and 0x0088 (receiver), classic polling, 20000 DPI, a battery,
  the Basilisk V2's 13 buttons with the same factory defaults, macro memory
  and five onboard profiles, in `config-basilisk-ultimate.toml`. I confirmed
  DPI stages, polling and button writes on both layers through the receiver,
  so that row is verified; the wired row stays read-only. Its lighting is
  not listed yet.

## 0.5.6 (2026-12-18)

- The Razer Naga V2 HyperSpeed is supported and verified through its
  receiver: product id 0x00B4, from the probe its owner posted (issue 12).
  Classic polling (125, 500, 1000 Hz), 30000 DPI, no macro memory, one
  onboard profile, no angle or Dynamic Sensitivity controls, and its settings
  in `config-naga-v2-hyperspeed.toml`. Its owner confirmed button
  assignments, the polling rate, a stage's DPI and the active stage, all kept
  after the receiver was unplugged, so freenapse writes to it without the
  "Allow writes to this mouse" switch.
- Its 21 buttons can be assigned: the three clicks, the wheel and its tilts,
  the two buttons beside the left click (`dpi-up`, `dpi-down`) and the twelve
  keys of the thumb grid, `side-1` to `side-12` in the config. The Customize
  page draws the grid beside the mouse, the two DPI buttons on the outer edge
  of the left click, and leaves out Back and Forward, which this mouse does
  not have. Its owner confirmed the order of the grid and the two tilts.
- A button function freenapse has no name for is no longer lost. Reading a
  mouse for the first time left such a function out of the config, so the
  next apply wrote the button's default over it: on the Naga above, the
  keypad's Enter on a grid key became the key 4. It is now kept by its bytes
  (`"raw:02020058000000"`) and written back unchanged.
- The keypad has key names: `kp-0` to `kp-9`, `kp-enter`, `kp-plus`,
  `kp-minus`, `kp-multiply`, `kp-divide` and `kp-dot`, and `menu` is the
  context-menu key.
- The battery level of a mouse on a replaceable cell is shown: the charging
  read such a mouse does not support no longer fails the whole battery read.

## 0.5.5 (2026-12-07)

- The Razer Viper 8KHz (product id 0x0091) is verified over its cable: its
  owner confirmed the polling rate, DPI, DPI stages and a button assignment
  (issue 14), so freenapse writes to it without the "Allow writes to this
  mouse" switch.
- The Viper 8KHz row gets what the probe showed: no battery, so `status` and
  `apply` leave out the battery level, idle sleep and the low-battery
  threshold, and no angle or Dynamic Sensitivity controls.
- The two buttons on the right flank of the Viper 8KHz can be assigned, as
  `right-front` and `right-rear` in the config, and are on the drawing in the
  Customize page opposite the left side buttons. They ship as back and
  forward; "default" puts that back (issue 15).
- The Razer Viper V2 Pro is verified over its cable too (product id 0x00A5):
  its owner confirmed the polling rate, DPI stages and a normal-layer button
  assignment there (issue 13). A Hypershift-layer write, macros and pairing
  were not tried.

## 0.5.4 (2026-11-25)

- The Razer Viper V2 Pro is verified through its bundled receiver (product
  id 0x00A6): its owner confirmed DPI stages, the polling rate, idle sleep,
  the low-battery threshold and a button assignment (issue 6), so freenapse
  writes to it without the "Allow writes to this mouse" switch. Over the
  cable (0x00A5) it stays read-only.
- `freenapse apply` no longer stops with "device returned status Failure" on
  the Viper V2 Pro: the mouse has no sensor rotation and no Dynamic
  Sensitivity, and its rows said it had both. Those two settings are now
  left out for it, and their controls are hidden.
- The wheel of the Viper V2 Pro is no longer listed as two buttons. The
  mouse reports no function for scroll up and scroll down, so `import` wrote
  them as "disabled" while the wheel kept scrolling.
- On any unverified mouse opened up for testing, a refused Dynamic
  Sensitivity read no longer aborts the apply: that setting is skipped and
  the rest of the config is written.

## 0.5.3 (2026-11-18)

- The Razer Basilisk V3 Pro is verified over its cable (product id 0x00AA)
  and through the Mouse Dock Pro (0x00A4): its owner confirmed DPI stages,
  the polling rate and a button assignment on both (issue 9), so freenapse
  writes to it without the "Allow writes to this mouse" switch. Through the
  dock 4000 Hz was set and read back; 8000 Hz, onboard macros and profile
  switching were not tried. Through the HyperSpeed dongle (0x00AB) it stays
  read-only.
- The Mouse Dock Pro is in the device table, from that owner's probes: the
  HyperPolling command up to 8000 Hz instead of the classic one. The mouse
  was opened as an unlisted one through it before.
- The Basilisk V3 Pro rows (cable 0x00AA, HyperSpeed dongle 0x00AB, dock)
  get what the probes showed: the Basilisk V3's 13 buttons with the
  scroll-mode button and the wheel tilts, no angle or Dynamic Sensitivity
  controls, and one config file, `config-basilisk-v3-pro.toml`. Settings for
  this mouse kept in `config.toml` are not carried over. `apply` over the
  cable no longer ends with "device returned status Failure".

## 0.5.2 (2026-11-17)

- The Razer Viper V3 Pro SE is in the device table, from the probes its
  owner posted (issue 8): product id 0x00DF through its HyperSpeed 1000 Hz
  receiver and 0x00DE over the cable. Classic polling (125, 500, 1000 Hz),
  35000 DPI, the common eight buttons, no macro memory.
- It is verified on both connections: its owner confirmed DPI stages, the
  polling rate and button assignments on the normal and the Hypershift
  layer, through the receiver and over the cable, so freenapse writes to it
  without the "Allow writes to this mouse" switch. Idle sleep, the
  low-battery threshold, rotation and Dynamic Sensitivity were not tried on
  that mouse, and the Calibration page is hidden until the tracking writes
  have been tried.

## 0.5.1 (2026-11-16)

- The Razer Basilisk V3 (product id 0x0099) is verified: its owner confirmed
  DPI stages, the polling rate and button assignments on the normal and the
  Hypershift layer (issue 5), so freenapse writes to it without the "Allow
  writes to this mouse" switch. Onboard macros, profile switching and the
  wheel tilts were not tried on that mouse; its lighting is still not listed.
- The DPI button of the Basilisk V3 cycles the stages by default. The row
  had "no function" as its default, taken from the probe, so the button did
  nothing after an apply while the window said "DPI cycle (default)".
- The Customize page names a button's default after the connected mouse. The
  Basilisk V3's scroll-mode button read "Left click (default) (default)"; it
  now reads "Scroll mode (default)", and its wheel tilts "Scroll left" and
  "Scroll right" instead of another mouse's defaults.

## 0.5.0 (2026-11-12)

- An unverified mouse can be opened up for testing from the window. The
  Devices page has an "Allow writes to this mouse" switch for the connected
  mouse when it is not verified; it asks for confirmation in a dialog first, and the device
  card then says "Testing" (or "Read-only" while it is off).
- What happened to a change is said in a banner in its own block under the
  page, with a close button, instead of one small line in the footer: green with "Saved to the
  mouse", red with "Not saved to the mouse" and the reason under it (an
  unverified mouse names the switch that allows writes), amber while the
  mouse is asleep or away. A failure stays up for 14 s.
- The tray no longer tries to apply the config to a read-only mouse. It
  used to read every setting, get refused at the first write and try again
  every 5 s, which kept the mouse busy for about a second each time and made
  the window's own exchanges wait.
- That opt-in is per product id. `[device] allow_unverified` takes a list,
  e.g. `allow_unverified = [0x0099]`, so allowing one mouse no longer allows
  every other unverified mouse that shares the config file; the cable and
  the dongle of one mouse are allowed separately. `true` keeps working as
  before. The tray and the window pick the change up without a restart.
  Versions before 0.5.0 cannot read the list: going back to one means
  setting the line to `true` or `false` again.

- The Razer Basilisk V3 (product id 0x0099) is in the device table, from the
  probe its owner posted (issue 5): classic polling, 26000 DPI, no battery,
  onboard macros, and its own 13-button layout with the scroll-mode button
  (code 0x6a) and the DPI button behind the wheel, the wheel tilts, the
  clutch and the profile button. It keeps its settings in
  `config-basilisk-v3.toml` and stays read-only until its owner confirms
  writes with `allow_unverified`. Its lighting is not listed yet.

## 0.4.4 (2026-11-11)

- freenapse presents itself as what it is, a Synapse replacement for Razer
  mice with a device table, not a tool for one model: the README opens with
  the list of mice and their status, the help text, the config file's
  comments, the bug report form and the settings window's notes speak of
  "the mouse" and name a model only where a fact belongs to that model.
- Before a mouse is open, the config file is checked against the widest
  ranges of the device table instead of the Viper V3 Pro's, so a stage or a
  clutch above 35000 DPI (the DeathAdder V4 Pro goes to 45000) is no longer
  refused at load; the open mouse's own limits apply as before.
- With no mouse opened yet, the window's device card says "No mouse yet" and
  the gear page "none opened yet" instead of naming a Viper V3 Pro.
- The About section links the supported-mice table at freenapse.app/devices
  instead of listing the verified mice, and no longer compares Synapse's
  footprint on the development PC. The licence line, the LICENSE file and
  the package metadata name the author as MatthewSaintbull.
- The addresses in the settings window are links: the website, the
  supported-mice table and the source code in About, and the online list
  and the "New mouse" issue form on the Devices page, open in the browser
  with a click.

## 0.4.3 (2026-11-09)

- The Razer Pro Click V2 Vertical through its HyperSpeed dongle (product id
  0x00C8) is verified: its owner confirmed import, apply, status, DPI, idle
  sleep and the low-battery threshold with `allow_unverified` (issue 4), so
  freenapse now writes to it without the flag. Like the Basilisk V2 it keeps
  its settings in its own file, `config-pro-click-v2-vertical.toml`, made from
  the mouse's own settings the first time.
- The DPI button is in Customize. Both the Viper V3 Pro (underneath) and the
  Pro Click V2 Vertical (on top) have it at button code 0x60, cycling the DPI
  stages out of the box; freenapse did not list it, so it could not be read or
  remapped. The common layout has eight buttons now, the probe names the code,
  and the function it ships with is `dpi-cycle` ("Cycle stages" in the DPI
  category), which can be put on any button. A mouse that answers "no such
  button" for a code of its row's layout is skipped on apply instead of
  failing, unless the config binds that button.
- The stage picked with the DPI button is kept and shown. The mouse does
  not announce the change, and the window only showed the config's `active`
  stage; worse, every apply (tray start, config reload, pending changes)
  put the config's stage back, and a game profile going away did the same.
  Now apply writes `active` only together with a changed stage list, a game
  profile restores the stage the mouse was on before it, and the window
  reads the active stage when the mouse answers and, on the Performance
  page, every 2 s while the mouse is in use (awake, so no battery cost;
  nothing is asked of a sleeping mouse). The tray menu already read it.
- The Pro Click V2 Vertical over its cable (product id 0x00C7, from
  OpenRazer) is listed, unverified, with the same config file as the dongle
  row, so a probe over the cable can confirm it.
- With several listed Razer interfaces present, freenapse opens the one
  whose mouse answers. A HyperSpeed dongle left in while its mouse runs on
  the cable (or is switched off) answers every mouse command with a timeout,
  and freenapse used to pick it when it came first, so every command, and
  the probe, hung for about a second per exchange (issue 4). A single
  interface is opened as before, without the extra read. Checked on a Viper
  V3 Pro with its cable and dongle both plugged in: the dongle times out,
  the cable answers and is the one used. The settings window drops its
  handle after a timeout as well, so it moves to the cable (or back to the
  dongle) on its next read instead of showing the mouse asleep, and once
  the mouse is gone it looks for it every 3 s while you are at the PC
  instead of at the next 30 s battery read. The
  sidebar's battery label ("56% charging") no longer runs under the bar:
  the label takes the width it needs and the bar the rest.
- The winget manifests under `packaging/` are gone: the package was never
  submitted, so installing it with winget never worked.
  Scoop stays the one alternative to the download.
- `freenapse probe` prints each line as the answer arrives instead of
  everything at the end, lists the other Razer control interfaces present
  (by product id), and stops after the firmware reads when no transaction
  id answers, instead of timing out through some 160 more exchanges.

## 0.4.2 (2026-11-07)

- Fix: started at login, the tray app could run without its icon. Right
  after sign-in the taskbar often refuses new icons, and the tray never
  tried again: it lived in a message-only window, which does not receive
  the TaskbarCreated broadcast. The window is now a hidden top-level one,
  and a refused icon is retried every two seconds until the taskbar takes
  it. The icon also comes back after Explorer restarts.
- Fix: "Start at login" stopped working once freenapse.exe was moved or
  replaced by a download with another name (`freenapse (1).exe`): the
  entry still named the old file, so Windows skipped it at login and Task
  Manager no longer listed it. The choice is now stored on its own
  (`HKCU\Software\freenapse`, `StartAtLogin`), and the tray app points the
  entry at the copy that is running, at start, on every refresh and at
  sign-out. It also puts back an entry another program deleted, and says so
  in a notification. The toggle shows off when the entry names a file that
  is gone.

  If start at login already stopped working for you, open freenapse once
  after updating (the tray app does the repair), and it starts at login
  again from then on.

## 0.4.1 (2026-11-05)

- Devices page in the settings window: every mouse of the device table,
  grouped into verified, being tested and read-only, with product ids, DPI
  ceiling, polling rates and the connected mouse marked.
- The About section names the verified mice and links the website, source
  and license; the Roadmap no longer says only the Viper V3 Pro is
  recognised and lists Chroma lighting as partial.

## 0.4.0 (2026-11-05)

- Razer Basilisk V2 (product id 0x0085), verified on the author's mouse:
  DPI stages up to 20000, polling, onboard macros and all 13 buttons. That is
  the Viper's seven plus DPI up and down, the two wheel tilts, the
  sensitivity clutch and the profile button, each with its factory default.
  The Customize page lists and draws the buttons the connected mouse has.
- Lighting for mice with LEDs: off, static, breathing (one colour or random)
  or spectrum per zone, and one brightness, stored in the mouse. The Basilisk
  V2 has a logo and a wheel zone. New `[lighting]` config table,
  `freenapse lighting` command and a Lighting section on the Performance page.
  A config without the table leaves the lights alone.
- New button functions: `clutch:<dpi>` (sensitivity clutch) and
  `profile-next`, `profile-prev`, `profile-cycle-up`, `profile-cycle-down`.
- Each verified mouse can keep its own config file. The Basilisk V2 uses
  `config-basilisk-v2.toml`, made from its own settings the first time, and
  the Viper keeps `config.toml`. The tray switches files when another mouse
  connects, so one mouse's settings are never written to the other.
- Mice without a battery: status, apply, the tray and the window skip battery,
  idle sleep and low battery, show "wired", and hide the Power page when
  there is no dongle either.
- Fix: the macro id list is read with `0x06/0x8b`. The old `0x06/0x81`
  answered zeros on a mouse with macro memory, so import missed the stored
  macros and dropped every button bound to one.

## 0.3.1 (2026-11-05)

- `freenapse probe` scans every button code (0x01 to 0x7f) and prints what
  each button that answers does now, so a mouse with more buttons than the
  Viper shows its layout in one paste. On the Viper V3 Pro it finds the DPI
  button under the mouse at 0x60. The probe now takes about half a minute and
  says so when it starts.
- The Razer Pro Click V2 Vertical through its HyperSpeed dongle (product id
  0x00C8) is in the device table, from the probe its owner posted: classic
  polling, 30000 DPI, no Dynamic Sensitivity or rotation. It is read-only
  until its owner confirms writes with `allow_unverified`.
- CONTRIBUTING.md asks owners to quit Synapse completely before testing
  writes, since it puts its own profile back.

## 0.3.0 (2026-10-31)

- Program and Text buttons: a button starts a program (or opens a file or URL)
  or types a text with any characters in any layout. They are one-step macros
  (`launch:`, `text:`) that the tray app plays like the other software macros;
  the Customize page's Program and Text functions create them. Windows
  shortcuts need nothing new: `key:win+d` is an onboard key.
- The tray reconnects as soon as the dongle is plugged in or the PC resumes
  from sleep (device and power notifications) instead of at the next poll.
- The tray watches the config file and writes it to the mouse when it is edited
  by hand; no `freenapse apply` needed.
- Update notice: once a day the tray asks GitHub for the latest release and,
  when it is newer, says so once and adds "Update to freenapse x.y.z..." to
  its menu. One GET to api.github.com, nothing about you in it;
  `[tray] check_updates = false` turns it off.
- Packaging: a Scoop manifest in `packaging/`, a way around the SmartScreen
  prompt an unsigned download gets. (winget manifests were drafted here too
  but never submitted; they were removed in 0.4.3.)
- CI runs rustfmt and clippy (`-D warnings`); `tests/golden.rs` freezes the
  exact bytes of every command builder.
- Experimental support for the wired DeathAdder V3 Pro (product id 0x00B6),
  contributed by kyvg after probing the mouse: its 30000 DPI limit, and the
  Dynamic Sensitivity and rotation commands it rejects are skipped and hidden.
  It stays behind the `allow_unverified` gate.
- The settings window tells a sleeping mouse (kept pending, applied on wake)
  from a mouse that rejected a write (reported, not retried). Re-importing the
  config keeps the owner's `allow_unverified` choice.

## 0.2.0 (2026-10-30)

- A device table (`src/device.rs`, `DeviceSpec`) drives what freenapse does per
  product id: transaction id, polling command, polling rates, DPI maximum,
  sensor tracking page, dongle pairing. The Viper V3 Pro rows carry exactly the
  previous behaviour; the other rows take their facts from OpenRazer's device
  list and are unverified.
- Any Razer mouse with the 90-byte control report now opens. One that is not in
  the table, or is there unverified, is read-only: `status` and `probe` work,
  every write is refused with a message that says how to help. `[device]
  allow_unverified = true` in the config lifts that at the owner's risk.
- `freenapse probe`: every read the mouse answers, raw, as a code block to
  paste into an issue so a table row can be written for a new mouse.
- The settings window hides the Calibration page and the dongle pairing and
  LED controls on mice where the table does not know them.
- `FEATURES.md` lists the supported mice with who verified them;
  `CONTRIBUTING.md` describes how to add one.
- `freenapse version`; the version is also in `help`, the tray tooltip and the
  gear page of the settings window.
- A crash writes `crash.txt` next to the config file (version, message, source
  location, Windows build). The tray and the settings window say so in a
  message box before they stop.
- `--log` or `--log=<file>` on any command, and on the tray, records every
  exchange with the mouse (command, transaction id, timing, result; no input)
  in `hid.log` next to the config file. The `FREENAPSE_HIDLOG` environment
  variable it replaces still works.
- Issue templates for a bug and for adding a mouse.

## 0.1.0 (2026-10-28)

First release, for the Razer Viper V3 Pro on Windows 10/11, wired or through
the HyperSpeed / HyperPolling dongle. One executable of about 1 MB: no
installer, no services, no account.

**Stored in the mouse**

- DPI: up to 5 stages, active stage, independent X and Y, 100 to 35000 in steps of 1
- Polling rate 125 to 8000 Hz (4000 and 8000 need the HyperPolling dongle)
- Button assignment on the normal and Hypershift layers: mouse buttons, double-click, keyboard keys with modifiers, DPI stage and cycle, media keys, system sleep / power / wake, macros, Hypershift, disabled; Turbo with a repeat rate
- Dynamic Sensitivity: Classic, Natural, Jump or your own curve
- Sensor: Smart Tracking 1 to 3 mm or the asymmetric cut-off with lift-off and landing levels; angle correction
- Power: idle sleep timeout, low power mode threshold; HyperPolling dongle indicator LED
- Dongle pairing: pair, cancel, unpair; firmware versions and serial numbers

**Tray app**

- Battery percentage and charging state; live DPI stage and polling rate switching
- Per-game profiles (DPI stage, polling rate, button layout) switched with the foreground window; games found automatically in Steam, Epic, GOG, EA app, Battle.net, Riot, Ubisoft Connect, Rockstar and the Xbox app
- In-game polling rate: a higher rate only while a game is running
- Macros recorded in the window or written in the config, played once, N times, while held, as a toggle or as a sequence (the Viper V3 Pro has no macro memory, so the tray app plays them, like Synapse does)
- Start at login

**Settings window and CLI**

- Native Win32/GDI window with the Customize, Performance, Calibration, Power, Games and Roadmap pages, plus app settings with the onboard profile selector and dongle pairing
- `freenapse status`, `config`, `apply`, `import` and one command per setting; a TOML config file in `%APPDATA%\freenapse` or next to the executable for portable use

**Good to know**

- Tested on one mouse. Other Razer mice are not supported yet.
- Do not keep Synapse running alongside: it rewrites the settings it thinks it owns within seconds.
- Use at your own risk; see NOTICE.md for trademarks and provenance.
