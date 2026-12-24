// SPDX-License-Identifier: MIT OR Apache-2.0

//! Minecraft Java service discovery, shared by status and login connections.

use std::io;
use std::net::IpAddr;
use std::time::Duration;

use hickory_resolver::proto::rr::rdata::SRV;
use hickory_resolver::proto::rr::RData;
use hickory_resolver::TokioResolver;

const DEFAULT_PORT: u16 = 25565;
// Leave time for a direct connection if DNS is slow (the server list allows
// five seconds for the whole connect step).
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) async fn minecraft_target(host: &str, port: u16) -> io::Result<Option<(String, u16)>> {
    let Some(query) = srv_query(host, port) else {
        return Ok(None);
    };
    let Ok(builder) = TokioResolver::builder_tokio() else {
        return Ok(None);
    };
    let Ok(resolver) = builder.build() else {
        return Ok(None);
    };
    let Ok(Ok(records)) = tokio::time::timeout(LOOKUP_TIMEOUT, resolver.srv_lookup(query)).await
    else {
        // Like vanilla, a missing or failed SRV lookup leaves the address as typed.
        return Ok(None);
    };
    srv_target(
        records
            .answers()
            .iter()
            .filter_map(|record| match &record.data {
                RData::SRV(service) => Some(service),
                _ => None,
            }),
    )
}

fn srv_query(host: &str, port: u16) -> Option<String> {
    if port != DEFAULT_PORT || host.parse::<IpAddr>().is_ok() {
        return None;
    }
    Some(format!("_minecraft._tcp.{}.", host.trim_end_matches('.')))
}

fn srv_target<'a>(records: impl Iterator<Item = &'a SRV>) -> io::Result<Option<(String, u16)>> {
    let Some(record) = records.min_by_key(|record| record.priority) else {
        return Ok(None);
    };
    if record.target.is_root() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "DNS SRV record marks the Minecraft service unavailable",
        ));
    }
    let host = record.target.to_ascii();
    Ok(Some((host.trim_end_matches('.').to_owned(), record.port)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_resolver::proto::rr::Name;

    #[test]
    fn srv_is_queried_only_for_dns_names_on_the_default_minecraft_port() {
        assert_eq!(
            srv_query("play.example.com.", DEFAULT_PORT).as_deref(),
            Some("_minecraft._tcp.play.example.com.")
        );
        assert_eq!(srv_query("play.example.com", 5886), None);
        assert_eq!(srv_query("127.0.0.1", DEFAULT_PORT), None);
        assert_eq!(srv_query("::1", DEFAULT_PORT), None);
    }

    #[test]
    fn srv_uses_the_target_host_and_port_from_the_record_with_lowest_priority() {
        let primary = SRV::new(0, 5, 5886, Name::from_ascii("primary.example.").unwrap());
        let backup = SRV::new(10, 1, 25565, Name::from_ascii("backup.example.").unwrap());
        assert_eq!(
            srv_target([&backup, &primary].into_iter()).unwrap(),
            Some(("primary.example".to_owned(), 5886))
        );
        assert_eq!(srv_target(std::iter::empty()).unwrap(), None);
        let unavailable = SRV::new(0, 0, 0, Name::root());
        assert!(srv_target([&unavailable].into_iter()).is_err());
    }
}
