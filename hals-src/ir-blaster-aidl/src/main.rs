use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use rsbinder::{
    Binder, ExceptionCode, Interface, Parcel, ProcessState, Remotable, ServiceManager, Status,
    StatusCode, TransactionCode,
};

const DESCRIPTOR: &str = "android.hardware.ir.IConsumerIr";
const TX_GET_CARRIER_FREQS: TransactionCode = 1;
const TX_TRANSMIT: TransactionCode = 2;

// Standard Linux LIRC ioctl: _IOW('i', 0x13, __u32) = 0x40046913
const LIRC_SET_SEND_CARRIER: libc::c_ulong = 0x40046913;
// Legacy MTK /dev/irtx ioctl: _IOW('i', 101, int) = 0x40046965
const MTK_IRTX_SET_CARRIER: libc::c_ulong = 0x40046965;

struct ConsumerIrHal;

impl Interface for ConsumerIrHal {}

impl ConsumerIrHal {
    fn open_ir_device() -> Option<(std::fs::File, bool)> {
        for p in ["/dev/lirc0", "/dev/lirc1"] {
            if Path::new(p).exists() {
                if let Ok(f) = OpenOptions::new().read(true).write(true).open(p) {
                    return Some((f, true));
                }
            }
        }
        if Path::new("/dev/irtx").exists() {
            if let Ok(f) = OpenOptions::new().read(true).write(true).open("/dev/irtx") {
                return Some((f, false));
            }
        }
        None
    }

    fn do_transmit(carrier_freq_hz: i32, pattern: &[i32]) -> Result<(), Status> {
        if carrier_freq_hz < 10000 || carrier_freq_hz > 100000 || pattern.is_empty() {
            return Err(Status::new_exception(ExceptionCode::IllegalArgument, None));
        }
        let (mut file, is_lirc) = match Self::open_ir_device() {
            Some(v) => v,
            None => return Err(Status::new_exception(ExceptionCode::UnsupportedOperation, None)),
        };

        let mut freq: u32 = carrier_freq_hz as u32;
        let ioctl_cmd = if is_lirc { LIRC_SET_SEND_CARRIER } else { MTK_IRTX_SET_CARRIER };
        unsafe {
            libc::ioctl(file.as_raw_fd(), ioctl_cmd as _, &mut freq as *mut u32);
        }

        // LIRC expects an odd number of u32 microsecond pulse/space durations
        let mut buf: Vec<u8> = Vec::with_capacity((pattern.len() + 1) * 4);
        for &us in pattern {
            let val: u32 = if us > 0 { us as u32 } else { 1 };
            buf.extend_from_slice(&val.to_ne_bytes());
        }
        if is_lirc && (pattern.len() % 2 == 0) {
            // Drop trailing space if even count for strict LIRC drivers
            buf.truncate((pattern.len() - 1) * 4);
        }

        file.write_all(&buf)
            .map_err(|_| Status::new_exception(ExceptionCode::ServiceSpecific, None))?;
        Ok(())
    }
}

impl Remotable for ConsumerIrHal {
    fn descriptor() -> &'static str {
        DESCRIPTOR
    }

    fn on_transact(
        &self,
        code: TransactionCode,
        reader: &mut Parcel,
        reply: &mut Parcel,
    ) -> rsbinder::Result<()> {
        match code {
            TX_GET_CARRIER_FREQS => {
                // Return 1 ConsumerIrFreqRange { minHz: 30000, maxHz: 60000 }
                reply.write(&Status::ok())?;
                reply.write(&1i32)?; // array length = 1
                reply.write(&1i32)?; // non-null parcelable
                // Parcelable header size + payload (2 x i32 = 8 bytes)
                reply.write(&12i32)?;
                reply.write(&30000i32)?;
                reply.write(&60000i32)?;
                Ok(())
            }
            TX_TRANSMIT => {
                let freq: i32 = reader.read()?;
                let pattern: Vec<i32> = reader.read()?;
                match Self::do_transmit(freq, &pattern) {
                    Ok(()) => reply.write(&Status::ok())?,
                    Err(st) => reply.write(&st)?,
                }
                Ok(())
            }
            _ => Err(StatusCode::UnknownTransaction),
        }
    }
}

fn main() {
    ProcessState::init_default();
    ProcessState::start_thread_pool();
    let hal = Binder::new(ConsumerIrHal);
    let _ = ServiceManager::add_service("android.hardware.ir.IConsumerIr/default", hal.as_binder());
    ProcessState::join_thread_pool();
}
