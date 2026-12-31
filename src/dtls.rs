//! DTLS 1.2 PSK transport for the Hue Entertainment UDP stream.

use crate::bridge::is_local_address;
use crate::color::Rgb;
use crate::stream::{ChannelColor, HueStreamEncoder};
use anyhow::{Context, Result, ensure};
use openssl::error::ErrorStack;
use openssl::ssl::{
    Ssl, SslContextBuilder, SslMethod, SslStream, SslVersion, SslVerifyMode,
};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::Duration;

/// An authenticated DTLS connection to a Hue Bridge's Entertainment endpoint.
pub struct HueDtlsStreamer {
    stream: SslStream<DatagramSocket>,
    encoder: HueStreamEncoder,
}

impl HueDtlsStreamer {
    /// Establish a DTLS 1.2 PSK connection to UDP port 2100.
    pub fn connect(
        bridge: IpAddr,
        app_key: &str,
        client_key: &str,
        area_id: &str,
    ) -> Result<Self> {
        ensure!(is_local_address(bridge), "Hue Bridge address must be local");
        ensure!(!app_key.is_empty() && !app_key.contains('\0'), "invalid Hue application key");

        let psk = decode_client_key(client_key)?;
        let identity = app_key.to_owned();
        let encoder = HueStreamEncoder::new(area_id)?;

        let mut context = SslContextBuilder::new(SslMethod::dtls_client())
            .context("could not create the DTLS client context")?;
        context.set_min_proto_version(Some(SslVersion::DTLS1_2))?;
        context.set_max_proto_version(Some(SslVersion::DTLS1_2))?;
        context.set_cipher_list("PSK-AES128-GCM-SHA256")
            .context("OpenSSL does not provide the Hue Bridge PSK cipher")?;
        context.set_verify(SslVerifyMode::NONE);
        context.set_psk_client_callback(move |_ssl, _hint, identity_buffer, key_buffer| {
            let identity_bytes = identity.as_bytes();
            if identity_bytes.len() + 1 > identity_buffer.len() || psk.len() > key_buffer.len() {
                return Err(ErrorStack::get());
            }
            identity_buffer[..identity_bytes.len()].copy_from_slice(identity_bytes);
            identity_buffer[identity_bytes.len()] = 0;
            key_buffer[..psk.len()].copy_from_slice(&psk);
            Ok(psk.len())
        });

        let context = context.build();
        let mut ssl = Ssl::new(&context).context("could not create the DTLS session")?;
        ssl.set_mtu(1200).context("could not set the DTLS datagram MTU")?;

        let bind_address = match bridge {
            IpAddr::V4(_) => SocketAddr::from(([0, 0, 0, 0], 0)),
            IpAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0),
        };
        let socket = UdpSocket::bind(bind_address).context("could not bind the Hue DTLS socket")?;
        socket.connect(SocketAddr::new(bridge, 2100))
            .context("could not connect to the Hue Bridge Entertainment port")?;
        socket.set_read_timeout(Some(Duration::from_secs(5)))?;
        socket.set_write_timeout(Some(Duration::from_secs(5)))?;

        let mut stream = SslStream::new(ssl, DatagramSocket(socket))
            .context("could not create the Hue DTLS stream")?;
        stream.connect().context("Hue Bridge DTLS PSK handshake failed")?;

        Ok(Self {
            stream,
            encoder,
        })
    }

    /// Send one colour update for each supplied Entertainment channel.
    pub fn send_colors(&mut self, colors: &[ChannelColor]) -> Result<()> {
        let packet = self.encoder.encode(colors)?;
        self.stream.write_all(&packet)
            .context("could not send Hue Entertainment colour frame")?;
        self.stream.flush().context("could not flush Hue Entertainment frame")?;
        Ok(())
    }

    /// Convenience helper for sending the same RGB value to all channels.
    pub fn send_uniform(&mut self, channels: &[u8], color: Rgb) -> Result<()> {
        let colors: Vec<ChannelColor> = channels.iter()
            .map(|&channel_id| ChannelColor { channel_id, color })
            .collect();
        self.send_colors(&colors)
    }
}

fn decode_client_key(value: &str) -> Result<Vec<u8>> {
    ensure!(value.len() == 32, "Hue Entertainment client key must be 32 hexadecimal characters");
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(16);
    for pair in bytes.chunks_exact(2) {
        let high = (pair[0] as char).to_digit(16).context("invalid hexadecimal Hue client key")?;
        let low = (pair[1] as char).to_digit(16).context("invalid hexadecimal Hue client key")?;
        decoded.push(((high << 4) | low) as u8);
    }
    Ok(decoded)
}

/// Adapts a connected UDP socket to OpenSSL's read/write interface while
/// preserving datagram boundaries: each read receives one datagram and each
/// write sends one datagram.
struct DatagramSocket(UdpSocket);

impl Read for DatagramSocket {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.recv(buffer)
    }
}

impl Write for DatagramSocket {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.send(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_hue_client_key() {
        assert_eq!(decode_client_key("00112233445566778899aabbccddeeff").unwrap(),
            vec![0, 17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255]);
    }

    #[test]
    fn rejects_invalid_client_keys() {
        assert!(decode_client_key("not-a-key").is_err());
        assert!(decode_client_key("00112233445566778899aabbccddeefg").is_err());
    }
}

