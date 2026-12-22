use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use reqwest::{
    Client, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};

/// Client for URLs written by users. It only reaches public addresses, so nobody can use the
/// server to explore the private network it runs in (SSRF).
pub fn public_client() -> reqwest::Result<Client> {
    Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(PublicResolver))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() > 5 || !is_allowed(attempt.url()) {
                attempt.error("redirect not allowed")
            } else {
                attempt.follow()
            }
        }))
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("Cocookies/", env!("CARGO_PKG_VERSION")))
        .build()
}

pub async fn download(client: &Client, url: &str, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
    let url = Url::parse(url.trim())?;
    anyhow::ensure!(is_allowed(&url), "address not allowed");

    let mut response = client.get(url).send().await?.error_for_status()?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        anyhow::ensure!(body.len() + chunk.len() <= max_bytes, "response too large");
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Host names are checked by [`PublicResolver`]; literal addresses never reach it.
fn is_allowed(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    let is_web = matches!(url.scheme(), "http" | "https");
    let address: Result<IpAddr, _> = host.trim_matches(['[', ']']).parse();
    is_web && address.map_or(true, is_public)
}

struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if addresses.is_empty() {
                return Err("the host has no public address".into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => is_public_v4(ip),
            None => is_public_v6(ip),
        },
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let shared_nat = a == 100 && (64..128).contains(&b);
    let protocol_assignments = (a, b, c) == (192, 0, 0);
    let benchmarking = a == 198 && (18..20).contains(&b);
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || ip.is_multicast()
        || shared_nat
        || protocol_assignments
        || benchmarking
        || a == 0
        || a >= 240)
}

/// Public IPv6 lives in `2000::/3`. Inside it, 6to4 (`2002::/16`) and `2001::/23` can wrap
/// private addresses.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    let [a, b, ..] = ip.segments();
    let documentation = a == 0x2001 && b == 0x0db8;
    (0x2000..0x4000).contains(&a) && a != 0x2002 && !(a == 0x2001 && b < 0x0200) && !documentation
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_are_allowed() {
        let allowed = |url: &str| is_allowed(&Url::parse(url).unwrap());
        for url in [
            "file:///etc/passwd",
            "http://127.0.0.1:8080",
            "http://2130706433",
            "http://10.0.0.1",
            "http://169.254.169.254/latest",
            "http://[::1]",
            "http://[::ffff:127.0.0.1]",
            "http://[fd00::1]",
            "http://[2002:7f00:1::]",
        ] {
            assert!(!allowed(url), "{url}");
        }
        for url in [
            "https://example.com/recipe",
            "https://1.1.1.1",
            "https://[2606:4700::1111]",
        ] {
            assert!(allowed(url), "{url}");
        }
    }

    #[tokio::test]
    async fn names_that_resolve_to_private_addresses_are_refused() {
        let client = public_client().unwrap();
        assert!(download(&client, "http://localhost:1", 10).await.is_err());
    }
}
