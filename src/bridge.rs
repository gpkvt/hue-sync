//! Philips Hue Bridge discovery, pairing, and Entertainment-area queries.

use anyhow::{Context, Result, bail};
use reqwest::blocking::Client;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use url::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::{IpAddr, UdpSocket};
use std::time::{Duration, Instant};

const SSDP_ADDRESS: &str = "239.255.255.250:1900";
const SSDP_QUERY: &str = "M-SEARCH * HTTP/1.1\r\n\
HOST: 239.255.255.250:1900\r\n\
MAN: \"ssdp:discover\"\r\n\
MX: 2\r\n\
ST: ssdp:all\r\n\r\n";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HueCredentials {
    pub bridge: IpAddr,
    pub app_key: String,
    pub client_key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HueEntertainmentArea {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub configuration_type: String,
    #[serde(default)]
    pub channels: Vec<HueChannel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HueChannel {
    pub channel_id: u8,
}

#[derive(Deserialize)]
struct AreaResponse {
    #[serde(default)]
    errors: Vec<Value>,
    #[serde(default)]
    data: Vec<HueEntertainmentArea>,
}

#[derive(Clone)]
pub struct HueBridgeClient {
    address: IpAddr,
    http: Client,
}

impl HueBridgeClient {
    pub fn new(address: IpAddr) -> Result<Self> {
        anyhow::ensure!(is_local_address(address), "Hue Bridge address must be on a private local network");
        // Hue Bridge v2 uses a bridge-local certificate rather than a public CA.
        // This client is intended for a trusted home LAN only.
        let http = Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(5))
            .build()
            .context("could not initialise the Hue Bridge HTTP client")?;
        Ok(Self { address, http })
    }

    /// Pair after the physical link button on the Bridge has been pressed.
    /// Keep retrying the Bridge's short-lived link-button window instead of
    /// failing on the first request made before the user can press the button.
    pub fn pair(&self) -> Result<HueCredentials> {
        const PAIRING_WINDOW: Duration = Duration::from_secs(30);
        const RETRY_INTERVAL: Duration = Duration::from_secs(1);

        let endpoint = format!("http://{}/api", self.address);
        let deadline = std::time::Instant::now() + PAIRING_WINDOW;
        let mut last_link_error = false;

        while std::time::Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            std::thread::sleep(RETRY_INTERVAL.min(remaining));

            let response = self.http.post(&endpoint)
                .json(&serde_json::json!({
                    "devicetype": "hue-sync#linux",
                    "generateclientkey": true
                }))
                .send()
                .context("could not contact the Hue Bridge; check its address and LAN connection")?
                .error_for_status()
                .context("Hue Bridge rejected the pairing request")?;

            let payload: Vec<Value> = response.json()
                .context("Hue Bridge returned invalid pairing data")?;
            let first = payload.first()
                .context("Hue Bridge returned an empty pairing response")?;

            if let Some(error) = first.get("error") {
                let description = error.get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown pairing error");
                if description.to_ascii_lowercase().contains("link button") {
                    last_link_error = true;
                    continue;
                }
                bail!("Hue Bridge pairing failed: {description}");
            }

            let success = first.get("success")
                .context("Hue Bridge response did not contain success data")?;
            let app_key = success.get("username").and_then(Value::as_str)
                .context("Hue Bridge response did not contain an application key")?;
            let client_key = success.get("clientkey").and_then(Value::as_str)
                .context("Hue Bridge response did not contain an Entertainment client key")?;

            return Ok(HueCredentials {
                bridge: self.address,
                app_key: app_key.to_owned(),
                client_key: client_key.to_owned(),
            });
        }

        if last_link_error {
            bail!("pairing timed out after 30 seconds; press the Bridge link button after starting this command, then run it again");
        }
        bail!("pairing timed out after 30 seconds");
    }


    /// Resolve Entertainment channels to individual Hue lights for room layout editing.
    pub fn entertainment_lamps(&self, app_key: &str, area_id: &str) -> Result<Vec<HueEntertainmentLamp>> {
        let area_url = format!("https://{}/clip/v2/resource/entertainment_configuration/{}", self.address, area_id);
        let area: Value = self.http.get(area_url)
            .header("hue-application-key", app_key)
            .send().context("could not query the selected Entertainment area")?
            .error_for_status().context("Hue Bridge rejected the Entertainment-area request")?
            .json().context("Hue Bridge returned invalid Entertainment-area data")?;
        let channels = area.get("data").and_then(Value::as_array)
            .and_then(|items| items.first()).and_then(|item| item.get("channels"))
            .and_then(Value::as_array).context("Entertainment area has no channel data")?;

        let lights_url = format!("https://{}/clip/v2/resource/light", self.address);
        let lights: Value = self.http.get(lights_url)
            .header("hue-application-key", app_key)
            .send().context("could not query Hue lights")?
            .error_for_status().context("Hue Bridge rejected the light-list request")?
            .json().context("Hue Bridge returned invalid light data")?;
        let mut names = std::collections::HashMap::new();
        if let Some(items) = lights.get("data").and_then(Value::as_array) {
            for item in items {
                if let (Some(id), Some(name)) = (
                    item.get("id").and_then(Value::as_str),
                    item.get("metadata").and_then(|v| v.get("name")).and_then(Value::as_str),
                ) {
                    names.insert(id.to_string(), name.to_string());
                }
            }
        }

        let mut result = Vec::new();
        for channel in channels {
            let Some(channel_id) = channel.get("channel_id").and_then(Value::as_u64).and_then(|id| u8::try_from(id).ok()) else { continue; };
            let Some(members) = channel.get("members").and_then(Value::as_array) else { continue; };
            for member in members {
                let Some(light_id) = member.get("service").and_then(|v| v.get("rid")).and_then(Value::as_str) else { continue; };
                let name = names.get(light_id).cloned().unwrap_or_else(|| format!("Lamp {channel_id}"));
                result.push(HueEntertainmentLamp { light_id: light_id.to_string(), channel_id, name });
            }
        }
        result.sort_by(|a, b| a.channel_id.cmp(&b.channel_id).then_with(|| a.name.cmp(&b.name)));
        result.dedup_by(|a, b| a.light_id == b.light_id);
        Ok(result)
    }

    /// Activate or deactivate a Hue Entertainment area for streaming.
    pub fn set_entertainment_stream(&self, app_key: &str, area_id: &str, active: bool) -> Result<()> {
        let endpoint = format!(
            "https://{}/clip/v2/resource/entertainment_configuration/{}",
            self.address, area_id
        );
        let action = if active { "start" } else { "stop" };
        let response = self.http.put(endpoint)
            .header("hue-application-key", app_key)
            .json(&serde_json::json!({ "action": action }))
            .send()
            .context("could not change Hue Entertainment stream state")?
            .error_for_status()
            .context("Hue Bridge rejected the Entertainment stream state change")?;
        let payload: Value = response.json()
            .context("Hue Bridge returned invalid stream-state data")?;
        if let Some(error) = payload.get("errors").and_then(Value::as_array).and_then(|items| items.first()) {
            bail!("Hue Bridge reported an Entertainment stream error: {error}");
        }
        Ok(())
    }

    /// List Entertainment areas configured in the Hue mobile app.
    pub fn entertainment_areas(&self, app_key: &str) -> Result<Vec<HueEntertainmentArea>> {
        let endpoint = format!(
            "https://{}/clip/v2/resource/entertainment_configuration",
            self.address
        );
        let response = self.http.get(endpoint)
            .header("hue-application-key", app_key)
            .send()
            .context("could not query Hue Entertainment areas")?
            .error_for_status()
            .context("Hue Bridge rejected the Entertainment-area request")?;

        let payload: AreaResponse = response.json()
            .context("Hue Bridge returned invalid Entertainment-area data")?;
        if !payload.errors.is_empty() {
            bail!("Hue Bridge reported API errors: {}", payload.errors[0]);
        }
        Ok(payload.data)
    }
}

