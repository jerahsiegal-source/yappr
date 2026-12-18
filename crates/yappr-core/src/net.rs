//! One way to make HTTP clients, so every request follows the PC's own settings as the Python app's did: the
//! Windows certificate store (a company's or a home server's own certificate works) and the Windows proxy.

use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::typestate::AgentScope;

/// A client configuration for requests to `url`. Callers add their timeouts and redirect rules.
pub fn builder(url: &str) -> ConfigBuilder<AgentScope> {
    builder_with(url, system_proxy())
}

fn builder_with(url: &str, system: Option<SystemProxy>) -> ConfigBuilder<AgentScope> {
    let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    let b = ureq::Agent::config_builder().tls_config(tls);
    if is_this_pc(url) {
        return b.proxy(None); // an AI server on this PC is never reached through a proxy
    }
    if ureq::Proxy::try_from_env().is_some() {
        return b; // HTTPS_PROXY and friends win, as in Python (ureq applies them itself)
    }
    match system.and_then(|p| p.for_url(url)).map(|p| ureq::Proxy::new(&p)) {
        Some(Ok(p)) => b.proxy(Some(p)),
        Some(Err(e)) => {
            log::warn!("the Windows proxy setting can't be used: {e}");
            b
        }
        None => b,
    }
}

fn split(url: &str) -> (String, String) {
    let (scheme, rest) = url.split_once("://").unwrap_or(("https", url));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    (scheme.to_ascii_lowercase(), host.to_ascii_lowercase())
}

fn is_this_pc(url: &str) -> bool {
    let host = split(url).1;
    host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Settings > Network > Proxy: "host:port" or "http=host:port;https=host:port", and the addresses that skip it.
#[derive(Clone, Debug, Default)]
struct SystemProxy {
    server: String,
    bypass: String,
}

impl SystemProxy {
    fn for_url(&self, url: &str) -> Option<String> {
        let (scheme, host) = split(url);
        let skip = self.bypass.split(';').map(|p| p.trim().to_ascii_lowercase()).filter(|p| !p.is_empty()).any(|p| {
            if p == "<local>" { !host.contains('.') } else { matches(&p, &host) }
        });
        if skip {
            return None;
        }
        let server = if self.server.contains('=') {
            self.server.split(';').filter_map(|s| s.trim().split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case(&scheme))?.1.trim()
        } else {
            self.server.trim()
        };
        if server.is_empty() {
            return None;
        }
        Some(if server.contains("://") { server.to_string() } else { format!("http://{server}") })
    }
}

/// `*` stands for any text, as in the Windows "don't use the proxy for" box.
fn matches(pattern: &str, host: &str) -> bool {
    let re = format!("^{}$", regex::escape(pattern).replace(r"\*", ".*"));
    regex::Regex::new(&re).is_ok_and(|r| r.is_match(host))
}

#[cfg(windows)]
fn system_proxy() -> Option<SystemProxy> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings").ok()?;
    if k.get_value::<u32, _>("ProxyEnable").ok()? == 0 {
        return None;
    }
    Some(SystemProxy { server: k.get_value("ProxyServer").ok()?, bypass: k.get_value("ProxyOverride").unwrap_or_default() })
}

#[cfg(not(windows))]
fn system_proxy() -> Option<SystemProxy> {
    None
}

/// Why a request never got an answer, with the words Python used where `llm::plain_error` looks for them.
pub fn reason(e: &ureq::Error) -> String {
    match e {
        ureq::Error::HostNotFound => "getaddrinfo failed".into(),
        ureq::Error::Io(io) if io.raw_os_error().is_some_and(|c| (11001..=11004).contains(&c)) => format!("getaddrinfo failed: {io}"),
        ureq::Error::ConnectionFailed => "connection failed".into(),
        ureq::Error::ConnectProxyFailed(m) => format!("the proxy connection failed: {m}"),
        e => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn sys(server: &str, bypass: &str) -> SystemProxy {
        SystemProxy { server: server.into(), bypass: bypass.into() }
    }

    #[test]
    fn windows_proxy_formats_and_exceptions() {
        let p = sys("proxy.corp:8080", "*.corp;10.*;<local>");
        assert_eq!(p.for_url("https://api.anthropic.com/v1").as_deref(), Some("http://proxy.corp:8080"));
        assert_eq!(p.for_url("https://ai.corp/v1"), None);
        assert_eq!(p.for_url("http://10.1.2.3:9000/v1"), None);
        assert_eq!(p.for_url("http://nas:11434/v1"), None); // <local>: names without a dot
        let p = sys("http=a:1;https=b:2", "");
        assert_eq!(p.for_url("http://x.com/").as_deref(), Some("http://a:1"));
        assert_eq!(p.for_url("https://x.com/").as_deref(), Some("http://b:2"));
        assert_eq!(sys("ftp=c:3", "").for_url("https://x.com/"), None);
    }

    #[test]
    fn this_pc_is_recognised() {
        for u in ["http://localhost:11434/v1", "http://127.0.0.1:8080", "http://[::1]:8080/v1", "http://LOCALHOST/"] {
            assert!(is_this_pc(u), "{u}");
        }
        for u in ["https://localhost.evil.com/", "http://192.168.1.5:1234/v1", "https://api.openai.com/v1"] {
            assert!(!is_this_pc(u), "{u}");
        }
    }

    #[test]
    fn requests_go_through_the_windows_proxy_but_never_for_this_pc() {
        if ureq::Proxy::try_from_env().is_some() {
            return; // this PC's own HTTPS_PROXY would win
        }
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let (mut got, mut b) = (Vec::new(), [0u8; 2048]);
            while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                match c.read(&mut b) {
                    Ok(n) if n > 0 => got.extend_from_slice(&b[..n]),
                    _ => break,
                }
            }
            let _ = c.write_all(b"HTTP/1.1 403 no\r\nContent-Length: 0\r\n\r\n");
            String::from_utf8_lossy(&got).to_string()
        });
        let p = sys(&format!("127.0.0.1:{port}"), "");
        let a: ureq::Agent = builder_with("http://ai.example.invalid/v1", Some(p.clone())).build().into();
        let _ = a.get("http://ai.example.invalid/v1").call();
        assert!(t.join().unwrap().contains("ai.example.invalid"));

        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/v1", l.local_addr().unwrap().port());
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut b = [0u8; 2048];
            let _ = c.read(&mut b).unwrap();
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi");
        });
        let a: ureq::Agent = builder_with(&url, Some(sys("127.0.0.1:9", ""))).build().into(); // a dead proxy
        assert_eq!(a.get(&url).call().unwrap().status().as_u16(), 200);
        t.join().unwrap();
    }
}
