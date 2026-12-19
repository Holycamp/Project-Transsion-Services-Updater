// Pure 64-bit Android AIDL IHealth (v3) HAL for MT6891 (CK8nB) & MT6893 (CK8n)
// Replaces legacy HIDL android.hardware.health@2.1-service
// Talks directly to Linux /sys/class/power_supply/* nodes (zero proprietary blobs).

use rsbinder::*;
use std::fs;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const HEALTH_DESC: &str = "android.hardware.health.IHealth";
const HEALTH_SERVICE: &str = "android.hardware.health.IHealth/default";

// Standard AIDL IHealth transaction codes (android.hardware.health.IHealth v3)
const TX_REGISTER_CALLBACK: u32 = 1;
const TX_UNREGISTER_CALLBACK: u32 = 2;
const TX_UPDATE: u32 = 3;
const TX_GET_CHARGE_COUNTER_UAH: u32 = 4;
const TX_GET_CURRENT_NOW_UA: u32 = 5;
const TX_GET_CURRENT_AVG_UA: u32 = 6;
const TX_GET_CAPACITY: u32 = 7;
const TX_GET_ENERGY_COUNTER_NWH: u32 = 8;
const TX_GET_CHARGE_STATUS: u32 = 9;
const TX_GET_STORAGE_INFO: u32 = 10;
const TX_GET_DISK_STATS: u32 = 11;
const TX_GET_HEALTH_INFO: u32 = 12;
const TX_SET_CHARGING_POLICY: u32 = 13;
const TX_GET_CHARGING_POLICY: u32 = 14;
const TX_GET_BATTERY_HEALTH_DATA: u32 = 15;

