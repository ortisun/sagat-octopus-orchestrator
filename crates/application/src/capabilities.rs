//! Workflow fields that this replica accepts for publication.
//! These switches are independent of a caller's permissions and worker protocol.

#[derive(Clone, Copy, Debug, Default)]
pub struct CapabilitySwitches {
    pub collection_operators: bool,
    pub reset_reapply: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdvertisedCapability {
    CollectionOperators,
    ResetReapply,
}

impl AdvertisedCapability {
    pub const ALL: [Self; 2] = [Self::CollectionOperators, Self::ResetReapply];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CollectionOperators => "workflow.collection-operators",
            Self::ResetReapply => "workflow.reset-reapply",
        }
    }
}

/// Keep the wire order stable across restarts and tenants.
#[must_use]
pub fn advertised_capabilities(switches: &CapabilitySwitches) -> Vec<AdvertisedCapability> {
    AdvertisedCapability::ALL
        .into_iter()
        .filter(|name| match name {
            AdvertisedCapability::CollectionOperators => switches.collection_operators,
            AdvertisedCapability::ResetReapply => switches.reset_reapply,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_switches_are_independent() {
        use AdvertisedCapability::{CollectionOperators, ResetReapply};
        for (collection_operators, reset_reapply, expected) in [
            (false, false, vec![]),
            (true, false, vec![CollectionOperators]),
            (false, true, vec![ResetReapply]),
            (true, true, vec![CollectionOperators, ResetReapply]),
        ] {
            assert_eq!(
                advertised_capabilities(&CapabilitySwitches {
                    collection_operators,
                    reset_reapply,
                }),
                expected
            );
        }
    }
}
