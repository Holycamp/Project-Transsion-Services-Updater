# Pure 64-Bit Vendor Roadmap (`MT6891` / `MT6893`)

After applying `v6vendor_XOS17_AIDL_Upgrade_v5.zip`:
- **15 AIDL HALs** are pure 64-bit ELF64 (12 upgraded from HIDL + 3 refreshed).
- **68 obsolete/bloat/HIDL files** (including 6 32-bit junk binaries) are removed.

## Remaining 10 32-Bit Blockers (Why `/vendor/lib` Must Stay For Now)
| Binary | Role | Pure 64-Bit Path |
| --- | --- | --- |
| `bin/hw/android.hardware.audio.service.mediatek` | Stock MT6893 Audio HAL | Needs 64-bit MT6893-compatible `audio.primary.mt6893.so` + DSP libs |
| `bin/hw/android.hardware.media.c2@1.2-mediatek` | 32-bit Codec2 | Test disabling 32-bit C2 once all 32-bit media clients are gone (`c2@1.2-mediatek-64b` is already present) |
| `bin/hw/android.hardware.cas@1.2-service-lazy` | 32-bit CAS DRM | Replace with 64-bit AOSP `android.hardware.cas-service` (AIDL) |
| `bin/fuelgauged` | MTK battery fuel gauge | Needs MT6893-compatible 64-bit `fuelgauged` matching kernel `mtk_gauge` ioctls |
| `bin/thermal_manager` & `bin/thermalloadalgod` | MTK thermal daemons | Replaceable once `thermal_core` / kernel thermal zones fully cover MT6893 |
| `bin/gsm0710muxd`, `bin/rcs_volte_stack`, `bin/volte_rcs_ua` | Modem mux & VoLTE/RCS | Needs 64-bit MT6893 RIL/MD1IMG-matched binaries |
| `bin/v3avpud` | APU daemon | Needs 64-bit MT6893 APU driver match or safe disable if unused |