/// Discover Hue Bridges using mDNS, Philips' discovery service, and legacy SSDP.
pub fn discover(timeout: Duration) -> Result<Vec<IpAddr>> {
    let mut bridges = Vec::new();

    // Current Hue Bridges advertise the _hue._tcp DNS-SD service.
    if let Ok(mdns) = ServiceDaemon::new() {
        if let Ok(receiver) = mdns.browse("_hue._tcp.local.") {
            let deadline = Instant::now() + timeout;
            while Instant::now() < deadline {
                let remaining = deadline.saturating_duration_since(Instant::now());
                match receiver.recv_timeout(remaining.min(Duration::from_millis(250))) {
                    Ok(ServiceEvent::ServiceResolved(service)) => {
                        for &address in service.get_addresses() {
                            if is_local_address(address) && !bridges.contains(&address) {
                                bridges.push(address);
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {}
                }
            }
        }
        let _ = mdns.shutdown();
    }

    // Philips' cloud discovery endpoint returns only Bridges registered from
    // the caller's public IP. It may return an empty list when the Bridge is
    // offline from the cloud or has not registered, so this is a fallback.
    let cloud_client = Client::builder().timeout(Duration::from_secs(3)).build();
    if let Ok(client) = cloud_client {
        if let Ok(response) = client.get("https://discovery.meethue.com/").send() {
            if let Ok(entries) = response.error_for_status().and_then(|response| response.json::<Vec<CloudBridge>>()) {
                for entry in entries {
                    if let Ok(address) = entry.internalipaddress.parse::<IpAddr>() {
                        if is_local_address(address) && !bridges.contains(&address) {
                            bridges.push(address);
                        }
                    }
                }
            }
        }
    }

    // Keep SSDP as a compatibility fallback for older Bridge firmware.
    if let Ok(legacy) = discover_ssdp(timeout) {
        for address in legacy {
            if !bridges.contains(&address) {
                bridges.push(address);
            }
        }
    }

    bridges.sort();
    Ok(bridges)
}

#[derive(Deserialize)]
struct CloudBridge {
    internalipaddress: String,
}

fn discover_ssdp(timeout: Duration) -> Result<Vec<IpAddr>> {
    let socket = UdpSocket::bind("0.0.0.0:0")
        .context("could not open a UDP socket for local Hue Bridge discovery")?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    socket.send_to(SSDP_QUERY.as_bytes(), SSDP_ADDRESS)
        .context("could not send the UPnP discovery request")?;

    let deadline = Instant::now() + timeout;
    let mut buffer = [0_u8; 8192];
    let mut bridges = Vec::new();

    while Instant::now() < deadline {
        match socket.recv_from(&mut buffer) {
            Ok((length, _)) => {
                let response = String::from_utf8_lossy(&buffer[..length]);
                let Some(location) = header_value(&response, "location") else {
                    continue;
                };
                let Ok(url) = Url::parse(location) else {
                    continue;
                };
                let Some(host) = url.host_str() else {
                    continue;
                };
                let Ok(address) = host.parse::<IpAddr>() else {
                    continue;
                };

                if verify_hue_bridge(&url, address) && !bridges.contains(&address) {
                    bridges.push(address);
                }
            }
            Err(error) if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) => {}
            Err(error) => return Err(error).context("Hue Bridge discovery socket failed"),
        }
    }

    Ok(bridges)
}

fn header_value<'a>(response: &'a str, name: &str) -> Option<&'a str> {
    response.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    })
}

