use sagat_domain::{
    database::ConnectionStatus,
    managed_catalog::{CatalogError, CatalogStatus, matches_pin, next_revision, replay_revision},
    resources::ResourceStatus,
};

#[test]
fn connections_and_resources_share_one_lifecycle_and_cas_order() {
    use CatalogStatus::{Active, Deleted, Paused};
    let active: ResourceStatus = ConnectionStatus::Active;
    assert_eq!(active.as_str(), "ACTIVE");
    assert_eq!(next_revision(None, 0, active), Ok(1));
    assert_eq!(next_revision(None, 0, Deleted), Err(CatalogError::Missing));
    assert_eq!(next_revision(None, 1, Deleted), Err(CatalogError::Stale(0)));
    assert_eq!(next_revision(Some((1, active)), 1, Paused), Ok(2));
    assert_eq!(next_revision(Some((2, Paused)), 2, Active), Ok(3));
    for status in [Active, Paused, Deleted] {
        for expected in [0, 3] {
            assert_eq!(
                next_revision(Some((3, Deleted)), expected, status),
                Err(CatalogError::Missing)
            );
        }
        assert_eq!(
            next_revision(Some((1000, active)), 999, status),
            Err(CatalogError::Stale(1000))
        );
    }
}

#[test]
fn every_resource_transition_agrees_with_the_connection_writer() {
    use CatalogStatus::{Active, Deleted, Paused};
    for current in [Active, Paused, Deleted] {
        for requested in [Active, Paused, Deleted] {
            let allowed = current != Deleted;
            assert_eq!(
                ResourceStatus::transition_to(current, requested).is_ok(),
                allowed,
                "resource {current:?} to {requested:?}"
            );
            assert_eq!(
                next_revision(Some((1, current)), 1, requested).is_ok(),
                allowed,
                "connection {current:?} to {requested:?}"
            );
        }
    }
}

#[test]
fn reaching_the_revision_limit_still_allows_a_tombstone() {
    use CatalogStatus::{Active, Deleted, Paused};
    for current in [Active, Paused] {
        assert_eq!(next_revision(Some((999, current)), 999, Active), Ok(1000));
        for next in [Active, Paused] {
            assert_eq!(
                next_revision(Some((1000, current)), 1000, next),
                Err(CatalogError::Limit)
            );
        }
        assert_eq!(
            next_revision(Some((1000, current)), 1000, Deleted),
            Ok(1001)
        );
        assert_eq!(
            next_revision(Some((u32::MAX, current)), u32::MAX, Deleted),
            Err(CatalogError::Limit)
        );
    }
}

#[test]
fn a_scoped_receipt_matches_only_the_original_body_and_predecessor() {
    use CatalogStatus::{Active, Deleted, Paused};
    let replay = |expected, same_body, current| replay_revision(4, expected, same_body, current);
    assert_eq!(replay(3, true, Active), Ok(4));
    assert_eq!(replay(3, true, Paused), Ok(4));
    assert_eq!(replay(3, true, Deleted), Err(CatalogError::Missing));
    for current in [Active, Paused, Deleted] {
        assert_eq!(replay(3, false, current), Err(CatalogError::Reused));
        assert_eq!(replay(4, true, current), Err(CatalogError::Reused));
        assert_eq!(replay(u32::MAX, true, current), Err(CatalogError::Reused));
    }
}

#[test]
fn admission_checks_both_the_identity_and_the_revision_even_for_explicit_references() {
    let resolved = (42, 3);
    assert!(matches_pin(None, None, resolved));
    assert!(matches_pin(None, Some(3), resolved));
    assert!(matches_pin(Some(resolved), None, resolved));
    assert!(matches_pin(Some(resolved), Some(3), resolved));
    assert!(!matches_pin(Some((12, 3)), Some(3), resolved));
    assert!(!matches_pin(Some((42, 2)), None, resolved));
    assert!(!matches_pin(Some(resolved), Some(4), resolved));
    assert!(!matches_pin(None, Some(u32::MAX), resolved));
    assert!(!matches_pin(None, None, (42, 0)));
}
