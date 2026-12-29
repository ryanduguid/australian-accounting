// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Anonymous labels for the existing rate limiter. The address stays in the request.

use std::net::IpAddr;

/// Outbound blocks published at https://platform.claude.com/docs/en/api/ip-addresses.
/// A match does not identify a customer. Incoming API ranges do not belong here.
pub(super) fn range(address: Option<&str>) -> &'static str {
    let Some(ip) = address.and_then(|s| s.parse::<IpAddr>().ok()) else {
        return "unknown";
    };
    if let IpAddr::V4(v4) = ip.to_canonical()
        && matches!(
            v4.octets(),
            [160, 79, 104..=111, _] | [153, 61, 208..=223, _]
        )
    {
        return "published";
    }
    "other"
}

#[cfg(test)]
mod tests {
    use super::range;
    use crate::{REPLY_LIMIT, Reply};
    use serde_json::json;

    #[test]
    fn only_current_outbound_blocks_match() {
        for address in [
            "160.79.104.0",
            "160.79.111.255",
            "153.61.208.0",
            "153.61.223.255",
            "::ffff:153.61.216.0",
        ] {
            assert_eq!(range(Some(address)), "published");
        }
        for address in [
            "160.79.103.255",
            "160.79.112.0",
            "153.61.207.255",
            "153.61.224.0",
            "2607:6bc0::1",
            "2001:db8::1",
        ] {
            assert_eq!(range(Some(address)), "other");
        }
        for address in [
            None,
            Some(""),
            Some("invalid"),
            Some("160.79.104.1, 192.0.2.1"),
        ] {
            assert_eq!(range(address), "unknown");
        }
    }

    #[test]
    fn usage_labels_are_static_and_oversized_results_count_as_failures() {
        let tool = "get_data_freshness";
        let good = json!({"ok":true});
        assert_eq!(
            Reply::json_for(200, &good, Some(tool)).usage,
            Some((tool, true))
        );
        assert_eq!(Reply::json_for(200, &good, Some("user text")).usage, None);
        assert_eq!(Reply::json(200, &good).usage, None);
        let large = json!({"ok":true, "text":"x".repeat(REPLY_LIMIT)});
        let rpc =
            json!({"jsonrpc":"2.0","id":1,"result":{"isError":false,"structuredContent":large}});
        for value in [&large, &rpc] {
            assert_eq!(
                Reply::json_for(200, value, Some(tool)).usage,
                Some((tool, false))
            );
        }
    }
}
