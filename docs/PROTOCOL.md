# Nikon PTP/IP notes

Observations from a Nikon Z 6 (firmware 3.80) using **Connect to PC** over Wi‑Fi. Gathered by
capturing traffic between the camera and the official utilities and by talking to the camera
directly. Other models probably behave similarly but are untested.

## Transport

Standard PTP/IP (CIPA DC‑005): TCP port **15740**, a command channel plus an event channel.

- Init Command Request carries the computer's 16‑byte GUID and a friendly name. The camera only
  accepts GUIDs it has been paired with (or any GUID while on its pairing screen).
- The camera sends **Probe Requests** on the event channel; answer them with Probe Responses or the
  connection is dropped.
- Only one computer connection at a time.

## Discovery

mDNS service `_ptp._tcp.local`. The TXT record looks like:

```
guid=04b00443-0000-1001-8001-xxxxxxxxxxxx  vid=A  pid=443  seq=…  ver=1  apps=WT3T
```

`apps` reflects the camera's state:

| `apps` | Meaning |
|---|---|
| `WT3T` | Ready to connect to a paired computer |
| `PAIR` | Camera is showing its pairing screen |

## Pairing

No code or secret is exchanged over the network. While the camera advertises `apps=PAIR`:

1. Init Command Request with the new GUID and name
2. `GetDeviceInfo` (0x1001). In pairing mode only 5 operations are listed: 1001 1002 1003 952B 935A
3. `OpenSession` (0x1002)
4. Vendor op **0x952B**, which returns 8 bytes (`04 00 00 00 06 02 01 00` on the Z 6)
5. Vendor op **0x935A** with parameter `0x2001`; the camera stores the GUID
6. `CloseSession`

## Operations verified over Wi‑Fi (Connect to PC mode)

| Code | Name | Notes |
|---|---|---|
| 0x1001 | GetDeviceInfo | Response is cached in `research/captures/15740_63150_data0.bin`; layout described below |
| 0x1002 / 0x1003 | Open / Close session | OpenSession P1 = 1; 0x201E = session already open |
| 0x9201 / 0x9202 | Start / End live view | Poll 0x90C8 DeviceReady until not busy (0x2019) |
| 0x9203 | Get live view image | 384‑byte header then a 640×360 JPEG; ~22 fps; 0xA00B = live view is off |
| 0x90C1 | AF drive | Then poll 0x90C8; 0xA002 = could not focus |
| 0x90C7 | GetEvent | Polled every 0.25 s; also see the PTP/IP event channel below |
| 0x90C8 | DeviceReady | 0x2001 = ready, 0x2019 = busy, 0xA002 = out of focus |
| 0x1014 / 0x1015 / 0x1016 | Get prop desc / Get value / Set value | All 279 properties readable; e.g. ISO 0x500F writable |
| 0x90CA | Get vendor prop codes | 257 vendor properties |
| 0x9207 | InitiateCaptureRecInMedia | P1 0xFFFFFFFE = AF + release, 0xFFFFFFFF = release; P2 0 = card, 1 = SDRAM, 2 = both |
| 0x920A / 0x920B | Start / End movie record | Same codes as SnapBridge `StartMovieRecAction` / `EndMovieRecAction`. Requires photo/video selector on video, live view on, and `ApplicationMode` (0xD1F0) = 1. Verified on Z 6 2026-12-18: both return 0x2001 and `0xC108` MovieRecordComplete arrives on stop. In photo selector or with ApplicationMode 0 it returns 0xA004 InvalidStatus (0xD0A4 has bit 14 set) |
| 0x9010 / 0x1008 / 0x101B | AdvancedTransfer / GetObjectInfo / GetPartialObject | Auto-send queue download, see below |

### Z 6 GetDeviceInfo capability report

Parsed from the cached `GetDeviceInfo` response (model Z 6, firmware V3.80; standard version 100, vendor
extension 0xFFFFFFFF, extension version 110). The layout after the header is: u16 standard version,
u32 vendor extension, u16 extension version, PTP string description, u16 functional mode, then five
u32-count + u16-array lists (operations, events, device properties, capture formats, image formats),
then PTP strings manufacturer, model, device version, serial number. This layout is parsed from
the cached response.

