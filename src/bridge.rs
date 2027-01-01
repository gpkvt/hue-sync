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
    #[serde(default)]
    pub position: HuePosition,
    #[serde(default)]
    pub members: Vec<HueChannelMember>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct HuePosition {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl HuePosition {
    /// Position on a top-down room plan: (0, 0) is the front left corner.
    /// Hue uses -1..1 with y pointing to the front of the room, where the Hue
    /// app shows the screen, while the plan's y axis points down.
    pub fn on_plan(&self) -> (f32, f32) {
        (((self.x + 1.0) / 2.0).clamp(0.0, 1.0), ((1.0 - self.y) / 2.0).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct HueChannelMember {
    pub service: HueResourceIdentifier,
    #[serde(default)]
    pub index: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HueResourceIdentifier {
    pub rid: String,
    #[serde(rename = "rtype")]
    pub resource_type: String,
}

#[derive(Debug, Clone)]
pub struct HueAvailableLamp {
    pub service_id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct HueEntertainmentLamp {
    pub channel_id: u8,
    pub name: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HueScene {
    pub id: String,
    pub name: String,
    /// Name of the room or zone the scene belongs to.
    pub group: String,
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


    /// List individual devices that expose an Entertainment renderer service.
    pub fn available_entertainment_lamps(&self, app_key: &str) -> Result<Vec<HueAvailableLamp>> {
        let entertainment = self.get_resource_collection(app_key, "entertainment")?;
        let devices = self.get_resource_collection(app_key, "device")?;
        let device_names: std::collections::HashMap<String, String> = devices.iter().filter_map(|device| {
            let id = device.get("id")?.as_str()?;
            let name = device.pointer("/metadata/name").and_then(Value::as_str).unwrap_or("Hue lamp");
            Some((id.to_string(), name.to_string()))
        }).collect();
        let mut lamps = Vec::new();
        for service in entertainment {
            if service.get("renderer").and_then(Value::as_bool) != Some(true) {
                continue;
            }
            let Some(service_id) = service.get("id").and_then(Value::as_str) else { continue };
            let Some(device_id) = service.pointer("/owner/rid").and_then(Value::as_str) else { continue };
            let name = device_names.get(device_id).cloned().unwrap_or_else(|| "Hue lamp".to_string());
            lamps.push(HueAvailableLamp { service_id: service_id.to_string(), name });
        }
        lamps.sort_by_key(|lamp| lamp.name.to_lowercase());
        Ok(lamps)
    }

    /// Create a new Bridge-side Entertainment area from selected renderer services.
    pub fn create_entertainment_area(&self, app_key: &str, name: &str, service_ids: &[String]) -> Result<String> {
        anyhow::ensure!(!name.trim().is_empty(), "Entertainment area name cannot be empty");
        anyhow::ensure!(!service_ids.is_empty(), "select at least one compatible Hue lamp");
        let service_locations: Vec<Value> = service_ids.iter().enumerate().map(|(index, id)| {
            let x = if service_ids.len() <= 1 { 0.0 } else {
                -1.0 + 2.0 * index as f32 / (service_ids.len() - 1) as f32
            };
            serde_json::json!({
                "service": { "rid": id, "rtype": "entertainment" },
                "positions": [{ "x": x, "y": 0.0, "z": 0.0 }],
                "equalization_factor": 1.0
            })
        }).collect();
        let endpoint = format!("https://{}/clip/v2/resource/entertainment_configuration", self.address);
        let response = self.http.post(endpoint)
            .header("hue-application-key", app_key)
            .json(&serde_json::json!({
                "metadata": { "name": name.trim() },
                "configuration_type": "music",
                "locations": { "service_locations": service_locations }
            }))
            .send()
            .context("could not create Hue Entertainment area")?
            .error_for_status()
            .context("Hue Bridge rejected the new Entertainment area")?;
        let payload: Value = response.json().context("Hue Bridge returned invalid area-creation data")?;
        if let Some(error) = payload.pointer("/errors/0") {
            bail!("Hue Bridge reported an area-creation error: {error}");
        }
        payload.pointer("/data/0/id").and_then(Value::as_str)
            .map(str::to_string)
            .context("Hue Bridge created no Entertainment area")
    }

    /// Resolve Entertainment channel members to their owning Hue devices.
    /// Channel member service IDs are Entertainment resources, not light IDs;
    /// resolve their owner device before reading the device name.
    pub fn entertainment_lamps(&self, app_key: &str, area: &HueEntertainmentArea) -> Result<Vec<HueEntertainmentLamp>> {
        let entertainment = self.get_resource_collection(app_key, "entertainment")?;
        let devices = self.get_resource_collection(app_key, "device")?;
        let mut service_to_device = std::collections::HashMap::new();
        for resource in &entertainment {
            let Some(id) = resource.get("id").and_then(Value::as_str) else { continue };
            let owner = resource.pointer("/owner/rid").and_then(Value::as_str);
            if let Some(owner) = owner {
                service_to_device.insert(id.to_string(), owner.to_string());
            }
        }
        let mut device_names = std::collections::HashMap::new();
        for device in &devices {
            let Some(id) = device.get("id").and_then(Value::as_str) else { continue };
            let name = device.pointer("/metadata/name").and_then(Value::as_str)
                .or_else(|| device.get("product_data").and_then(|v| v.get("model_id")).and_then(Value::as_str))
                .unwrap_or("Hue lamp");
            device_names.insert(id.to_string(), name.to_string());
        }
        let mut lamps = Vec::new();
        for channel in &area.channels {
            let name = channel.members.iter().find_map(|member| {
                let device_id = service_to_device.get(&member.service.rid)?;
                device_names.get(device_id).cloned()
            }).unwrap_or_else(|| format!("Lamp {}", channel.channel_id));
            let (x, y) = channel.position.on_plan();
            lamps.push(HueEntertainmentLamp { channel_id: channel.channel_id, name, x, y });
        }
        Ok(lamps)
    }

    fn get_resource_collection(&self, app_key: &str, resource: &str) -> Result<Vec<Value>> {
        let endpoint = format!("https://{}/clip/v2/resource/{}", self.address, resource);
        let response = self.http.get(endpoint)
            .header("hue-application-key", app_key)
            .send()
            .with_context(|| format!("could not query Hue {resource} resources"))?
            .error_for_status()
            .with_context(|| format!("Hue Bridge rejected the {resource} resource request"))?;
        let payload: Value = response.json().context("Hue Bridge returned invalid resource data")?;
        if let Some(error) = payload.pointer("/errors/0") {
            bail!("Hue Bridge reported an API error: {error}");
        }
        Ok(payload.get("data").and_then(Value::as_array).cloned().unwrap_or_default())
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

    /// List the scenes stored on the Bridge, sorted by room or zone and name.
    pub fn scenes(&self, app_key: &str) -> Result<Vec<HueScene>> {
        let scenes = self.get_resource_collection(app_key, "scene")?;
        let mut groups = self.get_resource_collection(app_key, "room")?;
        groups.extend(self.get_resource_collection(app_key, "zone")?);
        Ok(scenes_from_resources(&scenes, &groups))
    }

    /// Recall a scene. The lights of a streaming Entertainment area are under
    /// stream control, so this is refused while any area is active.
    pub fn activate_scene(&self, app_key: &str, scene_id: &str) -> Result<()> {
        if let Some(area) = streaming_area(&self.entertainment_areas(app_key)?) {
            bail!("Entertainment area \"{}\" is currently streaming; stop synchronisation before activating a scene", area.name);
        }
        let endpoint = format!("https://{}/clip/v2/resource/scene/{}", self.address, scene_id);
        let response = self.http.put(endpoint)
            .header("hue-application-key", app_key)
            .json(&serde_json::json!({ "recall": { "action": "active" } }))
            .send()
            .context("could not activate the Hue scene")?
            .error_for_status()
            .context("Hue Bridge rejected the scene activation")?;
        let payload: Value = response.json()
            .context("Hue Bridge returned invalid scene-activation data")?;
        if let Some(error) = payload.pointer("/errors/0") {
            bail!("Hue Bridge reported a scene-activation error: {error}");
        }
        Ok(())
    }
}

fn streaming_area(areas: &[HueEntertainmentArea]) -> Option<&HueEntertainmentArea> {
    areas.iter().find(|area| area.status == "active")
}

fn scenes_from_resources(scenes: &[Value], groups: &[Value]) -> Vec<HueScene> {
    let group_names: std::collections::HashMap<&str, &str> = groups.iter().filter_map(|group| {
        Some((group.get("id")?.as_str()?, group.pointer("/metadata/name")?.as_str()?))
    }).collect();
    let mut result: Vec<HueScene> = scenes.iter().filter_map(|scene| {
        let group_id = scene.pointer("/group/rid").and_then(Value::as_str).unwrap_or_default();
        Some(HueScene {
            id: scene.get("id")?.as_str()?.to_string(),
            name: scene.pointer("/metadata/name").and_then(Value::as_str).unwrap_or("Hue scene").to_string(),
            // Scenes can also belong to the whole home, which has no name.
            group: group_names.get(group_id).copied().unwrap_or("Home").to_string(),
        })
    }).collect();
    result.sort_by_key(|scene| (scene.group.to_lowercase(), scene.name.to_lowercase()));
    result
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

    #[test]
    fn scenes_are_named_after_their_group_and_sorted() {
        let scenes = [
            serde_json::json!({ "id": "s1", "metadata": { "name": "Relax" }, "group": { "rid": "z1", "rtype": "zone" } }),
            serde_json::json!({ "id": "s2", "metadata": { "name": "Read" }, "group": { "rid": "r1", "rtype": "room" } }),
            serde_json::json!({ "id": "s3", "metadata": { "name": "Bright" }, "group": { "rid": "r1", "rtype": "room" } }),
            serde_json::json!({ "id": "s4", "metadata": { "name": "All" }, "group": { "rid": "h1", "rtype": "bridge_home" } }),
        ];
        let groups = [
            serde_json::json!({ "id": "r1", "metadata": { "name": "Bedroom" } }),
            serde_json::json!({ "id": "z1", "metadata": { "name": "upstairs" } }),
        ];
        let result: Vec<_> = scenes_from_resources(&scenes, &groups).into_iter()
            .map(|scene| (scene.id, scene.group, scene.name))
            .collect();
        let expected = [
            ("s3", "Bedroom", "Bright"),
            ("s2", "Bedroom", "Read"),
            ("s4", "Home", "All"),
            ("s1", "upstairs", "Relax"),
        ].map(|(id, group, name)| (id.to_string(), group.to_string(), name.to_string()));
        assert_eq!(result, expected);
    }

    #[test]
    fn front_of_the_room_is_at_the_top_of_the_plan() {
        assert_eq!(HuePosition { x: -1.0, y: 1.0, z: 0.0 }.on_plan(), (0.0, 0.0));
        assert_eq!(HuePosition { x: 1.0, y: -1.0, z: 0.0 }.on_plan(), (1.0, 1.0));
        assert_eq!(HuePosition::default().on_plan(), (0.5, 0.5));
    }

    #[test]
    fn only_active_areas_count_as_streaming() {
        let mut areas: Vec<HueEntertainmentArea> = serde_json::from_value(serde_json::json!([
            { "id": "a", "name": "TV", "status": "inactive" },
            { "id": "b", "name": "Desk", "status": "inactive" }
        ])).unwrap();
        assert!(streaming_area(&areas).is_none());
        areas[1].status = "active".to_string();
        assert_eq!(streaming_area(&areas).unwrap().id, "b");
    }
}
