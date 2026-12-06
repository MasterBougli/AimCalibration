#[derive(Debug, Clone)]
pub struct Reading {
    pub device: String,
    pub x: u16,
    pub y: Option<u16>,
}

#[derive(Default)]
pub struct Scan {
    pub readings: Vec<Reading>,
    pub unavailable: Vec<String>,
}

#[cfg(not(windows))]
pub fn scan() -> Scan {
    Scan::default()
}

#[cfg(windows)]
pub use windows::scan;

#[cfg(windows)]
mod windows {
    use super::{Reading, Scan};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::IO::*,
    };

    fn valid(value: u16) -> Option<u16> {
        (50..=64000).contains(&value).then_some(value)
    }

    fn interfaces() -> Vec<Vec<u16>> {
        // All buffers below are sized in UTF-16 code units, including terminators.
        unsafe {
            let mut guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut guid);
            for _ in 0..3 {
                let mut size = 0;
                if CM_Get_Device_Interface_List_SizeW(&mut size, &guid, null(), 0) != CR_SUCCESS
                    || size == 0
                {
                    break;
                }
                let mut buf = vec![0; size as usize];
                match CM_Get_Device_Interface_ListW(&guid, null(), buf.as_mut_ptr(), size, 0) {
                    CR_SUCCESS => {
                        return buf
                            .split(|&v| v == 0)
                            .take_while(|p| !p.is_empty())
                            .map(|p| p.iter().copied().chain([0]).collect())
                            .collect();
                    }
                    CR_BUFFER_SMALL => continue,
                    _ => break,
                }
            }
        }
        Vec::new()
    }

    struct Port {
        file: OwnedHandle,
        caps: HIDP_CAPS,
    }

    impl Port {
        fn open(path: &[u16], access: u32) -> std::io::Result<Self> {
            unsafe {
                let h = CreateFileW(
                    path.as_ptr(),
                    access,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    null_mut(),
                );
                if h == INVALID_HANDLE_VALUE {
                    return Err(std::io::Error::last_os_error());
                }
                let file = OwnedHandle::from_raw_handle(h);
                let mut data = 0;
                if !HidD_GetPreparsedData(h, &mut data) {
                    return Err(std::io::Error::last_os_error());
                }
                let mut caps = HIDP_CAPS::default();
                let status = HidP_GetCaps(data, &mut caps);
                HidD_FreePreparsedData(data);
                if status == HIDP_STATUS_SUCCESS {
                    Ok(Self { file, caps })
                } else {
                    Err(std::io::Error::other("Descripteur HID indisponible"))
                }
            }
        }

        fn name(&self) -> Option<String> {
            let mut buf = [0u16; 128];
            if !unsafe {
                HidD_GetProductString(self.file.as_raw_handle(), buf.as_mut_ptr().cast(), 256)
            } {
                return None;
            }
            let name = String::from_utf16_lossy(
                &buf[..buf.iter().position(|&n| n == 0).unwrap_or(buf.len())],
            );
            (!name.trim().is_empty()).then_some(name)
        }

        fn transfer(&self, buf: &mut [u8], write: bool, ms: u32) -> Option<usize> {
            // Only one pending transfer per handle. Drain cancellation before releasing either buffer.
            unsafe {
                let h = self.file.as_raw_handle();
                let mut ov = OVERLAPPED::default();
                let mut used = 0;
                let ok = if write {
                    WriteFile(h, buf.as_ptr(), buf.len() as u32, &mut used, &mut ov)
                } else {
                    ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, &mut used, &mut ov)
                };
                if ok == 0 {
                    if GetLastError() != ERROR_IO_PENDING {
                        return None;
                    }
                    if GetOverlappedResultEx(h, &ov, &mut used, ms, 0) == 0 {
                        CancelIoEx(h, &ov);
                        GetOverlappedResult(h, &ov, &mut used, 1);
                        return None;
                    }
                }
                Some(used as usize)
            }
        }

        fn request(&self, prefix: &[u8], matches: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
            let mut out = vec![0; self.caps.OutputReportByteLength as usize];
            out.get_mut(..prefix.len())?.copy_from_slice(prefix);
            if self.transfer(&mut out, true, 180)? != out.len() {
                return None;
            }
            let end = Instant::now() + Duration::from_millis(180);
            while Instant::now() < end {
                let mut input = vec![0; self.caps.InputReportByteLength as usize];
                let n = self.transfer(
                    &mut input,
                    false,
                    end.saturating_duration_since(Instant::now()).as_millis() as u32,
                )?;
                input.truncate(n);
                if matches(&input) {
                    return Some(input);
                }
            }
            None
        }
    }

    fn logi(port: &Port, slot: u8) -> Option<(u16, Option<u16>)> {
        let report = if port.caps.OutputReportByteLength == 20 {
            0x11
        } else {
            0x10
        };
        let ask = |feature: u8, function: u8, args: [u8; 3]| {
            let head = [
                report,
                slot,
                feature,
                function | 0x0b,
                args[0],
                args[1],
                args[2],
            ];
            port.request(&head, |r| {
                r.len() >= 7 && matches!(r[0], 0x10 | 0x11) && r[1..4] == head[1..4]
            })
        };
        for (feature, function) in [(0x02, 0x50), (0x01, 0x20)] {
            let Some(root) = ask(0, 0, [0x22, feature, 0]) else {
                continue;
            };
            if root[4] == 0 {
                continue;
            }
            let Some(r) = ask(root[4], function, [0; 3]) else {
                continue;
            };
            if let Some(value) = logi_reply(&r, feature == 2) {
                return Some(value);
            }
        }
        None
    }

    fn logi_reply(reply: &[u8], extended: bool) -> Option<(u16, Option<u16>)> {
        if *reply.get(4)? != 0 {
            return None;
        }
        let x = valid(u16::from_be_bytes(reply.get(5..7)?.try_into().ok()?))?;
        let y = if extended {
            reply
                .get(9..11)
                .and_then(|b| valid(u16::from_be_bytes([b[0], b[1]])))
        } else {
            None
        };
        Some((x, y))
    }

    fn bragi_pid(pid: u16) -> bool {
        matches!(
            pid,
            0x1b93
                | 0x1bac
                | 0x1b70
                | 0x1b9e
                | 0x1bf0
                | 0x1b79
                | 0x1b7a
                | 0x1b4c
                | 0x2b32
                | 0x1b80
                | 0x1b7e
                | 0x1b5e
                | 0x2b2e
                | 0x1bb5
                | 0x1bd6
                | 0x1bf1
                | 0x2b08
                | 0x1bf2
                | 0x1bb8
                | 0x1bdb
                | 0x2b22
                | 0x1b98
                | 0x1bb2
                | 0x2b28
                | 0x2b29
                | 0x2b25
                | 0x1be3
                | 0x2b03
        )
    }

    fn bragi(port: &Port, pid: u16) -> Option<(u16, Option<u16>)> {
        let property = |id| {
            let r = port.request(&[0, 8, 2, id, 0], |r| {
                r.len() >= 7 && r[0] == 0 && r[2] == 2
            })?;
            (r[3] == 0 && r[6] == 0).then(|| u16::from_le_bytes([r[4], r[5]]))
        };
        // Verify that this endpoint answers a known property before interpreting sensor values.
        if property(0x12)? != pid {
            return None;
        }
        let x = valid(property(0x21)?)?;
        let y = property(0x22).and_then(valid);
        // Une autre application ou le bouton DPI peut changer le palier pendant la lecture.
        if property(0x21)? != x {
            return None;
        }
        Some((x, y))
    }

    fn razer_parameters(pid: u16) -> Option<(u8, u8)> {
        Some(match pid {
            0x0096 | 0x008D | 0x008F | 0x0090 | 0x006C | 0x0062 | 0x0088 | 0x0086 | 0x0085
            | 0x0094 | 0x0095 | 0x00E0 | 0x0099 | 0x0077 | 0x0080 | 0x009C | 0x00A6 | 0x00A5
            | 0x00B2 | 0x009E | 0x009F | 0x00DB | 0x00DA | 0x00B0 | 0x00AF | 0x00B7 | 0x00B6
            | 0x00C3 | 0x00C2 | 0x00C4 | 0x00C5 | 0x00B3 | 0x00AA | 0x00AB | 0x00CB | 0x00CC
            | 0x00CD | 0x00D6 | 0x00D7 | 0x009A | 0x00A1 | 0x00A7 | 0x00A8 | 0x00B4 | 0x00B8
            | 0x00B9 | 0x00D4 | 0x00D3 | 0x00BE | 0x00BF | 0x00E5 | 0x00E6 | 0x00C0 | 0x00C1
            | 0x00DE | 0x00DF | 0x00C8 | 0x00C7 | 0x00D0 | 0x00D1 => (0x1f, 0),
            0x0039 | 0x002F => (0xFF, 1),
            0x0050 | 0x005C | 0x0059 | 0x005A | 0x0060 | 0x006F | 0x0070 | 0x0072 | 0x0073
            | 0x0064 | 0x0065 | 0x0084 | 0x007C | 0x007D | 0x008C => (0x3f, 0),
            0x0024 | 0x0025 | 0x0032 | 0x0034 | 0x003E | 0x003F | 0x0040 | 0x0043 | 0x0044
            | 0x0045 | 0x0046 | 0x0048 | 0x004C | 0x004F | 0x005F | 0x0053 | 0x0054 | 0x005B
            | 0x005E | 0x0067 | 0x006A | 0x006B | 0x006E | 0x0071 | 0x0078 | 0x007A | 0x007B
            | 0x0083 | 0x008A | 0x0091 | 0x0098 | 0x00A3 => (0xFF, 0),
            _ => return None,
        })
    }

    fn checksum(payload: &[u8]) -> u8 {
        payload[2..88].iter().fold(0, |acc, &b| acc ^ b)
    }

    fn razer_reply(r: &[u8; 91], transaction: u8) -> Option<(u16, Option<u16>)> {
        let p = &r[1..];
        if r[0] != 0
            || p[0] != 2
            || p[1] != transaction
            || p[5] < 5
            || p[6..8] != [4, 0x85]
            || p[88] != checksum(p)
        {
            return None;
        }
        Some((
            valid(u16::from_be_bytes([p[9], p[10]]))?,
            Some(valid(u16::from_be_bytes([p[11], p[12]]))?),
        ))
    }

    fn razer(port: &Port, pid: u16) -> Option<(u16, Option<u16>)> {
        let (transaction, storage) = razer_parameters(pid)?;
        let mut report = [0u8; 91];
        let p = &mut report[1..];
        p[1] = transaction;
        p[5..9].copy_from_slice(&[7, 4, 0x85, storage]);
        p[88] = checksum(p);
        let handle = port.file.as_raw_handle();
        if !unsafe { HidD_SetFeature(handle, report.as_mut_ptr().cast(), 91) } {
            return None;
        }
        for _ in 0..3 {
            std::thread::sleep(Duration::from_millis(8));
            report.fill(0);
            if !unsafe { HidD_GetFeature(handle, report.as_mut_ptr().cast(), 91) } {
                break;
            }
            if let Some(dpi) = razer_reply(&report, transaction) {
                return Some(dpi);
            }
        }
        None
    }

    // A mouse may put report 5 and report 4/6 on different Windows collections.
    // Match them by Windows physical device container, never by product name alone.
    fn container(path: &[u16]) -> Option<[u8; 16]> {
        use windows_sys::Win32::Devices::Properties::*;
        let mut instance = [0u16; 512];
        let mut bytes = std::mem::size_of_val(&instance) as u32;
        let mut kind = 0;
        let mut node = 0;
        let mut key = [0u8; 16];
        unsafe {
            if CM_Get_Device_Interface_PropertyW(
                path.as_ptr(),
                &DEVPKEY_Device_InstanceId,
                &mut kind,
                instance.as_mut_ptr().cast(),
                &mut bytes,
                0,
            ) != CR_SUCCESS
                || kind != DEVPROP_TYPE_STRING
                || !instance.contains(&0)
                || CM_Locate_DevNodeW(&mut node, instance.as_ptr(), 0) != CR_SUCCESS
            {
                return None;
            }
            bytes = 16;
            if CM_Get_DevNode_PropertyW(
                node,
                &DEVPKEY_Device_ContainerId,
                &mut kind,
                key.as_mut_ptr(),
                &mut bytes,
                0,
            ) != CR_SUCCESS
                || kind != DEVPROP_TYPE_GUID
                || bytes != 16
                || key == [0; 16]
            {
                return None;
            }
        }
        Some(key)
    }

    fn glorious_firmware(vid: u16, pid: u16) -> Option<&'static [u8; 4]> {
        match (vid, pid) {
            (0x258a, 0x0036) => Some(b"V103"),
            (0x258a, 0x0033) => Some(b"V102"),
            (0x3794, 0xa000) => Some(b"1009"),
            _ => None,
        }
    }

    fn glorious_slot(r: &[u8]) -> Option<(u16, Option<u16>)> {
        if r.len() < 123 || !matches!(r[0], 4 | 6) || r[1] != 0x11 {
            return None;
        }
        let count = r[11] & 15;
        let active = r[11] >> 4;
        if active == 0 || active > count || count as u32 != (!r[12]).count_ones() {
            return None;
        }
        let slot = (0..8)
            .filter(|i| r[12] & (1 << i) == 0)
            .nth((active - 1) as usize)?;
        let (offset, max) = match r[9] {
            6 => (1, 12000),
            14 => (1, 10200),
            8 => (0, 7200),
            15 => (0, 16000),
            _ => return None,
        };
        let decode = |raw: u8| {
            let dpi = (u16::from(raw) + offset) * 100;
            (100..=max).contains(&dpi).then_some(dpi)
        };
        if r[10] & 0x80 == 0 {
            let x = decode(r[13 + slot])?;
            Some((x, Some(x)))
        } else {
            Some((decode(r[13 + 2 * slot])?, Some(decode(r[14 + 2 * slot])?)))
        }
    }

    fn glorious(ports: &[Port], fw: &[u8; 4]) -> Option<(u16, Option<u16>)> {
        for cmd in ports {
            let size = cmd.caps.FeatureReportByteLength as usize;
            if !(6..=520).contains(&size) {
                continue;
            }
            let select = |command| {
                let mut buf = vec![0u8; size];
                buf[..2].copy_from_slice(&[5, command]);
                unsafe {
                    HidD_SetFeature(
                        cmd.file.as_raw_handle(),
                        buf.as_mut_ptr().cast(),
                        size as u32,
                    )
                }
            };
            let read = |port: &Port, id| {
                let mut buf = vec![0u8; port.caps.FeatureReportByteLength as usize];
                buf[0] = id;
                let ok = unsafe {
                    HidD_GetFeature(
                        port.file.as_raw_handle(),
                        buf.as_mut_ptr().cast(),
                        buf.len() as u32,
                    )
                };
                (ok && buf[0] == id).then_some(buf)
            };
            if !select(1) || !read(cmd, 5).is_some_and(|r| r[1] == 1 && r[2..6] == fw[..]) {
                continue;
            }
            for data in ports
                .iter()
                .filter(|p| (123..=520).contains(&p.caps.FeatureReportByteLength))
            {
                for id in [4, 6] {
                    if select(0x11)
                        && let Some(value) = read(data, id).as_deref().and_then(glorious_slot)
                    {
                        return Some(value);
                    }
                }
            }
        }
        None
    }

    fn roccat_name(pid: u16) -> Option<&'static str> {
        match pid {
            0x2ced => Some("ROCCAT Kone"),
            0x2d50 => Some("ROCCAT Kova[+]"),
            0x2c24 => Some("ROCCAT Pyra filaire"),
            0x2cf6 => Some("ROCCAT Pyra sans fil"),
            _ => None,
        }
    }

    // Only a stage-change notification carries the current setting.
    fn roccat_dpi(pid: u16, report: &[u8]) -> Option<u16> {
        match pid {
            0x2ced if report.len() >= 12 && report[0] == 1 && report[9] == 0xf0 => {
                [800, 1200, 1600, 2000, 2400, 3200]
                    .get(usize::from(report[10].checked_sub(1)?))
                    .copied()
            }
            0x2d50 | 0x2c24 | 0x2cf6
                if report.len() >= 5 && report[0] == 3 && report[2] == 0xb0 =>
            {
                match report[3] {
                    1 => Some(400),
                    2 => Some(800),
                    4 => Some(1600),
                    7 if pid == 0x2d50 => Some(3200),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn listen_roccat(port: Port, pid: u16) -> Option<u16> {
        let end = Instant::now() + Duration::from_secs(8);
        let mut buf = vec![0; usize::from(port.caps.InputReportByteLength)];
        while Instant::now() < end {
            let ms = end.saturating_duration_since(Instant::now()).as_millis() as u32;
            let len = port.transfer(&mut buf, false, ms)?;
            if let Some(dpi) = roccat_dpi(pid, &buf[..len]) {
                return Some(dpi);
            }
        }
        None
    }

    fn device_ids(path: &str) -> Option<(u16, u16)> {
        let hex = |tag: &str, skip: usize| {
            let at = path.find(tag)? + tag.len() + skip;
            u16::from_str_radix(path.get(at..at + 4)?, 16).ok()
        };
        let vid = hex("vid_", 0).or_else(|| hex("vid&", 4))?;
        let pid = hex("pid_", 0).or_else(|| hex("pid&", 0))?;
        Some((vid, pid))
    }

    pub fn scan() -> Scan {
        let mut result = Scan::default();
        let mut listeners = Vec::new();
        let mut glorious_ports =
            std::collections::BTreeMap::<([u8; 16], u16, u16), Vec<Port>>::new();
        for path in interfaces() {
            let id = String::from_utf16_lossy(&path).to_ascii_lowercase();
            let Some((vid, pid)) = device_ids(&id) else {
                continue;
            };
            let supported = match vid {
                0x046d => true,
                0x1e7d => roccat_name(pid).is_some(),
                0x258a | 0x3794 => glorious_firmware(vid, pid).is_some(),
                0x1b1c => bragi_pid(pid) && id.contains("mi_01"),
                0x1532 => razer_parameters(pid).is_some(),
                _ => false,
            };
            #[cfg(test)]
            if supported {
                println!("Interface candidate {vid:04x}:{pid:04x}");
            }
            if !supported {
                continue;
            }
            let roccat = if vid == 0x1e7d {
                roccat_name(pid)
            } else {
                None
            };
            let access = if roccat.is_some() {
                GENERIC_READ
            } else {
                GENERIC_READ | GENERIC_WRITE
            };
            let port = match Port::open(&path, access) {
                Ok(port) => port,
                Err(err) => {
                    let model = if let Some(model) = roccat {
                        model.to_owned()
                    } else if (vid, pid) == (0x1b1c, 0x1b9e) {
                        "Corsair M65 RGB Ultra".to_owned()
                    } else {
                        format!("HID {vid:04X}:{pid:04X}")
                    };
                    let reason = match err.raw_os_error() {
                        Some(5) => "accès refusé par Windows",
                        Some(32) => "interface occupée",
                        _ => "interface indisponible",
                    };
                    let note = format!("{model} · {reason}");
                    if !result.unavailable.contains(&note) {
                        result.unavailable.push(note);
                    }
                    continue;
                }
            };
            let c = &port.caps;
            if let Some(model) = roccat {
                let min_size = if pid == 0x2ced { 12 } else { 5 };
                if (min_size..=256).contains(&c.InputReportByteLength) {
                    listeners.push((model, std::thread::spawn(move || listen_roccat(port, pid))));
                }
                continue;
            }
            #[cfg(test)]
            println!(
                "Usage {:04x}:{:04x} in={} out={} feature={}",
                c.UsagePage,
                c.Usage,
                c.InputReportByteLength,
                c.OutputReportByteLength,
                c.FeatureReportByteLength
            );
            if glorious_firmware(vid, pid).is_some() {
                if c.UsagePage == 0xff00
                    && c.FeatureReportByteLength >= 6
                    && let Some(key) = container(&path)
                {
                    glorious_ports
                        .entry((key, vid, pid))
                        .or_default()
                        .push(port);
                }
                continue;
            }
            let name = port
                .name()
                .unwrap_or_else(|| format!("HID {vid:04X}:{pid:04X}"));
            let mut add = |name, (x, y)| result.readings.push(Reading { device: name, x, y });
            match vid {
                0x046d
                    if c.UsagePage >= 0xff00
                        && matches!(c.OutputReportByteLength, 7 | 20)
                        && matches!(c.InputReportByteLength, 7 | 20) =>
                {
                    if let Some(dpi) = logi(&port, 0xff) {
                        add(name, dpi);
                    } else {
                        for slot in 1..=6 {
                            if let Some(dpi) = logi(&port, slot) {
                                add(format!("{name} · canal {slot}"), dpi);
                            }
                        }
                    }
                }
                0x1b1c if c.UsagePage >= 0xff00 && matches!(c.OutputReportByteLength, 65 | 129) => {
                    if let Some(dpi) = bragi(&port, pid) {
                        add(name, dpi);
                    }
                }
                0x1532 if c.FeatureReportByteLength == 91 => {
                    if let Some(dpi) = razer(&port, pid) {
                        add(name, dpi);
                    }
                }
                _ => {}
            }
        }
        for ((_, vid, pid), ports) in glorious_ports {
            if let Some((x, y)) = glorious(&ports, glorious_firmware(vid, pid).unwrap()) {
                let device = ports
                    .iter()
                    .find_map(Port::name)
                    .unwrap_or_else(|| format!("Glorious {pid:04X}"));
                result.readings.push(Reading { device, x, y });
            }
        }
        for (model, listener) in listeners {
            if let Ok(Some(x)) = listener.join() {
                result.readings.push(Reading {
                    device: model.into(),
                    x,
                    y: None,
                });
            } else {
                let note =
                    format!("{model} : relancez et changez de palier DPI pendant la lecture.");
                if !result.unavailable.contains(&note) {
                    result.unavailable.push(note);
                }
            }
        }
        result
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn roccat_decodes_only_model_specific_dpi_events() {
            let mut kone = [0; 12];
            kone[0] = 1;
            kone[9] = 0xf0;
            for (stage, dpi) in [(1, 800), (5, 2400), (6, 3200)] {
                kone[10] = stage;
                assert_eq!(roccat_dpi(0x2ced, &kone), Some(dpi));
            }
            kone[9] = 0xf1;
            assert_eq!(roccat_dpi(0x2ced, &kone), None);
            for pid in [0x2d50, 0x2c24, 0x2cf6] {
                assert_eq!(roccat_dpi(pid, &[3, 0, 0xb0, 4, 0]), Some(1600));
                assert_eq!(
                    roccat_dpi(pid, &[3, 0, 0xb0, 7, 0]),
                    (pid == 0x2d50).then_some(3200)
                );
                assert_eq!(roccat_dpi(pid, &[3, 0, 0xb0, 3, 0]), None);
                assert_eq!(roccat_dpi(pid, &[3, 0, 0xb0]), None);
            }
        }
        #[test]
        fn rejects_stale_or_corrupt_sensor_replies() {
            let mut r = [0u8; 91];
            r[1..3].copy_from_slice(&[2, 0x1f]);
            r[6..14].copy_from_slice(&[7, 4, 0x85, 0, 3, 32, 6, 64]);
            r[89] = checksum(&r[1..]);
            assert_eq!(razer_reply(&r, 0x1f), Some((800, Some(1600))));
            assert_eq!(razer_reply(&r, 0xff), None);
            r[10] ^= 1;
            assert_eq!(razer_reply(&r, 0x1f), None);
        }
        #[test]
        fn current_logitech_sensor_is_distinct_from_the_default() {
            let mut r = [0u8; 20];
            r[5..11].copy_from_slice(&[3, 32, 12, 128, 6, 64]);
            assert_eq!(logi_reply(&r, true), Some((800, Some(1600))));
            assert_eq!(logi_reply(&r, false), Some((800, None)));
            r[5..7].fill(0);
            assert!(logi_reply(&r, true).is_none());
            r[4] = 1;
            assert!(logi_reply(&r[..5], false).is_none());
        }
        #[test]
        fn recognises_usb_and_bluetooth_path_forms() {
            assert_eq!(
                device_ids("hid#vid_1b1c&pid_1b9e&mi_01"),
                Some((0x1b1c, 0x1b9e))
            );
            assert_eq!(
                device_ids("hid#{guid}_dev_vid&0002046d_pid&b023"),
                Some((0x046d, 0xb023))
            );
            assert!(device_ids("hid#unknown").is_none());
            assert!(bragi_pid(0x1b9e));
            assert!(!bragi_pid(0x1b7c)); // Keyboard.
        }
        #[test]
        fn glorious_reads_active_enabled_slot_and_independent_axes() {
            let mut r = [0u8; 131];
            r[0] = 4;
            r[1] = 0x11;
            r[9] = 6;
            r[11] = 0x22;
            r[12] = 0b11111010; // slots 1 and 3 enabled
            r[15] = 7;
            assert_eq!(glorious_slot(&r), Some((800, Some(800))));
            r[10] = 0x80;
            r[17] = 15;
            r[18] = 7;
            assert_eq!(glorious_slot(&r), Some((1600, Some(800))));
            r[11] = 0x32;
            assert!(glorious_slot(&r).is_none());
        }
        #[test]
        fn modern_dpi_values_and_repeated_stage_changes() {
            for dpi in [800u16, 1600, 800, 40000] {
                let mut reply = [0u8; 20];
                reply[5..7].copy_from_slice(&dpi.to_be_bytes());
                assert_eq!(logi_reply(&reply, false), Some((dpi, None)));
            }
            assert!(valid(0xffff).is_none());
        }
        #[test]
        fn inspect_hardware() {
            let found = scan();
            println!("Diagnostics : {:?}", found.unavailable);
            for r in found.readings {
                println!("{} : {} DPI, Y {:?}", r.device, r.x, r.y);
            }
        }
    }
}