- **85 operations**: `1001 1002 1003 1004 1005 1006 1007 1008 1009 100A 100B 100C 100D 100E 100F
  1014 1015 1016 101B 9010 90C0 90C1 90C2 90C3 90C4 90C7 90C8 90C9 90CA 90CB 90CC 90CD 90CE 90CF
  9201 9202 9203 9204 9205 9206 9207 9209 920A 920B 920C 920F 9400 9402 9403 9404 9405 9406
  940C 9414 9415 9416 9417 9418 9419 941A 941B 941C 9420 9421 9423 9424 9425 9426 9428 9431
  9432 9455 9456 9457 9458 9459 945A 9520 9521 9522 9523 952A 9531 9532 9533`
- **26 events**: `4001 4002 4003 4004 4005 4006 4007 4008 4009 400A 400C 400D C101 C102 C105 C108
  C10A C10B C10C C10E C120 C121 C122 C123 C128 C700`
- **279 device properties** (22 reported in the standard list plus 257 vendor codes from 0x90CA):
  all readable; 189 are writable.

Note: `0x920A`/`0x920B` are movie record start/end and `0x920C` is `TerminateCapture` (this is what
SnapBridge and libgphoto2 use; an older name table had them shifted by one). In pairing mode the
camera lists only 5 operations: `1001 1002 1003 952B 935A`.

### Event codes

| Code | Name | Handled by OpenTether |
|---|---|---|
| 0x4001 | CancelTransaction | no |
| 0x4002 | ObjectAdded | yes (download queue) |
| 0x4003 | ObjectRemoved | no |
| 0x4004 | StoreAdded | no |
| 0x4005 | StoreRemoved | no |
| 0x4006 | DevicePropChanged | yes (refresh setting) |
| 0x4007 | ObjectInfoChanged | no |
| 0x4008 | DeviceInfoChanged | no (observed on the wire while pairing) |
| 0x4009 | RequestObjectTransfer | no |
| 0x400A | StoreFull | no |
| 0x400C | StorageInfoChanged | yes (refresh shots remaining) |
| 0x400D | CaptureComplete | no |
| 0xC101 | ObjectAddedInSDRAM | no |
| 0xC102 | CaptureCompleteRecInSdram | no |
| 0xC105 | MovieRecordInterrupted | yes (clears recording state) |
| 0xC108 | MovieRecordComplete | yes (clears recording state) |
| 0xC10A | MovieRecordStarted | yes (sets recording state) |
| 0xC10B | PictureControlAdjustChanged | no |
| 0xC10C | LiveViewStateChanged | no |
| 0xC10E | ManualSettingsLensDataChanged | no |
| 0xC120–0xC123, 0xC128 | Flash / SB accessory events | no |
| 0xC700 | LSS event | no (P1: 1 auto-transfer instruction, 2 date/time, 3 location) |

Events may be delivered on both the PTP/IP event channel and the 0x90C7 GetEvent poll; consumers
must listen to both and de-duplicate (currently done for ObjectAdded handles). Verified on 2026-12-18:
a shutter-button shot's `0x4002` ObjectAdded did not show up via 0x90C7 polling alone during the
transfer test; the event channel delivered it. The reference controller handles both channels.

### Known calls not yet verified on hardware

These come from the SnapBridge 2.13.3 decompile (`research/snapbridge/`) and libgphoto2 headers
(`research/captures/ref/ptp.h`), not from a Z 6 hardware test of OpenTether.

