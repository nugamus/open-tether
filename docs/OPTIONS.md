# Z 6 operations & options map

Scope: everything the Z 6 (firmware 3.80) advertises over PTP/IP **except direct connection**
(the camera's own Wi‑Fi AP, see PROTOCOL.md). This file maps all 85 operations from
`GetDeviceInfo`, the pairing-mode extras, and points to the full property inventory in
[PROPERTIES.md](PROPERTIES.md).

Status legend:

- **Used & verified** — implemented in OpenTether and passed on hardware (2026-12-18).
- **Probed** — tested read-only/with restore on hardware; result recorded below.
- **Implemented** — in the app path (some only exercised via unit/demo tests so far).
- **Blocked** — camera returns access denied / invalid in Connect-to-PC mode.
- **Dangerous** — can wedge or alter the camera; do not call without care.
- **Unused** — not useful for OpenTether's tethering scope, or SnapBridge smart-device only.

## Operations (85 advertised + pairing extra)

| Code | Name | Notes / parameters | Status & usefulness |
|---|---|---|---|
| 0x1001 | GetDeviceInfo | Parsed; 85 ops / 26 events / 279 props | Used & verified |
| 0x1002 | OpenSession | P1 = 1 | Used & verified |
| 0x1003 | CloseSession | | Used & verified |
| 0x1004 | GetStorageIDs | Returned `[0x10001]` | Probed; usable for card info |
| 0x1005 | GetStorageInfo | 70 bytes: type, filesystem, free space, label "NIKON Z 6  [Slot 1]" | Probed; usable for card info |
| 0x1006 | GetNumObjects | Returned 4314 objects | Probed |
| 0x1007 | GetObjectHandles | Returns all 4314 handles; format filter 0x3801 = 2221 JPEGs | Probed; listing works |
| 0x1008 | GetObjectInfo | OK only for the queued auto-send file | Used & verified; 0x200F on other handles |
| 0x1009 | GetObject | Denied for non-queued objects | Blocked/not needed |
| 0x100A | GetThumb | 0x200F on non-queued card handles | Blocked for card browsing |
| 0x100B | DeleteObject | Destructive | Unused |
| 0x100C | SendObjectInfo | | Unused |
| 0x100D | SendObject | | Unused |
| 0x100E | InitiateCapture | Standard capture; 0x9207 is used instead | Unused |
| 0x100F | FormatStore | Destructive | Unused |
| 0x1014 | GetDevicePropDesc | All 279 props readable | Used & verified |
| 0x1015 | GetDevicePropValue | Used for shutter-mode query | Used & verified |
| 0x1016 | SetDevicePropValue | 49 exposed settings + ApplicationMode | Used & verified |
| 0x101B | GetPartialObject | 8 MiB / 512 KiB chunks for queued file | Used & verified |
| 0x9010 | AdvancedTransfer | Blocks until a file is queued; returns record | Used & verified; **Dangerous** if queue empty + drop |
| 0x90C0 | InitiateCaptureRecInSdram | SDRAM capture (`0xC101`, handle 0x2F000001) | Blocked for download |
| 0x90C1 | AfDrive | Poll 0x90C8; 0xA002 = out of focus | Used & verified |
| 0x90C2 | ChangeCameraMode | P1 1 = host, 0 = camera; both return 0x2001 | Probed; optional |
| 0x90C3 | DelImageSDRAM | | Blocked/unused |
| 0x90C4 | GetLargeThumb | 0x200F on non-queued handles | Blocked |
| 0x90C7 | GetEvent | Polled every 0.25 s; channel events also handled | Used & verified |
| 0x90C8 | DeviceReady | 0x2001 ready, 0x2019 busy, 0xA200 bulb-release busy | Used & verified |
| 0x90C9 | SetPreWBData | Preset WB data | Unused |
| 0x90CA | GetVendorPropCodes | 257 codes, all readable | Used & verified |
| 0x90CB | AfCaptureSDRAM | | Blocked/unused |
| 0x90CC | GetPictCtrlData | P1 item, P2 default flag (0 current / 1 default), optional P3 shooting mode; returns 36-byte PC data | Probed for items 1, 7, 8 and custom 201–209; read works |
| 0x90CD | SetPictCtrlData | P1 item, P2 modified flag (0 register / 1 update), P3 shooting mode; data out 36 bytes | Probed: registering to custom slots 201–209 works (item 209 `OTTEST` created, updated, selected, deleted); update persists quick sharp, contrast, brightness, saturation, hue; built-in items ignore updates and register returns 0x201D on built-in AUTO. Not exposed in UI yet |
| 0x90CE | DelCstPicCtrl | Delete custom Picture Control | Probed: `0x90CE(209)` clears custom slot |
| 0x90CF | GetPicCtrlCapability | P1 item, optional P2 shooting mode; 28-byte capability block | Probed; decoded capability bytes (0 = none, 0x80 = selectable, 0x81 = selectable+auto, 1 = auto) |
| 0x9201 | StartLiveView | Poll 0x90C8 | Used & verified |
| 0x9202 | EndLiveView | | Used & verified |
| 0x9203 | GetLiveViewImage | 384-byte header + JPEG; 14–27 fps | Used & verified |
| 0x9204 | MfDrive | P1 1/2 direction, P2 step | Used & verified |
| 0x9205 | ChangeAfArea | Whole-image coordinates; single-point AF required | Used & verified |
| 0x9206 | AfDriveCancel | No params | Used & verified |
| 0x9207 | InitiateCaptureRecInMedia | P1 FFFFFFFE/FFFFFFFF, P2 0 card | Used & verified |
| 0x9209 | GetVendorStorageIDs | Returned `[0x10001]` | Probed; duplicate of 0x1004 |
| 0x920A | StartMovieRecInCard | Needs video selector + live view + 0xD1F0=1 | Used & verified |
| 0x920B | EndMovieRec | Emits `0xC108` on stop | Used & verified |
| 0x920C | TerminateCapture | P1 1084, P2 elapsed_ms/100; stops Bulb/Time | Used & verified |
| 0x920F | GetFhdPicture | 0x200F on non-queued handles | Blocked |
| 0x9400 | GetPartialObjectHiSpeed | P1 handle, P2 transfer size, P3 terminate; returns offset/count | Probed on queued file `(handle,4096,1)` → 0xA004 InvalidStatus; not usable as tested; avoid |
| 0x9402 | StartSpotWb | Spot white balance start | Probed: no args / (0) → 0x200F, (1) → 0x2006; unavailable in current mode |
| 0x9403 | EndSpotWb | No params | Probed: 0x2001 |
| 0x9404 | ChangeSpotWbArea | | Probed: 0xA004 when spot WB not started |
| 0x9405 | MeasureSpotWb | | Probed: 0xA004 when spot WB not started |
| 0x9406 | EndSpotWbResultDisp | | Probed: 0x2001 |
| 0x940C | CancelImagesInSDRAM | | Blocked/unused |
| 0x9414–0x941B | SB / flash accessory calls | GetSBHandles, attributes, TestFlash | Out of scope |
| 0x941C | GetEventEx | Multi-parameter events; returned 0 count when idle | Probed; optional |
| 0x9420 | SaveCameraSetting | | Unused |
| 0x9421 | GetObjectSize | 64-bit size; works on any handle (incl. non-queued) | Probed; metadata only |
| 0x9423 | GetLiveViewCompressedSize | Returned 50688 (0xC600) | Probed; optional |
| 0x9424 | StartTracking | P1 x, P2 y in whole-image coords | Probed: `0x9424(3024,2012)` → 0x2001 in live view; no args/1 arg → 0x2006; no observable AF-box/status change in single-point mode; mapped only |
| 0x9425 | EndTracking | No params | Probed: 0x2001 |
| 0x9426 | ChangeAELock | P1 1 = lock, 0 = unlock | Verified: 0xD105 AELockStatus follows; implemented as live-view AE-L button, `/api/ae-lock` and `A` shortcut |
| 0x9428 | GetLiveViewImageEx | 512-byte version 1.0 header + JPEG; works | Probed; alternative to 0x9203 |
| 0x9431 | GetPartialObjectEx | 64-bit offset partial read (`(handle,0,0,4096,0)` verified; 4096 bytes matched `0x101B`) | Verified on queued file `Z61_2313.JPG`; wired as 64-bit/fallback download path |
| 0x9432 | GetManualSettingLensData | Returned 0x2006 with lens attached | Unused |
| 0x9455–0x9457 | Unknown | Advertised, unnamed | No-arg calls timed out (5 s) but camera recovered and stayed reachable; likely blocking / needs params; not used |
| 0x9458–0x9459 | Unknown | Advertised, unnamed | No args and param 0 → 0x2006 (parameter not supported) |
| 0x945A | Unknown | Advertised, unnamed | No args → 0x2006; param 0 → 0x200F (access denied) |
| 0x9520 | Start/End auto transfer | P1 0x11/0x22 | Smart-device mode only |
| 0x9521 | GetAutoTransferList | **Wedges the Z 6 in Connect-to-PC** | **Dangerous**; do not call |
| 0x9522 | GetLssImage | Smart-device image fetch | Smart-device mode only |
| 0x9523 | SetLocationInfo | LSS | Smart-device mode only |
| 0x952A | SetLssCurrentDateTime | LSS | Smart-device mode only |
| 0x9531–0x9533 | BTC cooperation / connection config / migrate path | LSS/SnapBridge | Smart-device mode only |
| 0x935A | CompletePairing | Pairing mode only; P1 0x2001 | Used & verified (pairing) |
| 0x952B | GetPtpipPairingCode / pairing info | Pairing mode only; returns 8 bytes | Used & verified (pairing) |

Not advertised by the normal Z 6 operation list but used by SnapBridge and worth noting:

| Code | Name | Notes |
|---|---|---|
| 0x9435 | ChangeApplicationMode | Z 6 returns 0x2005 (not supported); use property 0xD1F0 (ApplicationMode) = 1 instead |
| 0x9006–0x9009 | Profile data | Not advertised by Z 6 |
| 0x941E | PowerZoomByFocalLength | Not advertised by Z 6 |

## Useful options added in this pass

The full 279-property table is in [PROPERTIES.md](PROPERTIES.md). Settings now exposed beyond the
original 31:

| Key | Code | Meaning | Values |
|---|---|---|---|
| `af_area` | 0x501C | Still AF-area mode | Dynamic, Single, Auto, Wide-S, Wide-L |
| `flash` | 0x500C | Flash mode | Off, Red-eye, Auto, Auto slow, Rear slow, Red-eye slow |
| `iso_auto_max` | 0xD183 | Auto ISO maximum sensitivity (was wrongly mapped to 0xD0B5) | ISO 200 … 204800 (38 steps) |
| `auto_iso_shutter` | 0xD164 | Auto ISO minimum shutter speed | Auto, 1/5000 … 30" |
| `low_light_af` | 0xD17A | Low-light AF | OFF / ON |
| `lv_preview` | 0xD17B | Apply settings to live view | OFF / ON |
| `flicker` | 0xD0B7 | Flicker reduction | OFF / ON |
| `nr_high_iso` | 0xD070 | High ISO noise reduction | Off / Low / Normal / High |
| `nr_long_exp` | 0xD06B | Long exposure noise reduction | OFF / ON |
| `color_space` | 0xD032 | Color space | sRGB / Adobe RGB |
| `face_detect` | 0xD09D | Face/eye/animal detection | Off / Face / Face+eye / Animal |
| `movie_screen` | 0xD0A0 | Video resolution / frame rate | 13 modes, 4K 30p … 1080p 30p x4 |
| `movie_file_type` | 0xD0AF | Video file type | MOV / MP4 |
| `movie_quality` | 0xD0A7 | Video quality | Normal / High |
| `movie_wind_nr` | 0xD0AA | Wind noise reduction | OFF / ON |
| `movie_auto_iso` | 0xD0AD | Auto ISO (videos) | OFF / ON |
| `movie_auto_iso_max` | 0xD0AE | Auto ISO max (videos) | ISO 200 … 204800 |
| `movie_adl` | 0xD23B | Active D-Lighting (videos) | Off / L / N / H / H+ / Same |
| `ae_lock` | 0xD105 | AE lock status (read-only; toggled via 0x9426 / live-view AE-L button) | OFF / ON |

Round-trip write test (set, read back, restore) passed for all of the above except `0xD0A8`
(movie microphone level): the descriptor says writable and lists 1–20, but `0x1016` returned
`0x200F` access denied in both photo and video selector modes, and SnapBridge has no action for it.
It is left mapped but not exposed.

Corrected labels for existing settings (previously shifted):

- **Release mode** 0x5013: 1 S, 2 CH, 0x8010 CL, 0x8011 Timer, 0x8012 M-up, 0x8016 Silent, 0x8018 Silent C, 0x8019 Silent C+
- **Quality** 0x5004: 0 BASIC, 1 BASIC★, 2 NORM, 3 NORM★, 4 FINE, 5 FINE★, 6 TIFF, 7 RAW, 8 RAW+B, … 13 RAW+F★
- **AF area** 0x501C / 0xD1F8: 0x8010 Single, 0x8011 Auto, 0x8018 Wide-S, 0x8019 Wide-L, 0x0002 Dynamic
- **Picture Control** 0xD200 / 0xD237: added 9 FL-M, 10 DT-M, 11 RT-P (100 = Same for video)

## Still mapped but not exposed in the app (camera-menu / advanced / status)

- **Advanced image settings:** Vignette control (0xD0F7), Auto distortion control (0xD0F8), Diffraction compensation (0xD0BA), Movie auto distortion (0xD0BC), Electronic front-curtain shutter (0xD20D), HDR (0xD130–0xD133), bracketing (0xD0C0–0xD0C2), noise reduction / flicker extras, Picture Control data (0x90CC/0x90CD/0x90CF).
- **Live-view extras:** live view AF focus mode (0xD061), zoom area (0xD1BD), peaking (0xD1B9), highlight brightness (0xD1DF), live view movie/photo mode (0xD1AC/0xD1AD), apply-live-view setting (now exposed).
- **Movie extras:** AF speed/tracking (0xD17C/0xD17E), movie VR/quality/NR options, time codes (0xD1FB), HDMI depth (0xD0CC), external recording control (0xD1DE).
- **Read-only status:** AC power (0xD101), warning status (0xD102), focus/lens info (0x5008, 0xD0E0–0xD0E7), live view status (0xD1A2), live view image status (0xD1BB), exposure remaining (0xD1F1), movie prohibition (0xD0A4), etc.
- **Full tables:** [PROPERTIES.md](PROPERTIES.md) lists every property with code, libgphoto2 name, snapshot value, option count and exposure status.

## Storage info

`0x1004/0x1005/0x1006` work in Connect-to-PC mode. The Z 6 reports storage type 4 (removable RAM),
filesystem 3, a 512 GB card capacity, free space/free images, the label `NIKON Z 6  [Slot 1]` and
4,314 total objects. OpenTether now reads this on connect (and on `0x400C` StorageInfoChanged) and
shows the card label, free space and file count in the Connection → Diagnostics card.
`GetObjectHandles` (0x1007) also works (2,221 JPEG handles with format 0x3801), and `GetObjectSize`
(0x9421) works on any handle, but object metadata/thumbnails/downloads for non-queued handles stay
access-denied.

## Picture Control data (0x90CC / 0x90CD / 0x90CF)

The 36-byte little-endian Picture Control data returned by `0x90CC(item, defaultFlag, shootingMode)`
is laid out as: u16 base Picture Control code (same numbering as 0xD200: 1–11, 101–120, 201–209),
20-byte registration name (ASCII, zero-padded), then 14 signed bytes: apply level, quick-sharp flag,
quick sharp, sharpening, mid-range sharpening, clarity, contrast, brightness, saturation, hue,
filter effects (0–4), toning (0–9), toning density, custom-curve flag. If the custom-curve flag is 1,
578 bytes of curve data follow (total 614 bytes).

The 28-byte capability block from `0x90CF(item, shootingMode)` has 12 capability bytes in the order
apply level, quick sharp, sharpening, mid-range sharpening, clarity, contrast, brightness,
saturation, hue, filter effects, toning, toning density, then one default quick-sharp byte and five
3-byte default level tuples. Capability byte values: 0 = not selectable, 0x80 = selectable,
0x81 = selectable + auto, 1 = auto, other = unknown. Values are quarter steps (e.g. contrast -12..12
= -3.0..+3.0; sharpening -12..36 = -3.0..+9.0).

`0x90CD(item, modifiedFlag, shootingMode, data)` returned `0x2001` for update (flag 1) on built-in
items, but reading the item back showed unchanged data; register (flag 0) returned `0x201D` on
built-in AUTO. Custom Picture Control registration/update was therefore left mapped-only; selecting
Picture Controls via `0xD200`/`0xD237` works normally.
