//! Build the viewer URLs that carry the access key.

/// Public URL through the Cloudflare tunnel (reachable from mobile data).
pub fn remote_url(host: &str, key: &str) -> String {
    format!("https://{host}/?k={key}")
}

/// Local URL on the home network.
pub fn lan_url(ip: &str, port: u16, key: &str) -> String {
    format!("http://{ip}:{port}/?k={key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_url_is_https_with_key() {
        assert_eq!(
            remote_url("foo.trycloudflare.com", "SECRET"),
            "https://foo.trycloudflare.com/?k=SECRET"
        );
    }

    #[test]
    fn lan_url_has_ip_port_key() {
        assert_eq!(
            lan_url("192.168.0.5", 8090, "SECRET"),
            "http://192.168.0.5:8090/?k=SECRET"
        );
    }
}
