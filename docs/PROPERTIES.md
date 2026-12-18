# Z 6 property map (firmware 3.80)

Complete inventory of the camera properties advertised by the Nikon Z 6 over PTP/IP, with names from
libgphoto2 (`research/captures/ref/ptp.h`), a snapshot of values, and whether OpenTether exposes the
setting. Snapshot values change with shooting mode and camera state; options are the enumerations the
camera reports in its DevicePropDesc. Codes marked **Exposed** are read and written by OpenTether; the
rest are mapped for reference (camera-menu, read-only status, advanced or internal settings).

`0xD0B5` (`ISOControlSensitivity`) is a read-only mirror of current sensitivity; the writable auto-ISO
limit is `0xD183` (`ISOAutoHiLimit`), exposed as `iso_auto_max`. `0xD0A8` (movie microphone level)
reports writable but returned 0x200F on write in both photo and video selector modes, so it is
mapped only.

Total properties: **279** · exposed by OpenTether: **49**

| Code | Name | R/W | Snapshot | Options | OpenTether |
|---|---|---|---|---|---|
| 0x5001 | BatteryLevel |  | 100 | 1, 2, 3, 4, 5, 6, 7, 8 … (100) | **Exposed** (battery) |
| 0x5003 | ImageSize | Y | 6048x4024 | 6048x4024, 4528x3016, 3024x2016 | **Exposed** (size) |
| 0x5004 | CompressionSetting | Y | 13 | 0, 1, 2, 3, 4, 5, 6, 7 … (14) | **Exposed** (quality) |
| 0x5005 | WhiteBalance | Y | 2 | 2, 4, 5, 6, 7, 32784, 32785, 32786 … (10) | **Exposed** (wb) |
| 0x5007 | FNumber | Y | 630 | 280, 320, 350, 400, 450, 500, 560, 630 … (16) | **Exposed** (aperture) |
| 0x5008 | FocalLength |  | 2000 | 2000 | read-only |
| 0x500A | FocusMode |  | 32785 | 1, 32784, 32785, 32787 | **Exposed** (focus) |
| 0x500B | ExposureMeteringMode | Y | 3 | 2, 3, 4, 32784 | **Exposed** (metering) |
| 0x500C | FlashMode | Y | 32784 | 2, 4, 32784, 32785, 32786, 32787 | **Exposed** (flash) |
| 0x500D | ExposureTime |  | 500 | 1, 2, 3, 4, 5, 6, 8, 10 … (53) | **Exposed** (shutter) |
| 0x500E | ExposureProgramMode |  | 3 | 1, 2, 3, 4, 32784, 32848, 32849, 32850 | **Exposed** (mode) |
| 0x500F | ExposureIndex | Y | 1600 | 50, 64, 80, 100, 125, 160, 200, 250 … (31) | **Exposed** (iso) |
| 0x5010 | ExposureBiasCompensation | Y | 0 | -5000, -4666, -4333, -4000, -3666, -3333, -3000, -2666 … (31) | **Exposed** (ev) |
| 0x5011 | DateTime | Y | 20261110T041307 |  | not exposed |
| 0x5013 | StillCaptureMode | Y | 32784 | 1, 2, 32784, 32785, 32793 | **Exposed** (release) |
| 0x5018 | BurstNumber | Y | 1 |  | not exposed |
| 0x501C | FocusMeteringMode | Y | 32785 | 2, 32784, 32785, 32792, 32793 | **Exposed** (af_area) |
| 0x501E | Artist |  |  |  | read-only |
| 0x501F | CopyrightInfo |  |  |  | read-only |
| 0xD015 | ResetBank0 | Y | 0 | 0, 1 | not exposed |
| 0xD016 | RawCompression | Y | 0 | 0, 1, 2 | not exposed |
| 0xD017 | WhiteBalanceAutoBias | Y | 612 |  | not exposed |
| 0xD018 | WhiteBalanceTungstenBias | Y | 612 |  | not exposed |
| 0xD019 | WhiteBalanceFluorescentBias | Y | 612 |  | not exposed |
| 0xD01A | WhiteBalanceDaylightBias | Y | 612 |  | not exposed |
| 0xD01B | WhiteBalanceFlashBias | Y | 612 |  | not exposed |
| 0xD01C | WhiteBalanceCloudyBias | Y | 612 |  | not exposed |
| 0xD01D | WhiteBalanceShadeBias | Y | 612 |  | not exposed |
| 0xD01E | WhiteBalanceColorTemperature | Y | 5000 |  | not exposed |
| 0xD01F | WhiteBalancePresetNo | Y | 1 | 1, 2, 3, 4, 5, 6 | not exposed |
| 0xD021 | WhiteBalancePresetName1 | Y |                          ... |  | not exposed |
| 0xD022 | WhiteBalancePresetName2 | Y |                          ... |  | not exposed |
| 0xD023 | WhiteBalancePresetName3 | Y |                          ... |  | not exposed |
| 0xD024 | WhiteBalancePresetName4 | Y |                          ... |  | not exposed |
| 0xD026 | WhiteBalancePresetVal1 |  | 231738032 |  | read-only |
| 0xD027 | WhiteBalancePresetVal2 |  | 231738032 |  | read-only |
| 0xD028 | WhiteBalancePresetVal3 |  | 231738032 |  | read-only |
| 0xD029 | WhiteBalancePresetVal4 |  | 231738032 |  | read-only |
| 0xD02E | NonCPULensDataFocalLength | Y | 0 | 0, 1, 2, 3, 4, 5, 6, 7 … (41) | not exposed |
| 0xD02F | NonCPULensDataMaximumAperture | Y | 0 | 0, 1, 2, 3, 4, 5, 6, 7 … (23) | not exposed |
| 0xD030 | ShootingMode | Y | 0 | 0, 1, 2, 3 | not exposed |
| 0xD032 | ColorSpace | Y | 0 | 0, 1 | **Exposed** (color_space) |
| 0xD034 | FlickerReduction | Y | 2 | 0, 1, 2 | not exposed |
| 0xD038 | 1_Mode | Y |                          ... |  | not exposed |
| 0xD039 | WhiteBalancePresetName6 | Y |                          ... |  | not exposed |
| 0xD03A | WhiteBalanceTunePreset5 | Y | 612 |  | not exposed |
| 0xD03B | WhiteBalanceTunePreset6 | Y | 612 |  | not exposed |
| 0xD03C | WhiteBalancePresetProtect5 | Y | 0 | 0, 1 | not exposed |
| 0xD03D | WhiteBalancePresetProtect6 | Y | 0 | 0, 1 | not exposed |
| 0xD03E | WhiteBalancePresetValue5 |  | 231738032 |  | read-only |
| 0xD03F | WhiteBalancePresetValue6 |  | 231738032 |  | read-only |
| 0xD045 | ResetBank | Y | 0 | 0, 1 | not exposed |
| 0xD046 | AFStillLockOnAcross | Y | 3 | 1, 2, 3, 4, 5 | not exposed |
| 0xD048 | A1AFCModePriority | Y | 0 | 0, 1 | not exposed |
| 0xD049 | A2AFSModePriority | Y | 0 | 0, 1 | not exposed |
| 0xD04F | FocusAreaWrap | Y | 0 | 0, 1 | not exposed |
| 0xD053 | EnableCopyright | Y | 0 | 0, 1 | not exposed |
| 0xD054 | ISOAuto | Y | 1 | 0, 1 | **Exposed** (iso_auto) |
| 0xD056 | EVStep | Y | 0 | 0, 1 | not exposed |
| 0xD059 | CenterWeightArea | Y | 1 | 0, 1 | not exposed |
| 0xD05A | ExposureBaseMatrix | Y | 0 | -6, -5, -4, -3, -2, -1, 0, 1 … (13) | not exposed |
| 0xD05B | ExposureBaseCenter | Y | 0 | -6, -5, -4, -3, -2, -1, 0, 1 … (13) | not exposed |
| 0xD05C | ExposureBaseSpot | Y | 0 | -6, -5, -4, -3, -2, -1, 0, 1 … (13) | not exposed |
| 0xD061 | LiveViewAFFocus | Y | 1 | 0, 1, 4 | not exposed |
| 0xD067 | AngleLevel |  | 23579910 |  | read-only |
| 0xD068 | D1ShootingSpeed | Y | 6 | 4, 5, 6, 7, 8 | not exposed |
| 0xD069 | D2MaximumShots | Y | 200 | 1, 2, 3, 4, 5, 6, 7, 8 … (200) | not exposed |
| 0xD06A | ExposureDelayMode | Y | 0 | 0, 1, 2, 3, 4, 5 | not exposed |
| 0xD06B | LongExposureNoiseReduction | Y | 0 | 0, 1 | **Exposed** (nr_long_exp) |
| 0xD06C | FileNumberSequence | Y | 1 | 0, 1, 2 | not exposed |
| 0xD070 | NrHighISO | Y | 2 | 0, 1, 2, 3 | **Exposed** (nr_high_iso) |
| 0xD072 | ArtistName | Y |  |  | not exposed |
| 0xD073 | CopyrightInfo | Y |  |  | not exposed |
| 0xD074 | FlashSyncSpeed | Y | 1 | 0, 1, 2, 3, 4, 5, 6 | not exposed |
| 0xD075 | FlashShutterSpeed | Y | 0 | 0, 1, 2, 3, 4, 5, 6, 7 … (12) | not exposed |
| 0xD078 | BracketSet | Y | 0 | 0, 1, 2, 3, 4 | not exposed |
| 0xD079 | E6ManualModeBracketing | Y | 0 | 0, 1, 2, 3 | not exposed |
| 0xD07A | BracketOrder | Y | 0 | 0, 1 | not exposed |
| 0xD07C | BracketingSet |  | 1 | 0, 1 | read-only |
| 0xD07D | AngleLevelPitching |  | 13107 |  | read-only |
| 0xD07E | AngleLevelYawing |  | -1 |  | read-only |
| 0xD08A | NoCFCard | Y | 0 | 0, 1 | not exposed |
| 0xD08D | AFAreaPoint | Y | 0 | 0, 1 | not exposed |
| 0xD08F | CleanImageSensor | Y | 2 | 0, 1, 2 | not exposed |
| 0xD090 | ImageCommentString | Y |  |  | not exposed |
| 0xD091 | ImageCommentEnable | Y | 0 | 0, 1 | not exposed |
| 0xD093 | ManualSetLensNo | Y | 0 | 0, 1, 2, 3, 4, 5, 6, 7 … (20) | not exposed |
| 0xD09C | RetractableLensWarning |  | 0 | 0, 1 | read-only |
| 0xD09D | FaceDetection | Y | 2 | 0, 1, 2, 3 | **Exposed** (face_detect) |
| 0xD0A0 | MovScreenSize | Y | 5 | 0, 1, 2, 3, 4, 5, 6, 7 … (13) | **Exposed** (movie_screen) |
| 0xD0A2 | MovMicrophone | Y | 0 | 0, 1, 2, 3, 4, 5 | **Exposed** (m_mic) |
| 0xD0A4 | MovRecProhibitCondition |  | 24576 |  | read-only |
| 0xD0A7 | MovQuality | Y | 1 | 0, 1 | **Exposed** (movie_quality) |
| 0xD0A8 | MovRecordMicrophoneLevelValue | Y | 15 | 1, 2, 3, 4, 5, 6, 7, 8 … (20) | not exposed |
| 0xD0AA | MovWindNoiseReduction | Y | 0 | 0, 1 | **Exposed** (movie_wind_nr) |
| 0xD0AC | MovRecordingZone | Y | 0 | 0, 1 | not exposed |
| 0xD0AD | MovISOAutoControl | Y | 1 | 0, 1 | **Exposed** (movie_auto_iso) |
| 0xD0AE | MovISOAutoHighLimit | Y | 32 | 0, 1, 2, 3, 4, 5, 6, 7 … (38) | **Exposed** (movie_auto_iso_max) |
| 0xD0AF | MovFileType | Y | 0 | 0, 1 | **Exposed** (movie_file_type) |
| 0xD0B4 | ExposureIndexEx | Y | 1600 | 50, 64, 80, 100, 125, 160, 200, 250 … (35) | not exposed |
| 0xD0B5 | ISOControlSensitivity |  | 8000 |  | read-only |
| 0xD0B6 | RawImageSize | Y | 6048x4024 | 6048x4024, 4528x3016, 3024x2016 | not exposed |
| 0xD0B7 | FlickerReductionSetting | Y | 0 | 0, 1 | **Exposed** (flicker) |
| 0xD0BA | DiffractionCompensatipn | Y | 1 | 0, 1 | not exposed |
| 0xD0BB | MovieLogOutput |  | 0 | 0, 1 | read-only |
| 0xD0BC | MovieAutoDistortion | Y | 1 | 0, 1 | not exposed |
| 0xD0BD | ? |  | 0 |  | read-only |
| 0xD0BF | MovieLogSetting |  | 0 | 0, 1 | read-only |
| 0xD0C0 | Bracketing | Y | 0 | 0, 1 | not exposed |
| 0xD0C1 | AutoExposureBracketStep | Y | 3 | 0, 1, 2, 3, 4, 5 | not exposed |
| 0xD0C2 | AutoExposureBracketProgram | Y | 8 | 0, 1, 2, 3, 4, 5, 6, 7 … (9) | not exposed |
| 0xD0C3 | AutoExposureBracketCount |  | 2 | 1 | read-only |
| 0xD0C4 | WhiteBalanceBracketStep |  | 0 | 0, 1, 2 | read-only |
| 0xD0C5 | WhiteBalanceBracketProgram |  | 8 | 0, 1, 2, 3, 4, 5, 6, 7 … (9) | read-only |
| 0xD0C6 | ADLBracketingPattern |  | 4 | 0, 1, 2, 3, 4 | read-only |
| 0xD0C7 | ADLBracketingStep |  | 0 | 0, 1, 2, 3, 4 | read-only |
| 0xD0CC | HDMIOutputDataDepth | Y | 0 | 0, 1 | not exposed |
| 0xD0CD | SaveFocusPosition | Y | 0 | 0, 1 | not exposed |
| 0xD0E0 | LensID |  | 2822 |  | read-only |
| 0xD0E1 | LensSort |  | 1 | 0, 1 | read-only |
| 0xD0E2 | LensType |  | 0 |  | read-only |
| 0xD0E3 | FocalLengthMin |  | 2000 |  | read-only |
| 0xD0E4 | FocalLengthMax |  | 2000 |  | read-only |
| 0xD0E5 | MaxApAtMinFocalLength |  | 280 |  | read-only |
| 0xD0E6 | MaxApAtMaxFocalLength |  | 280 |  | read-only |
| 0xD0E7 | LensTypeML |  | 64 |  | read-only |
| 0xD0F7 | VignetteCtrl | Y | 2 | 0, 1, 2, 3 | not exposed |
| 0xD0F8 | AutoDistortionControl | Y | 1 | 0, 1 | not exposed |
| 0xD0FC | UserMode |  | 19 | 19, 20, 21, 22, 23 | read-only |
| 0xD100 | ExposureTime |  | 65556 | 73536, 71936, 70536, 69536, 68736, 68036, 67536, 67136 … (56) | read-only |
| 0xD101 | ACPower |  | 0 | 0, 1 | read-only |
| 0xD102 | WarningStatus |  | 0 |  | read-only |
| 0xD104 | AFLockStatus |  | 0 | 0, 1 | read-only |
| 0xD105 | AELockStatus |  | 0 | 0, 1 | **Exposed** (ae_lock) |
| 0xD106 | FVLockStatus |  | 0 | 0, 1 | read-only |
| 0xD109 | FlexibleProgram | Y | 0 | -30, -28, -26, -24, -22, -20, -18, -16 … (31) | not exposed |
| 0xD10B | RecordingMedia | Y | 0 | 0, 1, 2 | not exposed |
| 0xD10C | USBSpeed |  | 1 | 0, 1, 2 | read-only |
| 0xD10E | CameraOrientation |  | 0 | 0, 1, 2, 3 | read-only |
| 0xD112 | TVLockSetting |  | 0 | 0, 1 | read-only |
| 0xD113 | AVLockSetting | Y | 0 | 0, 1 | not exposed |
| 0xD118 | ExposureCompFlashUsed | Y | 0 | 0, 1 | not exposed |
| 0xD120 | ExternalFlashAttached |  | 0 | 0, 1 | read-only |
| 0xD121 | ExternalFlashStatus |  | 0 | 0, 1 | read-only |
| 0xD122 | ExternalFlashSort |  | 0 | 0, 1, 2, 3 | read-only |
| 0xD124 | ExternalFlashCompensation |  | 0 | -18, -17, -16, -15, -14, -13, -12, -11 … (37) | read-only |
| 0xD125 | NewExternalFlashMode |  | 0 | 0, 1, 2, 3, 4, 5, 6, 7 | read-only |
| 0xD126 | FlashExposureCompensation | Y | 0 | -18, -16, -14, -12, -10, -8, -6, -4 … (13) | not exposed |
| 0xD12D | ExternalFlashMultiFlashMode |  | 0 | 0, 1 | read-only |
| 0xD12E | ConnectionPath |  | 2 | 0, 1, 2 | read-only |
| 0xD130 | HDRMode | Y | 0 | 0, 1, 2 | not exposed |
| 0xD131 | HDRHighDynamic | Y | 0 | 0, 1, 2, 3 | not exposed |
| 0xD132 | HDRSmoothing | Y | 1 | 0, 1, 2 | not exposed |
| 0xD133 | HDRSaveIndividualImages | Y | 0 | 0, 1 | not exposed |
| 0xD138 | VibrationReduction | Y | 1 | 0, 1, 2 | **Exposed** (vr) |
| 0xD141 | WBAutoType | Y | 0 | 0, 1, 2 | not exposed |
| 0xD149 | RawBitMode | Y | 1 | 0, 1 | not exposed |
| 0xD14E | ActiveDLighting | Y | 1 | 0, 1, 2, 3, 4, 5 | **Exposed** (adl) |
| 0xD14F | FlourescentType | Y | 3 | 0, 1, 2, 3, 4, 5, 6 | not exposed |
| 0xD150 | TuneColourTemperature | Y | 24 | 0, 1, 2, 3, 4, 5, 6, 7 … (49) | not exposed |
| 0xD152 | TunePreset1 | Y | 612 |  | not exposed |
| 0xD153 | TunePreset2 | Y | 612 |  | not exposed |
| 0xD154 | TunePreset3 | Y | 612 |  | not exposed |
| 0xD155 | TunePreset4 | Y | 612 |  | not exposed |
| 0xD158 | WBPresetProtect1 | Y | 0 | 0, 1 | not exposed |
| 0xD159 | WBPresetProtect2 | Y | 0 | 0, 1 | not exposed |
| 0xD15A | WBPresetProtect3 | Y | 0 | 0, 1 | not exposed |
| 0xD15B | ActiveFolder |  | 100 |  | read-only |
| 0xD15C | WBPresetProtect4 | Y | 0 | 0, 1 | not exposed |
| 0xD15D | WhiteBalanceReset | Y | 0 | 0, 1 | not exposed |
| 0xD15E | WhiteBalanceNaturalLightAutoBias | Y | 612 |  | not exposed |
| 0xD164 | PADVPMode | Y | 52 | 0, 1, 2, 3, 4, 5, 6, 7 … (53) | **Exposed** (auto_iso_shutter) |
| 0xD16A | ISO_Auto | Y | 1 | 1 | not exposed |
| 0xD17A | LowLightAF | Y | 0 | 0, 1 | **Exposed** (low_light_af) |
| 0xD17B | ApplyLiveViewSetting | Y | 1 | 0, 1 | **Exposed** (lv_preview) |
| 0xD17C | MovieAfSpeed | Y | 0 | -5, -4, -3, -2, -1, 0, 1, 2 … (11) | not exposed |
| 0xD17D | MovieAfSpeedWhenToApply | Y | 0 | 0, 1 | not exposed |
| 0xD17E | MovieAfTrackingSensitivity | Y | 4 | 1, 2, 3, 4, 5, 6, 7 | not exposed |
| 0xD183 | ISOAutoHiLimit | Y | 32 | 0, 1, 2, 3, 4, 5, 6, 7 … (38) | **Exposed** (iso_auto_max) |
| 0xD197 | MovieReleaseButton | Y | 0 | 0, 1 | not exposed |
| 0xD199 | FlashISOAutoHighLimit | Y | 38 | 0, 1, 2, 3, 4, 5, 6, 7 … (39) | not exposed |
| 0xD19C | ? | Y | 0 | 0, 1 | not exposed |
| 0xD1A2 | LiveViewStatus |  | 0 | 0, 1 | read-only |
| 0xD1A4 | LiveViewProhibitCondition |  | 0 |  | read-only |
| 0xD1A6 | LiveViewSelector |  | 0 | 0, 1 | **Exposed** (selector) |
| 0xD1A8 | MovieShutterSpeed |  | 65596 | 73536, 71936, 70536, 69536, 68736, 68036, 67536, 67136 … (22) | **Exposed** (m_shutter) |
| 0xD1A9 | MovieFNumber |  | 0 | 0 | **Exposed** (m_aperture) |
| 0xD1AA | MovieISO | Y | 100 | 100, 125, 160, 200, 250, 320, 400, 500 … (32) | **Exposed** (m_iso) |
| 0xD1AB | MovieExposureBiasCompensation |  | 0 | -3000, -2666, -2333, -2000, -1666, -1333, -1000, -666 … (19) | **Exposed** (m_ev) |
| 0xD1AC | LiveViewMovieMode | Y | 2 | 1, 2, 3 | not exposed |
| 0xD1AD | LiveViewPhotography | Y | 0 | 0, 1 | not exposed |
| 0xD1AF | MovieExposureMeteringMode | Y | 3 | 2, 3, 32784 | **Exposed** (m_metering) |
| 0xD1B0 | ExposureDisplayStatus |  | 0 | 0, 1, 2, 3 | read-only |
| 0xD1B1 | ExposureIndicateStatus |  | 0 | -60, -59, -58, -57, -56, -55, -54, -53 … (121) | read-only |
| 0xD1B2 | InfoDispErrStatus |  | 0 | 0, 1 | read-only |
| 0xD1B3 | ExposureIndicateLightup |  | 1 | 0, 1 | read-only |
| 0xD1B4 | ContinousShootingCount |  | 15 | 0, 1, 2, 3, 4, 5, 6, 7 … (361) | read-only |
| 0xD1B7 | MovieRecFrameCount |  | 15 | 0, 1, 2, 3, 4, 5, 6, 7 … (51) | read-only |
| 0xD1B8 | CameraLiveViewStatus |  | 1 | 0, 1 | read-only |
| 0xD1B9 | DetectionPeaking | Y | 0 | 0, 1, 2, 3 | not exposed |
| 0xD1BB | LiveViewImageStatus |  | 0 | 0, 1 | read-only |
| 0xD1BC | LiveViewImageCompression | Y | 0 | 0, 1, 2, 3, 4, 5 | **Exposed** (lv_compression) |
| 0xD1BD | LiveViewZoomArea | Y | 0 | 0, 512, 1024, 2048 | not exposed |
| 0xD1DE | ExternalRecordingControl | Y | 0 | 0, 1 | not exposed |
| 0xD1DF | HighlightBrightness | Y | 248 | 180, 191, 202, 213, 224, 235, 248, 255 | not exposed |
| 0xD1E2 | SBWirelessMode |  | 0 |  | read-only |
| 0xD1E3 | SBWirelessMultipleFlashMode |  | 0 |  | read-only |
| 0xD1E4 | SBUsableGroup |  | 0 |  | read-only |
| 0xD1E5 | WirelessCLSEntryMode |  | 0 | 0, 1 | read-only |
| 0xD1E6 | SBPINCode |  | 0 |  | read-only |
| 0xD1E7 | RadioMultipleFlashChannel |  | 0 |  | read-only |
| 0xD1E8 | OpticalMultipleFlashChannel |  | 255 | 255 | read-only |
| 0xD1E9 | FlashRangeDisplay |  | 0 | 0, 1 | read-only |
| 0xD1EA | AllTestFiringDisable |  | 1 |  | read-only |
| 0xD1EC | SBSettingMemberLock | Y | 0 | 0, 1 | not exposed |
| 0xD1ED | SBIntegrationFlashReady |  | 0 | 0, 1 | read-only |
| 0xD1F0 | ApplicationMode | Y | 0 | 0, 1 | not exposed |
| 0xD1F1 | ExposureRemaining |  | 5686 |  | **Exposed** (remaining) |
| 0xD1F4 | ISOAutoShutterCorrectionTime | Y | 0 | -2, -1, 0, 1, 2 | not exposed |
| 0xD1F8 | MovieAfAreaMode | Y | 32785 | 32784, 32785, 32792, 32793 | **Exposed** (m_af_area) |
| 0xD1F9 | MovieVibrationReduction | Y | 100 | 0, 1, 2, 100 | **Exposed** (m_vr) |
| 0xD1FA | MovieFocusMode | Y | 2 | 0, 1, 2, 4 | **Exposed** (m_focus) |
| 0xD1FB | RecordTimeCodes | Y | 0 | 0, 1, 2 | not exposed |
| 0xD1FC | CountUpMethod |  | 0 | 0, 1 | read-only |
| 0xD1FD | TimeCodeOrigin |  | list[5] |  | read-only |
| 0xD1FE | DropFrame |  | 1 | 0, 1 | read-only |
| 0xD200 | ActivePicCtrlItem | Y | 8 | 1, 2, 3, 4, 5, 6, 7, 8 … (37) | **Exposed** (picture) |
| 0xD20D | ElectronicFrontCurtainShutter | Y | 2 | 0, 1, 2 | not exposed |
| 0xD20E | MovieResetShootingMenu | Y | 0 | 0, 1 | not exposed |
| 0xD20F | MovieCaptureAreaCrop | Y | 0 | 0, 1 | not exposed |
| 0xD211 | MovieWbAutoType | Y | 0 | 0, 1, 2 | not exposed |
| 0xD212 | MovieWbTuneAuto | Y | 612 |  | not exposed |
| 0xD213 | MovieWbTuneIncandescent | Y | 612 |  | not exposed |
| 0xD214 | MovieWbFlourescentType | Y | 3 | 0, 1, 2, 3, 4, 5, 6 | not exposed |
| 0xD215 | MovieWbTuneFlourescent | Y | 612 |  | not exposed |
| 0xD216 | MovieWbTuneSunny | Y | 612 |  | not exposed |
| 0xD218 | MovieWbTuneCloudy | Y | 612 |  | not exposed |
| 0xD219 | MovieWbTuneShade | Y | 612 |  | not exposed |
| 0xD21A | MovieWbColorTemp | Y | 5000 |  | not exposed |
| 0xD21B | MovieWbTuneColorTemp | Y | 24 | 0, 1, 2, 3, 4, 5, 6, 7 … (49) | not exposed |
| 0xD21C | MovieWbPresetData0 | Y | 1 | 1, 2, 3, 4, 5, 6 | not exposed |
| 0xD21D | MovieWbPresetDataComment1 | Y |                          ... |  | not exposed |
| 0xD21E | MovieWbPresetDataComment2 | Y |                          ... |  | not exposed |
| 0xD21F | MovieWbPresetDataComment3 | Y |                          ... |  | not exposed |
| 0xD220 | MovieWbPresetDataComment4 | Y |                          ... |  | not exposed |
| 0xD221 | MovieWbPresetDataComment5 | Y |                          ... |  | not exposed |
| 0xD222 | MovieWbPresetDataComment6 | Y |                          ... |  | not exposed |
| 0xD223 | MovieWbPresetDataValue1 |  | 231738032 |  | read-only |
| 0xD224 | MovieWbPresetDataValue2 |  | 231738032 |  | read-only |
| 0xD225 | MovieWbPresetDataValue3 |  | 231738032 |  | read-only |
| 0xD226 | MovieWbPresetDataValue4 |  | 231738032 |  | read-only |
| 0xD227 | MovieWbPresetDataValue5 |  | 231738032 |  | read-only |
| 0xD228 | MovieWbPresetDataValue6 |  | 231738032 |  | read-only |
| 0xD229 | MovieWbTunePreset1 | Y | 612 |  | not exposed |
| 0xD22A | MovieWbTunePreset2 | Y | 612 |  | not exposed |
| 0xD22B | MovieWbTunePreset3 | Y | 612 |  | not exposed |
| 0xD22C | MovieWbTunePreset4 | Y | 612 |  | not exposed |
| 0xD22D | MovieWbTunePreset5 | Y | 612 |  | not exposed |
| 0xD22E | MovieWbTunePreset6 | Y | 612 |  | not exposed |
| 0xD22F | MovieWbPresetProtect1 | Y | 0 | 0, 1 | not exposed |
| 0xD230 | MovieWbPresetProtect2 | Y | 0 | 0, 1 | not exposed |
| 0xD231 | MovieWbPresetProtect3 | Y | 0 | 0, 1 | not exposed |
| 0xD232 | MovieWbPresetProtect4 | Y | 0 | 0, 1 | not exposed |
| 0xD233 | MovieWbPresetProtect5 | Y | 0 | 0, 1 | not exposed |
| 0xD234 | MovieWbPresetProtect6 | Y | 0 | 0, 1 | not exposed |
| 0xD235 | MovieWhiteBalanceReset | Y | 0 | 0, 1 | not exposed |
| 0xD236 | MovieNrHighISO | Y | 2 | 0, 1, 2, 3 | not exposed |
| 0xD237 | MovieActivePicCtrlItem | Y | 100 | 1, 2, 3, 4, 5, 6, 7, 8 … (38) | **Exposed** (m_picture) |
| 0xD239 | ExposureBaseCompHighlight | Y | 0 | -6, -5, -4, -3, -2, -1, 0, 1 … (13) | not exposed |
| 0xD23A | MovieWhiteBalance | Y | 32789 | 2, 4, 5, 6, 32784, 32785, 32786, 32787 … (10) | **Exposed** (m_wb) |
| 0xD23B | MovieActiveDLighting | Y | 0 | 0, 1, 2, 3, 4, 5 | **Exposed** (movie_adl) |
| 0xD23C | MovieWbTuneNatural | Y | 612 |  | not exposed |
| 0xD23D | MovieAttenuator | Y | 0 | 0, 1 | not exposed |
| 0xD23E | MovieVignetteControl | Y | 2 | 0, 1, 2, 3, 100 | not exposed |
| 0xD23F | MovieDiffractionCompensation | Y | 1 | 0, 1 | not exposed |
| 0xD303 | UseDeviceStageFlag |  | 1 |  | read-only |
| 0xD314 | ElectronicVR | Y | 0 | 0, 1 | not exposed |
| 0xD406 | ? | Y | Windows/6.0.5330.0 MTPCla... |  | not exposed |
| 0xD407 | ? |  | 1 |  | read-only |
