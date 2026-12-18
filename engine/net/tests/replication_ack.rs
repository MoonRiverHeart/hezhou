//! Drive the documented tick → game updates → encode → apply → ack sequence.
use hezhou_net::{
    EntityState, PlayerId, ReplicationClient, ReplicationConfig, ReplicationError,
    ReplicationServer, SnapshotError, DEFAULT_REPLICATION_HISTORY, SNAPSHOT_HEADER_BYTES,
};

fn entity(x: f32) -> EntityState {
    EntityState::new(1, [x, 0.0, 0.0], EntityState::IDENTITY_ROTATION, 0)
}

fn server(config: ReplicationConfig) -> (ReplicationServer, PlayerId) {
    let mut server = ReplicationServer::new(config);
    let player = PlayerId::new(1);
    server.register_client(player);
    (server, player)
}

#[test]
fn ack_tracks_the_encoded_position_and_deletion_not_the_start_of_the_tick() {
    let (mut server, player) = server(ReplicationConfig::default());
    let mut client = ReplicationClient::new();
    for x in [Some(1.0), Some(5.0), Some(1.0), None, Some(1.0), None] {
        let tick = server.tick(server.current_tick() * 16);
        if let Some(x) = x {
            server.upsert_entity(entity(x)).unwrap();
        } else {
            server.remove_entity(1);
        }
        let expected = server.snapshot();
        let packet = server.build_packet(player).unwrap();
        assert_eq!(packet.is_full, tick == 1);
        assert_eq!(server.history().last(), Some(&expected));
        let outcome = client.apply_bytes(&packet.bytes).unwrap();
        assert_eq!(client.latest(), Some(&expected));
        assert!(server.ack(player, outcome.tick).unwrap());
    }
}

#[test]
fn delayed_and_out_of_order_acks_restore_the_exact_base_after_loss() {
    let (mut server, player) = server(ReplicationConfig::default());
    let mut client = ReplicationClient::with_buffer_capacity(1);
    let steps = [Some(1.0), Some(2.0), None, Some(1.0), Some(5.0), Some(1.0)];
    for x in steps {
        let tick = server.tick(server.current_tick() * 16);
        if let Some(x) = x {
            server.upsert_entity(entity(x)).unwrap();
        } else {
            server.remove_entity(1);
        }
        let packet = server.build_packet(player).unwrap();
        if tick == 2 {
            continue; // Drop this frame. The next deletion still has to reach the receiver.
        }
        let outcome = client.apply_bytes(&packet.bytes).unwrap();
        assert_eq!(client.latest(), Some(&server.snapshot()));
        assert_eq!(outcome.gap, tick == 3);
        match tick {
            1 => assert!(server.ack(player, 1).unwrap()),
            3 => assert_eq!(outcome.baseline_tick, Some(1)),
            4 => {
                // This delta has no updates relative to frame 1. The entity
                // must reappear despite having been deleted in frame 3.
                assert_eq!(outcome.baseline_tick, Some(1));
                assert!(server.ack(player, 3).unwrap());
                assert!(!server.ack(player, 1).unwrap());
                assert_eq!(server.client_stats(player).unwrap().acked_tick, 3);
            }
            5 => {
                assert_eq!(outcome.baseline_tick, Some(3));
                assert!(server.ack(player, 5).unwrap());
            }
            6 => assert_eq!(outcome.baseline_tick, Some(5)),
            _ => unreachable!(),
        }
    }
    assert_eq!(client.stats().gaps, 1);
}

#[test]
fn a_tick_has_one_frozen_world_but_ack_eligibility_is_per_connection() {
    let (mut server, a) = server(ReplicationConfig::default());
    let b = PlayerId::new(2);
    server.register_client(b);
    server.tick(10);
    server.upsert_entity(entity(1.0)).unwrap();
    let first = server.build_packet(a).unwrap();
    assert!(!server.ack(b, first.tick()).unwrap());
    server.upsert_entity(entity(9.0)).unwrap();
    assert_eq!(server.build_packet(a).unwrap().bytes, first.bytes);
    assert_eq!(server.build_packet(b).unwrap().bytes, first.bytes);
    assert_eq!(server.history().count(), 1);
    assert!(server.ack(a, first.tick()).unwrap());
    assert!(server.ack(a, first.tick()).unwrap());
    server.unregister_client(b);
    server.register_client(b);
    assert!(!server.ack(b, first.tick()).unwrap());
    server.tick(20);
    let second = server.build_packet(a).unwrap();
    assert!(!second.is_full);
    assert!(server.build_packet(b).unwrap().is_full);
    let mut client = ReplicationClient::new();
    client.apply_bytes(&first.bytes).unwrap();
    client.apply_bytes(&second.bytes).unwrap();
    assert_eq!(client.latest(), Some(&server.snapshot()));
    server.force_full(a).unwrap();
    assert!(!server.ack(a, second.tick()).unwrap());
    server.tick(30);
    assert!(server.build_packet(a).unwrap().is_full);
}

#[test]
fn backpressure_unsent_ticks_and_expired_history_cannot_be_acknowledged() {
    let (mut server, player) = server(ReplicationConfig {
        max_snapshot_bytes: SNAPSHOT_HEADER_BYTES,
        history_limit: 2,
        ..ReplicationConfig::default()
    });
    server.tick(10);
    server.upsert_entity(entity(1.0)).unwrap();
    assert!(matches!(
        server.build_packet(player),
        Err(ReplicationError::Backpressure { .. })
    ));
    assert_eq!(server.history().count(), 0);
    assert!(!server.ack(player, 1).unwrap());
    server.clear_entities();
    server.tick(20);
    assert!(server.build_packet(player).unwrap().is_full);
    server.tick(30);
    server.tick(40);
    for tick in [2, 3, 4, u64::MAX] {
        assert!(!server.ack(player, tick).unwrap());
    }
    assert_eq!(server.client_stats(player).unwrap().acked_tick, 0);
    assert!(server.build_packet(player).unwrap().is_full);
    assert!(server.ack(player, 4).unwrap());
}

#[test]
fn long_ack_loss_recovers_with_full_frames_beyond_the_client_history_window() {
    let (mut server, player) = server(ReplicationConfig {
        full_snapshot_interval_ticks: u64::MAX,
        ..ReplicationConfig::default()
    });
    let mut client = ReplicationClient::new();
    for frame in 1..=DEFAULT_REPLICATION_HISTORY + 2 {
        server.tick(16 * frame as u64);
        server.upsert_entity(entity(frame as f32)).unwrap();
        let packet = server.build_packet(player).unwrap();
        assert_eq!(
            packet.is_full,
            frame == 1 || frame > DEFAULT_REPLICATION_HISTORY + 1
        );
        client.apply_bytes(&packet.bytes).unwrap();
        assert_eq!(client.latest(), Some(&server.snapshot()));
        if packet.is_full {
            assert!(server.ack(player, packet.tick()).unwrap());
        }
    }
    client.reset();
    server.tick(2_000);
    let delta = server.build_packet(player).unwrap();
    assert_eq!(
        client.apply_bytes(&delta.bytes),
        Err(SnapshotError::MissingBaseline)
    );
    assert!(client.pending_ack_tick().is_none());
}
