# Project Transsion Services Updater

Universal vendor modernizer & pure 64-bit AIDL HAL pipeline for **Tecno Camon 20s Pro 5G (`CK8nB`, `MT6891`)** and **Tecno Camon 20 Pro 5G (`CK8n`, `MT6893`)** (Kernel `5.10`, Android 16/17 ROMs).

## What This Repo Contains
- **`vendor-overlay/`**: Hardened `vendor/build.prop` (Play Integrity + SurfaceFlinger/SkiaGL), aligned `odm/etc/build.prop`, fixed `fstab.mt6893`, universal ROM-agnostic `tranperf.rc`, XOS 17.0.0.051 `task_profiles.json`, updated Wi-Fi configs (`rsn_overriding=1`, `p2p_go_vht=1`), XML-validated `manifest.xml` + 15 AIDL VINTF fragments, `DELETE_LIST.txt` (68 verified deletions), and apply scripts (`apply_v6vendor_v5.bat` / `.sh`).
- **`hals-src/`**: Open-source pure 64-bit Rust (`rsbinder`) AIDL HALs:
  - `health-aidl` (`IHealth` v3)
  - `thermal-aidl` (`IThermal` v2)
  - `ir-blaster-aidl` (`IConsumerIr` v1 for `/dev/lirc0` & `/dev/irtx`)
- **`.github/workflows/build-all-hals.yml`**: Cached GitHub Actions CI workflow that compiles all ARM64 AIDL HALs in ~1–2 minutes.
- **`docs/ROADMAP_64BIT.md`**: Exact audit of the 10 remaining 32-bit `MT6893` vendor binaries blocking `/vendor/lib` removal.

## Quick Apply (Prebuilt XOS 17.0.0.051 Binary Pack)
Download `v6vendor_XOS17_AIDL_Upgrade_v5.zip` (Releases), extract your stock `v6vendor.img`, and run:
- **Windows (MIO-KITCHEN):** `apply_v6vendor_v5.bat "C:\path\to\extracted\vendor"`
- **Linux / Termux:** `bash apply_v6vendor_v5.sh /path/to/extracted/vendor`
