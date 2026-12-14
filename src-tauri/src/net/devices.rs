use crate::net::db::{NetDb, NetworkDevice};
use crate::net::hidden_cmd;
use std::sync::Arc;

/// Offline OUI vendor lookup for common home & office devices.
pub fn lookup_vendor(mac: &str) -> &'static str {
    let prefix: String = mac
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(6)
        .collect::<String>()
        .to_ascii_uppercase();

    match prefix.as_str() {
        // Apple
        "0017F2" | "001CB3" | "002500" | "28CFDA" | "3C0754" | "40A6D9" | "60F81D" | "70DEE2"
        | "8866A5" | "A483E7" | "ACBC32" | "D0A637" | "F0DCE2" | "F4F15A" => "Apple",
        // Samsung
        "001599" | "002454" | "244B81" | "38AA3C" | "5001BB" | "78471D" | "8C7712" | "B4EF39"
        | "CC07AB" | "F4428F" => "Samsung",
        // Google / Nest
        "18B430" | "3C5AB4" | "546009" | "641666" | "94EB2C" | "A47733" | "D86C63" | "F4F5D8" => {
            "Google / Nest"
        }
        // Amazon / Echo / Fire
        "0C47C9" | "18742E" | "34D270" | "40B4CD" | "44650D" | "50DCE7" | "6837E9" | "74C246"
        | "84D6D0" | "A002DC" | "F0272D" => "Amazon",
        // Roku
        "000D4B" | "080581" | "84EAED" | "B0A737" | "C83A6B" | "D83134" => "Roku",
        // Sonos
        "000E58" | "347E5C" | "5CAAFD" | "7828CA" | "949F3E" | "B8E937" => "Sonos",
        // Microsoft / Xbox
        "000D3A" | "00155D" | "281878" | "501AC5" | "7C1E52" | "985FD3" | "B4AE2B" => "Microsoft",
        // Nintendo
        "0009BF" | "0017AB" | "0022AA" | "34AF2C" | "58BDA3" | "7CBB8A" | "98B6E9" => "Nintendo",
        // Sony / PlayStation
        "00041F" | "0013A9" | "001D0D" | "280DFC" | "709E29" | "A8E3EE" | "F8D0AC" => "Sony",
        // TP-Link
        "14CC20" | "50C7BF" | "60E327" | "784476" | "98DAC4" | "B0BE76" | "C025E9" | "F4F26D" => {
            "TP-Link"
        }
        // Netgear
        "00146C" | "204E7F" | "28C68E" | "4494FC" | "841B5E" | "A040A0" | "C40415" | "E0469A" => {
            "Netgear"
        }
        // ASUS
        "00112F" | "049226" | "10BF48" | "2C56DC" | "38D547" | "50465D" | "708BCD" | "B06EBF" => {
            "ASUS"
        }
        // Ubiquiti
        "0418D6" | "18E829" | "24A43C" | "44D9E7" | "68D79A" | "7483C2" | "802AA8" | "B4FBE4"
        | "F09FC2" => "Ubiquiti",
        // Intel / Realtek
        "001B21" | "3C970E" | "6805CA" | "8086F2" | "A4C494" | "D43D7E" => "Intel",
        "00E04C" | "525400" => "Realtek / VM",
        // Raspberry Pi
        "28CDC1" | "B827EB" | "D83ADD" | "DCA632" | "E45F01" => "Raspberry Pi",
        // Espressif (Smart Home / IoT)
        "240AC4" | "30AEA4" | "5CCF7F" | "84CCA8" | "A4CF12" | "C82B96" | "ECFA9C" => {
            "Smart Home (ESP)"
        }
        _ => "Unknown",
    }
}

/// Scans the local `/24` subnet by pinging hosts in parallel batches, then reads the Windows ARP table.
pub fn scan_local_network(db: &Arc<NetDb>, local_ip: Option<&str>) -> Result<Vec<NetworkDevice>, String> {
    if let Some(ip) = local_ip {
        let octets: Vec<&str> = ip.split('.').collect();
        if octets.len() == 4 {
            let prefix = format!("{}.{}.{}", octets[0], octets[1], octets[2]);
            // Fast parallel ping sweep in 4 batches so ARP table is fresh
            let mut handles = Vec::new();
            for chunk_start in (1u8..=254u8).step_by(32) {
                let pfx = prefix.clone();
                handles.push(std::thread::spawn(move || {
                    let end = chunk_start.saturating_add(31).min(254);
                    for host in chunk_start..=end {
                        let target = format!("{pfx}.{host}");
                        let _ = hidden_cmd("ping")
                            .args(["-n", "1", "-w", "120", &target])
                            .output();
                    }
                }));
            }
            for h in handles {
                let _ = h.join();
            }
        }
    }

    let out = hidden_cmd("arp")
        .arg("-a")
        .output()
        .map_err(|e| format!("Failed to run arp -a: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);

    let mut found = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let ip = parts[0];
        let mac_raw = parts[1];
        let kind = parts[2];

        // Only dynamic unicast local devices (skip multicast 224.x / broadcast .255 / ff-ff-ff-ff-ff-ff)
        if !kind.eq_ignore_ascii_case("dynamic") {
            continue;
        }
        if !ip.starts_with("192.168.") && !ip.starts_with("10.") && !ip.starts_with("172.") {
            continue;
        }
        let mac = mac_raw.replace('-', ":").to_ascii_uppercase();
        if mac == "FF:FF:FF:FF:FF:FF" || mac.len() != 17 {
            continue;
        }

        let vendor = lookup_vendor(&mac);
        if let Ok(dev) = db.upsert_device(&mac, ip, "", vendor) {
            found.push(dev);
        }
    }

    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_lookup_recognizes_common_ouis() {
        assert_eq!(lookup_vendor("A4:83:E7:11:22:33"), "Apple");
        assert_eq!(lookup_vendor("B8:27:EB:AA:BB:CC"), "Raspberry Pi");
        assert_eq!(lookup_vendor("11:22:33:44:55:66"), "Unknown");
    }
}