| Code | Name | Parameters / observations | Status |
|---|---|---|---|
| 0x90C2 | ChangeCameraMode | P1 0 = camera, 1 = host. SnapBridge sends HOST before StartLiveView and CAMERA after StopLiveView | Not used (not required in Connect-to-PC so far) |
| 0x9204 | MfDrive | P1 1 = one direction, 2 = other (libgphoto2: 1 negative, 2 positive), P2 step amount; poll 0x90C8. Errors include MfDriveStepEnd (0xA00C) / MfDriveStepInsufficiency (0xA00E) | Verified on Z 6 (fw 3.80) 2026-12-18: steps of 10 return 0x2001 + ready 0x2001 |
| 0x9205 | ChangeAfArea | P1 x, P2 y in the live-view header's whole-image space (e.g. 6048×4024). Only valid while live view is on (0xA00B otherwise). Only moves the AF point when the camera's AF area mode (0x501C) is single-point (0x8010); in Wide-S (0x8011) it returns 0x2001 but the AF box stays put | Verified on Z 6 2026-12-18: in single-point mode (1000,1000)→AF box centre (936,876); (5000,3000)→(5112,2864); (3024,2012)→(3024,2012). Box in the live-view header updates accordingly |
| 0x9206 | AfDriveCancel | No parameters; cancels a running AF drive | Verified on Z 6 2026-12-18: returns 0x2001, DeviceReady returns to 0x2001 |
| 0x920C | TerminateCapture | SnapBridge StopBulbAction sends P1 = 1084, P2 = elapsed_ms / 100 (centiseconds). Stops a Bulb/Time exposure started by 0x9207 with NORMAL_RELEASE | Verified on Z 6 2026-12-18 (M mode, shutter Bulb): 0x9207 NORMAL_RELEASE then 0x920C(1084, 10) after 1 s both return 0x2001. DeviceReady can return 0xA200 (Bulb_Release_Busy) briefly after stop; treat it like 0x2019 and keep polling |
| 0x90CC / 0x90CD / 0x90CF | GetPictCtrlData / SetPictCtrlData / GetPicCtrlCapability | 36-byte Picture Control data and 28-byte capability block; item, modified flag (0 register / 1 update), shooting mode. Verified: registering custom slots 201–209 works (item 209 created/updated/selected/deleted; quick sharp, contrast, brightness, saturation, hue persist; quick-flag/sharpening/mid/clarity were ignored on a Standard template); built-in item writes are ignored | Read/register/delete probed; not exposed in UI yet |
| 0x9428 | GetLiveViewImageEx | No parameters; SnapBridge prefers it for live view when supported | Not verified; 0x9203 works |
| 0x9400 / 0x9431 | GetPartialObjectHiSpeed / GetPartialObjectEx | 0x9431 verified on a queued file: `(handle,0,0,4096,0)` → 0x2001 and data matches 0x101B; 0x9400 `(handle,4096,1)` returned 0xA004 InvalidStatus | 0x9431 implemented as 64-bit/fallback path; 0x9400 not usable as tested |
| 0x941C | GetEventEx | Like 0x90C7 but supports multi-parameter events | Not verified |
| 0x9424 / 0x9425 / 0x9426 | StartTracking / EndTracking / ChangeAELock | 0x9424 P1 x, P2 y (whole-image coords); 0x9425 no params; 0x9426 P1 1 = lock, 0 = unlock. Verified 2026-12-18: AE lock toggles 0xD105 AELockStatus (implemented in the app); StartTracking returns 0x2001 in live view with no observable AF-box change in single-point mode; EndTracking returns 0x2001 | AE lock implemented; tracking mapped only |
| 0x9414–0x941B | Flash / SB accessory calls | GetSBHandles, attrs, TestFlash | Out of scope |
| 0x9402–0x9406 | Spot white balance | Start/End/ChangeArea/Measure/EndResultDisp | Out of scope |
| 0x9520 | Start/End auto transfer | P1 0x11 start, 0x22 stop | SnapBridge smart-device mode only |
| 0x9521 | GetAutoTransferList | P1 0; **wedges the Z 6 in Connect to PC mode** | Do not call in Connect to PC |
| 0x9522 | GetLssImage | handle, size (0 camera decides, 1 VGA, 3 Full HD, 4 8 MP), 0 | SnapBridge smart-device mode only |
| 0x9435 | ChangeApplicationMode | P1 0 = OFF, 1 = ON (SnapBridge enum). **Not supported by the Z 6** (returns 0x2005); SnapBridge falls back to setting property `0xD1F0` (ApplicationMode) to 1 | Property fallback verified on Z 6 for movie recording |
| 0x9527–0x9529, 0x9531–0x9533 | LSS / firmware transfer / BTC cooperation | SnapBridge-specific (`0x9523` SetLocationInfo, `0x952A` SetLssCurrentDateTime, `0x9533` MigrateConnectionPath) | Out of scope |
| 0x9455–0x945A | Unknown | Advertised by the Z 6 (fw 3.80). Probed 2026-12-18: 0x9455–0x9457 time out on no-arg calls (camera recovered after each); 0x9458/0x9459 return 0x2006 for no-arg/param 0; 0x945A returns 0x2006 no-arg and 0x200F for param 0 | Unknown; avoid |
| 0x90C0, 0x90CB, 0x90C3, 0x940C | SDRAM capture / delete / cancel | Captures into SDRAM (`0xC101`, handle 0x2F000001) are access-denied | Blocked in Connect to PC |
| 0x1004, 0x1005, 0x1007, 0x1009, 0x100A, 0x100B, 0x90C4, 0x9209, 0x920F, 0x9421, 0x9434, 0x940B | Card browsing / thumbnails / delete / metadata | Return 0x200F for objects the camera did not queue for sending | Blocked in Connect to PC |