fn read_str(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_i32(path: &str, default: i32) -> i32 {
    read_str(path).and_then(|s| s.parse::<i32>().ok()).unwrap_or(default)
}

fn read_i64(path: &str, default: i64) -> i64 {
    read_str(path).and_then(|s| s.parse::<i64>().ok()).unwrap_or(default)
}

fn read_bool_online(paths: &[&str]) -> bool {
    for p in paths {
        if read_i32(p, 0) > 0 {
            return true;
        }
    }
    false
}

fn map_status(s: &str) -> i32 {
    match s {
        "Charging" => 2,
        "Discharging" => 3,
        "Not charging" => 4,
        "Full" => 5,
        _ => 1, // UNKNOWN
    }
}

fn map_health(s: &str) -> i32 {
    match s {
        "Good" => 2,
        "Overheat" => 3,
        "Dead" => 4,
        "Over voltage" => 5,
        "Unspecified failure" => 6,
        "Cold" => 7,
        _ => 1, // UNKNOWN
    }
}

struct HealthSnapshot {
    ac_online: bool,
    usb_online: bool,
    wireless_online: bool,
    max_charging_current_ua: i32,
    max_charging_voltage_uv: i32,
    battery_status: i32,
    battery_health: i32,
    battery_present: bool,
    battery_level: i32,
    battery_voltage_mv: i32,
    battery_temp_tenths_c: i32,
    battery_current_ua: i32,
    battery_cycle_count: i32,
    battery_full_charge_uah: i32,
    battery_charge_counter_uah: i32,
    battery_design_uah: i32,
    battery_tech: String,
    charging_state: i32,
    charging_policy: i32,
}

impl HealthSnapshot {
    fn sample(policy: i32) -> Self {
        let ac_online = read_bool_online(&[
            "/sys/class/power_supply/ac/online",
            "/sys/class/power_supply/mtk-master-charger/online",
        ]);
        let usb_online = read_bool_online(&[
            "/sys/class/power_supply/usb/online",
            "/sys/class/power_supply/charger/online",
        ]);
        let status_str = read_str("/sys/class/power_supply/battery/status").unwrap_or_default();
        let health_str = read_str("/sys/class/power_supply/battery/health").unwrap_or_default();
        let battery_status = map_status(&status_str);
        let battery_health = map_health(&health_str);
        let battery_present = read_i32("/sys/class/power_supply/battery/present", 1) != 0;
        let battery_level = read_i32("/sys/class/power_supply/battery/capacity", 50).clamp(0, 100);

        let v_raw = read_i32("/sys/class/power_supply/battery/voltage_now", 4000000);
        let battery_voltage_mv = if v_raw > 10000 { v_raw / 1000 } else { v_raw };

        let battery_temp_tenths_c = read_i32("/sys/class/power_supply/battery/temp", 300);
        let battery_current_ua = read_i32("/sys/class/power_supply/battery/current_now", 0);

        let cycle = read_i32("/sys/class/power_supply/tran-auto-test/bat_cycle", -1);
        let battery_cycle_count = if cycle >= 0 {
            cycle
        } else {
            read_i32("/sys/class/power_supply/battery/cycle_count", 0)
        };

        let full_raw = read_i32("/sys/class/power_supply/battery/charge_full", 5000000);
        let battery_full_charge_uah = if full_raw > 0 && full_raw < 20000 { full_raw * 1000 } else { full_raw };
        let design_raw = read_i32("/sys/class/power_supply/battery/charge_full_design", 5000000);
        let battery_design_uah = if design_raw > 0 && design_raw < 20000 { design_raw * 1000 } else { design_raw };

        let counter_raw = read_i32("/sys/class/power_supply/battery/charge_counter", -1);
        let battery_charge_counter_uah = if counter_raw >= 0 {
            counter_raw
        } else {
            (battery_full_charge_uah as i64 * battery_level as i64 / 100) as i32
        };

        let battery_tech = read_str("/sys/class/power_supply/battery/technology")
            .unwrap_or_else(|| "Li-ion".to_string());

        let charging_state = if battery_status == 2 { 1 } else { 0 };

        Self {
            ac_online,
            usb_online,
            wireless_online: false,
            max_charging_current_ua: read_i32("/sys/class/power_supply/usb/current_max", 3000000),
            max_charging_voltage_uv: read_i32("/sys/class/power_supply/usb/voltage_max", 11000000),
            battery_status,
            battery_health,
            battery_present,
            battery_level,
            battery_voltage_mv,
            battery_temp_tenths_c,
            battery_current_ua,
            battery_cycle_count,
            battery_full_charge_uah,
            battery_charge_counter_uah,
            battery_design_uah,
            battery_tech,
            charging_state,
            charging_policy: policy,
        }
    }
}

struct HealthService {
    policy: Mutex<i32>,
}

impl Interface for HealthService {}

impl Remotable for HealthService {
    fn descriptor() -> &'static str {
        HEALTH_DESC
    }

    fn on_transact(&self, code: TransactionCode, _reader: &mut Parcel, reply: &mut Parcel) -> Result<()> {
        let pol = *self.policy.lock().unwrap();
        let snap = HealthSnapshot::sample(pol);

        match code {
            TX_GET_CHARGE_COUNTER_UAH => {
                reply.write(&0i32)?;
                reply.write(&snap.battery_charge_counter_uah)?;
                Ok(())
            }
            TX_GET_CURRENT_NOW_UA | TX_GET_CURRENT_AVG_UA => {
                reply.write(&0i32)?;
                reply.write(&snap.battery_current_ua)?;
                Ok(())
            }
            TX_GET_CAPACITY => {
                reply.write(&0i32)?;
                reply.write(&snap.battery_level)?;
                Ok(())
            }
            TX_GET_ENERGY_COUNTER_NWH => {
                let nwh = (snap.battery_charge_counter_uah as i64) * (snap.battery_voltage_mv as i64);
                reply.write(&0i32)?;
                reply.write(&nwh)?;
                Ok(())
            }
            TX_GET_CHARGE_STATUS => {
                reply.write(&0i32)?;
                reply.write(&snap.battery_status)?;
                Ok(())
            }
            TX_GET_CHARGING_POLICY => {
                reply.write(&0i32)?;
                reply.write(&snap.charging_policy)?;
                Ok(())
            }
            TX_UPDATE | TX_REGISTER_CALLBACK | TX_UNREGISTER_CALLBACK | TX_SET_CHARGING_POLICY => {
                reply.write(&0i32)?;
                Ok(())
            }
            TX_GET_STORAGE_INFO | TX_GET_DISK_STATS => {
                reply.write(&0i32)?;
                reply.write(&0i32)?; // empty array
                Ok(())
            }
            TX_GET_BATTERY_HEALTH_DATA => {
                // Parcelable BatteryHealthData (stability parcelable)
                reply.write(&0i32)?;
                reply.write(&1i32)?; // non-null
                let start = reply.get_data_position();
                reply.write(&0i32)?; // size placeholder
                reply.write(&0i64)?; // batteryManufacturingDateSeconds
                reply.write(&0i64)?; // batteryFirstUsageSeconds
                reply.write(&snap.charging_policy)?;
                reply.write(&snap.charging_state)?;
                let soh = if snap.battery_design_uah > 0 {
                    ((snap.battery_full_charge_uah as i64 * 100) / snap.battery_design_uah as i64).clamp(1, 100) as i32
                } else {
                    100
                };
                reply.write(&soh)?; // batteryStateOfHealth
                reply.write(&String::new())?; // batterySerialNumber
                reply.write(&0i32)?; // batteryPartStatus (UNSUPPORTED)
                let end = reply.get_data_position();
                reply.set_data_position(start);
                reply.write(&((end - start) as i32))?;
                reply.set_data_position(end);
                Ok(())
            }
            TX_GET_HEALTH_INFO => {
                reply.write(&0i32)?;
                reply.write(&1i32)?; // non-null HealthInfo
                let start = reply.get_data_position();
                reply.write(&0i32)?; // parcelable size placeholder
                reply.write(&snap.ac_online)?;
                reply.write(&snap.usb_online)?;
                reply.write(&snap.wireless_online)?;
                reply.write(&false)?; // dockOnline
                reply.write(&snap.max_charging_current_ua)?;
                reply.write(&snap.max_charging_voltage_uv)?;
                reply.write(&snap.battery_status)?;
                reply.write(&snap.battery_health)?;
                reply.write(&snap.battery_present)?;
                reply.write(&snap.battery_level)?;
                reply.write(&snap.battery_voltage_mv)?;
                reply.write(&snap.battery_temp_tenths_c)?;
                reply.write(&snap.battery_current_ua)?;
                reply.write(&snap.battery_cycle_count)?;
                reply.write(&snap.battery_full_charge_uah)?;
                reply.write(&snap.battery_charge_counter_uah)?;
                reply.write(&snap.battery_tech)?;
                reply.write(&snap.battery_current_ua)?; // batteryCurrentAverageMicroamps
                reply.write(&0i32)?; // diskStats[] empty
                reply.write(&0i32)?; // storageInfos[] empty
                reply.write(&0i32)?; // batteryCapacityLevel (UNKNOWN)
                reply.write(&-1i64)?; // batteryChargeTimeToFullNowSeconds
                reply.write(&snap.battery_design_uah)?;
                reply.write(&snap.charging_state)?;
                reply.write(&snap.charging_policy)?;
                reply.write(&0i32)?; // batteryHealthData null
                let end = reply.get_data_position();
                reply.set_data_position(start);
                reply.write(&((end - start) as i32))?;
                reply.set_data_position(end);
                Ok(())
            }
            _ => Err(StatusCode::UnknownTransaction),
        }
    }
}

fn main() {
    ProcessState::init_default();
    let svc = Binder::new(HealthService {
        policy: Mutex::new(1), // DEFAULT
    });
    if let Err(e) = hub::add_service(HEALTH_SERVICE, svc.as_binder()) {
        eprintln!("Failed to register {}: {:?}", HEALTH_SERVICE, e);
        std::process::exit(1);
    }
    ProcessState::start_thread_pool();
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}
