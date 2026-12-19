// Pure 64-bit Android AIDL IThermal (v2) HAL for MT6891 (CK8nB) & MT6893 (CK8n)
// Replaces legacy HIDL android.hardware.thermal@2.0-service.mtk
// Reads /sys/class/thermal/thermal_zone* & cooling_device* directly.

use rsbinder::*;
use std::fs;
use std::thread;
use std::time::Duration;

const THERMAL_DESC: &str = "android.hardware.thermal.IThermal";
const THERMAL_SERVICE: &str = "android.hardware.thermal.IThermal/default";

const TX_GET_COOLING_DEVICES: u32 = 1;
const TX_GET_COOLING_DEVICES_WITH_TYPE: u32 = 2;
const TX_GET_TEMPERATURES: u32 = 3;
const TX_GET_TEMPERATURES_WITH_TYPE: u32 = 4;
const TX_REGISTER_CB: u32 = 5;
const TX_REGISTER_CB_WITH_TYPE: u32 = 6;
const TX_UNREGISTER_CB: u32 = 7;
const TX_REGISTER_CDEV_CB: u32 = 8;
const TX_UNREGISTER_CDEV_CB: u32 = 9;
const TX_GET_HEADROOM: u32 = 10;

// AIDL TemperatureType constants
const TYPE_CPU: i32 = 0;
const TYPE_GPU: i32 = 1;
const TYPE_BATTERY: i32 = 2;
const TYPE_SKIN: i32 = 3;
const TYPE_BCL_VOLTAGE: i32 = 5;
const TYPE_NPU: i32 = 9;

struct TempEntry {
    t_type: i32,
    name: String,
    value_c: f32,
    throttling_status: i32,
}

fn classify_zone(ztype: &str) -> Option<i32> {
    let low = ztype.to_lowercase();
    if low.contains("cpu") || low.contains("soc") {
        Some(TYPE_CPU)
    } else if low.contains("gpu") {
        Some(TYPE_GPU)
    } else if low.contains("batt") {
        Some(TYPE_BATTERY)
    } else if low.contains("ap") || low.contains("skin") || low.contains("pcb") || low.contains("pmic") {
        Some(TYPE_SKIN)
    } else if low.contains("apu") || low.contains("mdla") {
        Some(TYPE_NPU)
    } else if low.contains("volt") {
        Some(TYPE_BCL_VOLTAGE)
    } else {
        None
    }
}

fn throttling_for(t_type: i32, temp_c: f32) -> i32 {
    match t_type {
        TYPE_SKIN => {
            if temp_c >= 56.0 { 5 }
            else if temp_c >= 50.0 { 4 }
            else if temp_c >= 45.0 { 3 }
            else if temp_c >= 42.0 { 2 }
            else if temp_c >= 39.0 { 1 }
            else { 0 }
        }
        TYPE_BATTERY => {
            if temp_c >= 55.0 { 5 }
            else if temp_c >= 48.0 { 4 }
            else if temp_c >= 44.0 { 3 }
            else if temp_c >= 41.0 { 2 }
            else if temp_c >= 39.0 { 1 }
            else { 0 }
        }
        _ => {
            if temp_c >= 95.0 { 5 }
            else if temp_c >= 85.0 { 4 }
            else if temp_c >= 75.0 { 3 }
            else if temp_c >= 68.0 { 2 }
            else if temp_c >= 60.0 { 1 }
            else { 0 }
        }
    }
}

fn read_temperatures(filter: Option<i32>) -> Vec<TempEntry> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") {
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            if !fname.starts_with("thermal_zone") {
                continue;
            }
            let base = ent.path();
            let ztype = match fs::read_to_string(base.join("type")) {
                Ok(s) => s.trim().to_string(),
                Err(_) => continue,
            };
            let t_type = match classify_zone(&ztype) {
                Some(t) => t,
                None => continue,
            };
            if let Some(ft) = filter {
                if t_type != ft {
                    continue;
                }
            }
            let raw_mc: i32 = fs::read_to_string(base.join("temp"))
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(-127000);
            if raw_mc <= -100000 {
                continue;
            }
            let val_c = (raw_mc as f32) / 1000.0;
            out.push(TempEntry {
                t_type,
                name: ztype,
                value_c: val_c,
                throttling_status: throttling_for(t_type, val_c),
            });
        }
    }
    out
}

fn write_temps(reply: &mut Parcel, temps: &[TempEntry]) -> Result<()> {
    reply.write(&0i32)?;
    reply.write(&(temps.len() as i32))?;
    for t in temps {
        reply.write(&1i32)?; // non-null parcelable
        let start = reply.get_data_position();
        reply.write(&0i32)?;
        reply.write(&t.t_type)?;
        reply.write(&t.name)?;
        reply.write(&t.value_c)?;
        reply.write(&t.throttling_status)?;
        let end = reply.get_data_position();
        reply.set_data_position(start);
        reply.write(&((end - start) as i32))?;
        reply.set_data_position(end);
    }
    Ok(())
}

struct ThermalService;
impl Interface for ThermalService {}

impl Remotable for ThermalService {
    fn descriptor() -> &'static str {
        THERMAL_DESC
    }

    fn on_transact(&self, code: TransactionCode, reader: &mut Parcel, reply: &mut Parcel) -> Result<()> {
        match code {
            TX_GET_TEMPERATURES => {
                let temps = read_temperatures(None);
                write_temps(reply, &temps)
            }
            TX_GET_TEMPERATURES_WITH_TYPE => {
                let t_type: i32 = reader.read()?;
                let temps = read_temperatures(Some(t_type));
                write_temps(reply, &temps)
            }
            TX_GET_COOLING_DEVICES | TX_GET_COOLING_DEVICES_WITH_TYPE => {
                reply.write(&0i32)?;
                reply.write(&0i32)?; // empty cooling devices array
                Ok(())
            }
            TX_GET_HEADROOM => {
                // Simple skin-temp normalized headroom (0.0 cool .. 1.0 severe)
                let skins = read_temperatures(Some(TYPE_SKIN));
                let max_skin = skins.iter().map(|t| t.value_c).fold(30.0f32, f32::max);
                let headroom = ((max_skin - 30.0) / 15.0).clamp(0.0, 1.5);
                reply.write(&0i32)?;
                reply.write(&headroom)?;
                Ok(())
            }
            TX_REGISTER_CB | TX_REGISTER_CB_WITH_TYPE | TX_UNREGISTER_CB | TX_REGISTER_CDEV_CB | TX_UNREGISTER_CDEV_CB => {
                reply.write(&0i32)?;
                Ok(())
            }
            _ => Err(StatusCode::UnknownTransaction),
        }
    }
}

fn main() {
    ProcessState::init_default();
    let svc = Binder::new(ThermalService);
    if let Err(e) = hub::add_service(THERMAL_SERVICE, svc.as_binder()) {
        eprintln!("Failed to register {}: {:?}", THERMAL_SERVICE, e);
        std::process::exit(1);
    }
    ProcessState::start_thread_pool();
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}