## Connecting like the official utility

The official software first opens a short **init-only** connection (Init Command Request → Ack →
close), then a second connection with `GetDeviceInfo` → `OpenSession`. Skipping these steps left the
Z 6 on "Connecting to PC" with its own shutter button locked.

## Events

The camera queues events; poll them with vendor op **0x90C7** (GetEvent): `u16 count`, then
`count × {u16 code, u32 param}`. Some events (e.g. `0x4006` DevicePropChanged) also arrive on the
PTP/IP event channel, so de-duplicate.

## Getting photos off the camera (Connect to PC mode)

Card and memory objects are **access-denied** (`0x200F`) to `GetObjectInfo`/`GetObject` — except the
file the camera is currently "sending":

1. Vendor op **0x9010** with parameter `0x2001` blocks until a file is queued for sending, then
   returns a record: `u8 flag, u32 handle, PTP string path ("DCIM/100NCZ_6/Z61_2291.JPG"),
   u32 size, PTP string dates…`.
2. That handle is now readable: `GetObjectInfo`, then `GetPartialObject` (0x101B) in chunks
   (the official utility uses 8 MiB).
3. Call 0x9010 again for the next file.

Only photos taken with the **camera's shutter button** while *Connect to PC → Options → Auto send*
is on get queued. Photos triggered remotely (0x9207) are announced with `0x4002` ObjectAdded but are
not queued, so 0x9010 keeps blocking. Captures into camera memory (0x9207 with P2 = 1, announced as
`0xC101` with a handle like `0x2F000001`) are access-denied too.

Queue order is oldest first; a RAW+JPEG shot yields two items (NEF, then JPEG).

### What does *not* work in Connect to PC mode (Z 6, fw 3.80)

All return `0x200F` (access denied) for photos the camera did not queue (e.g. remote shots):
`GetObjectInfo`, `GetObject`, `GetPartialObject`, `GetThumb` (0x100A), `GetLargeThumb` (0x90C4),
`GetFhdPicture` (0x920F), captures into SDRAM via 0x9207 P2=1 or `InitiateCaptureRecInSdram` (0x90C0,
announced as `0xC101` handle `0x2F000001`), with `ApplicationMode` (0xD1F0) = 1 and with every
`RecordingMedia` (0xD10B) value.

`ApplicationMode` (0xD1F0) = 1 is nevertheless required for **movie recording** (0x920A):
with it set, `MovieRecProhibitCondition` (0xD0A4) bit 14 (`NOT_APPLICATION_MODE`) clears and
0x920A succeeds; SnapBridge sets it before starting a movie and restores it after stopping.
0xD0A4 bits: 0 no card, 1 card error, 2 unformatted card, 3 card full, 9 movie in SDRAM,
10 already recording, 11 card protected, 12 enlarged live view, 13 still image live view,
14 not application mode, 15 movie log output.

### Commands that wedge or crash the camera

- **0x9010 with nothing queued, then dropping the connection** (or dropping it mid-download): the
  camera stops accepting connections until its Wi‑Fi is switched off and on. Neither the PTP/IP Cancel
  packet nor a CancelTransaction event ends a waiting 0x9010.
- **0x9521 (GetAutoTransferList)** in Connect to PC mode: the camera stops responding. This and
  0x9520/0x9522 belong to SnapBridge's smart-device mode (see below).