fn verify_hue_bridge(url: &Url, address: IpAddr) -> bool {
    if !is_local_address(address) {
        return false;
    }
    let Ok(client) = Client::builder().timeout(Duration::from_secs(2)).build() else {
        return false;
    };
    let Ok(response) = client.get(url.clone()).send() else {
        return false;
    };
    let Ok(description) = response.text() else {
        return false;
    };

    let looks_like_hue = description.to_ascii_lowercase().contains("philips hue")
        || description.to_ascii_lowercase().contains("signify");
    looks_like_hue && is_local_address(address)
}

pub(crate) fn is_local_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            ip.is_private() || ip.is_loopback() || (octets[0] == 169 && octets[1] == 254)
        }
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            ip.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ssdp_location_header_case_insensitively() {
        let response = "HTTP/1.1 200 OK\r\nLOCATION: http://192.168.1.2/description.xml\r\n\r\n";
        assert_eq!(
            header_value(response, "location"),
            Some("http://192.168.1.2/description.xml")
        );
    }

    #[test]
    fn ignores_missing_ssdp_location_header() {
        assert_eq!(header_value("HTTP/1.1 200 OK\r\n\r\n", "location"), None);
    }

    #[test]
    fn accepts_private_bridge_addresses_only() {
        assert!(is_local_address("192.168.42.1".parse().unwrap()));
        assert!(is_local_address("10.0.0.1".parse().unwrap()));
        assert!(is_local_address("fd00::1".parse().unwrap()));
        assert!(!is_local_address("8.8.8.8".parse().unwrap()));
        assert!(!is_local_address("2001:4860:4860::8888".parse().unwrap()));
    }
}