## SnapBridge (smart-device mode) — from the Android app

Nikon's SnapBridge 2.13.3 keeps its PTP client in readable Java (`com.nikon.snapbridge.cmru.ptpclient`):

| Opcode | Name in app | Parameters |
|---|---|---|
| 0x9520 | Start/End auto transfer | `0x11` start, `0x22` stop |
| 0x9521 | GetAutoTransferList | `0`; returns header + `count × {u32 handle, u16 format, u8, u8}` |
| 0x9522 | GetLssImage | handle, size (`0` camera decides, `1` VGA, `3` Full HD, `4` 8 MP), `0` |
| 0x9428 | GetLiveViewImageEx | none |
| 0x9205 | ChangeAfArea | x, y |
| 0x9207 | Capture (to card) | same as above |

Bluetooth pairing security is in `libLsSec-jni.so` (`Stage1st`…`Stage4th`, `Encipher`, `Decipher`).

## Direct connection (camera's own Wi‑Fi AP) — open issue

When the camera is set to its direct/access-point connection it advertises `apps=PAIR` at
`192.168.1.1`; the computer joins the camera SSID (`Z_6_…`) and gets `192.168.1.2`. Direct-mode
attempts during protocol research did not complete pairing:

- `apps=PAIR`: the init-only connection was closed by the camera before an Init Command Ack
  (`PTPError: connection closed by camera`).
- `apps=WT3T` afterwards with a fresh GUID: Init Command Request got InitFail `0x01000000`.

The pairing sequence in that mode is still unknown. Not needed for the router/access-point
("Connect to PC" over an existing Wi‑Fi network) workflow, so it is currently out of scope.

## Wi‑Fi throughput

The Z 6 joins routers on **2.4 GHz only**. Measured: ~0.4–0.9 MB/s for file transfer and
~30 fps × ~33 KB for live view. A TCP analysis of the official utility's transfer shows only ~12 KB in
flight per round trip, and pings to the camera average ~110 ms (31–259 ms) versus ~5 ms to the
router — consistent with the camera's Wi‑Fi power saving. Confirmed: while live view streams, pings
drop to ~18 ms (10–28 ms); idle they average ~113 ms. Throughput ≈ 12 KB ÷ round-trip time, so it is
latency-bound; fewer hops (direct connection) and smaller files help most.

Live view image quality `0xD1BC` (0–5): 0 is the default and fastest (~30 KB, ~18 fps over the router);
5 gives ~162 KB frames at ~4 fps.

## Shutter release

`0x9207` InitiateCaptureRecInMedia: P1 `0xFFFFFFFE` = autofocus then release, `0xFFFFFFFF` = release
without AF; P2 `0` = save to card. Other P1 values return `0x201D` (invalid parameter).

## Live view frame header (Z 6)

384-byte header, big-endian, followed immediately by the JPEG. Layout derived from the SnapBridge
header parser (`snapbridge/ptpclient/a8.java`, used for 0x9203 GetLiveViewImage):

| Offset | Type | Meaning |
|---|---|---|
| 0 | u32 | unknown / header version |
| 4 | u32 | JPEG data length |
| 8–9 | u16 | JPEG width (640 in photo live view; 640×360 in video) |
| 10–11 | u16 | JPEG height |
| 12–13 | u16 | whole-image width (sensor space, e.g. 6048) |
| 14–15 | u16 | whole-image height (e.g. 4024) |
| 16–17 | u16 | display area width |
| 18–19 | u16 | display area height |
| 20–21 | u16 | display area centre X |
| 22–23 | u16 | display area centre Y |
| 24–25 | u16 | AF area width |
| 26–27 | u16 | AF area height |
| 28–29 | u16 | AF area centre X |
| 30–31 | u16 | AF area centre Y |
| 37 | u8 | rotation: 1 = CCW, 2 = CW, 3 = upside down, else none |
| 38 | u8 | focus drive: 1 = driving, else still |
| 39 | u8 | zoom drive: 1 = driving, else still |
| 46–47 | u16 | countdown timer |
| 48 | u8 | focus state: 1 = deviated, 2 = match, else unknown |
| 52, 56, 60 | i32 × 3 | level angle, pitch, yaw |
| 64 | i32 | movie recording remaining time |
| 68 | u8 | movie recording state |
| 72–351 | 35 × 4 u16 | AF areas: width, height, centre X, centre Y (same whole-image space as offsets 12–15) |
| 352–383 | — | remaining flags/fields |
| 384 | — | JPEG data begins |

Observed values on the Z 6 (fw 3.80): JPEG 640×424, whole 6048×4024, display area 6048×4024 centred
(3024, 2012), AF area 1643×1100 centred (3024, 2012) in Wide-S mode, and 285×308 in single-point
AF mode. The AF area and display-area coordinates, and the arguments to `ChangeAfArea` (0x9205), are
in the **whole-image** space of offsets 12–15 (full sensor dimensions such as 6048×4024), not in
640-pixel JPEG coordinates. SnapBridge converts a tap on the view to whole-image coordinates before
calling 0x9205, and draws the AF box using the same scale.

### GetLiveViewImageEx (0x9428) header

The Z 6 also supports `0x9428`, which returns a different header (verified on hardware; parsed
layout from SnapBridge `b8.java`):

- **v1.0 (Z 6 observed): 512-byte header**, JPEG at offset 512. Offsets: 0 u16 major, 2 u16 minor,
  12 u32 JPEG length, 16/18 u16 whole width/height (6048×4024), 20/22 u16 display width/height,
  24/26 u16 display centre X/Y, 28/30 u16 JPEG width/height (640×424); 42 AF areas from offset 48
  (each 4 × u16: width, height, centre X, centre Y); JPEG data starts at 512.
- **v2.0: 1024-byte header**, 96 AF areas; SnapBridge's parser reads the same leading fields and
  jumps to 1024.

OpenTether uses 0x9203 for live view; 0x9428 is documented as an alternative.

## Useful properties

| Code | Meaning | Encoding |
|---|---|---|
| 0x5001 | Battery level | percent |
| 0x5004 | Image quality | 0 BASIC … 7 RAW+F, 8–13 ★ variants |
| 0x5005 | White balance | 2 Auto, 4 Daylight, 5 Fluorescent, 6 Incandescent, 7 Flash, 0x8010 Cloudy, 0x8011 Shade, 0x8012 Kelvin, 0x8013 Preset |
| 0x5007 | Aperture | f-number × 100 |
| 0x500A | Focus mode | 1 MF, 0x8010 AF-S, 0x8011 AF-C, 0x8013 AF-F |
| 0x500B | Metering | 2 Center, 3 Matrix, 4 Spot, 0x8010 Highlight |
| 0x500D | Shutter speed | units of 1/10000 s; 0xFFFFFFFF Bulb, 0xFFFFFFFD Time |
| 0x500E | Exposure mode | 1 M, 2 P, 3 A, 4 S, 0x8010 Auto, 0x8050–52 U1–U3 (read-only: mode dial) |
| 0x500F | ISO | integer |
| 0x5010 | Exposure compensation | EV × 1000, signed |
| 0x5013 | Release mode | 1 Single, 2 Continuous |

## Reference hardware test

The protocol was verified on a Z 6 (fw 3.80) on 2026-12-18 with a step-by-step conformance run
that exercised every call OpenTether uses: discovery, session, all 279 properties, the property
round trip, events, live view (14–27 fps, 14–22 KB frames, 384-byte header; photo
640×424 / 6048×4024 and video 640×360 / 6048×3400), autofocus, manual focus, change AF area,
AF cancel, remote shutter, movie record (with ApplicationMode = 1 and live view; `C108` observed),
auto-send transfer (10.1 MB JPEG at 0.88 MB/s) and Bulb start/stop (M mode, 1 s, 0x9207 + 0x920C).
The Rust implementation reproduces the same opcode sequences and results; see
[`RUST.md`](RUST.md#hardware-status) for the per-feature status.

## Why the official tether app ignores this camera over Wi‑Fi

The camera advertises the same transfer protocol tag as for image transfer, the shared device list
contains it, and the camera accepts every control command — but the official tethering app's own
code skips it. That is a policy in the app, not a camera limitation.
