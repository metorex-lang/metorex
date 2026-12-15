use super::bytes;
use super::key_vectors::*;
use metorex::tls::Connection;
use metorex::tls::connection::{TLS1_0, TLS1_1, TLS1_2, TLS1_3};
use metorex::tls::crypto::RsaKey;
use num_bigint::BigUint;

fn key() -> RsaKey {
    RsaKey {
        modulus: BigUint::from_bytes_be(&bytes(MODULUS)),
        public_exponent: BigUint::from_bytes_be(&bytes(PUBLIC_EXPONENT)),
        private_exponent: Some(BigUint::from_bytes_be(&bytes(PRIVATE_EXPONENT))),
    }
}

fn held(mut connection: Connection, min: u16, max: u16) -> Connection {
    connection.limit_versions(min, max);
    connection
}

fn server(min: u16, max: u16) -> Connection {
    held(
        Connection::server(vec![bytes(CERTIFICATE)], key()),
        min,
        max,
    )
}

fn client(min: u16, max: u16) -> Connection {
    held(Connection::client(None), min, max)
}

/// A client and a server that have shaken hands, each trusting the chain
/// the other sent.
fn shake_hands(mut client: Connection, mut server: Connection) -> (Connection, Connection) {
    let flight = server.feed(&client.start()).unwrap().outgoing;
    client.feed(&flight).unwrap();
    let answer = client.decide_certificate(None).unwrap().outgoing;
    let mut finished = server.feed(&answer).unwrap().outgoing;
    if server.waits_for_certificate_decision() {
        finished = server.decide_certificate(None).unwrap().outgoing;
    }
    client.feed(&finished).unwrap();
    (client, server)
}

/// The record `records` starts with, header included.
fn first_record(records: &[u8]) -> Vec<u8> {
    let length = u16::from_be_bytes([records[3], records[4]]) as usize;
    records[..5 + length].to_vec()
}

/// The record with the byte `from_end` bytes before its end flipped.
fn flipped(record: &[u8], from_end: usize) -> Vec<u8> {
    let mut changed = record.to_vec();
    let at = changed.len() - from_end;
    changed[at] ^= 1;
    changed
}

/// The record with its body cut to `length` bytes.
fn cut(record: &[u8], length: usize) -> Vec<u8> {
    let mut changed = record[..5 + length].to_vec();
    changed[3..5].copy_from_slice(&(length as u16).to_be_bytes());
    changed
}

/// A pair at `version` and the record the client sends carrying nothing,
/// which holds the MAC and 11 bytes of padding.
fn empty_record(version: u16) -> (Connection, Vec<u8>) {
    let (mut client, server) = shake_hands(client(version, version), server(version, version));
    (server, first_record(&client.write(b"").unwrap()))
}

fn record_error(server: &mut Connection, record: &[u8]) -> String {
    server.feed(record).unwrap_err().message
}

/// A ClientHello naming `version` and listing `suites`, with no extensions.
fn bare_client_hello(version: u16, suites: &[u8]) -> Vec<u8> {
    let mut body = version.to_be_bytes().to_vec();
    body.extend_from_slice(&[7; 32]);
    body.push(0);
    body.extend_from_slice(&(suites.len() as u16).to_be_bytes());
    body.extend_from_slice(suites);
    body.extend_from_slice(&[1, 0]);
    let mut message = vec![1, 0];
    message.extend_from_slice(&(body.len() as u16).to_be_bytes());
    message.extend(body);
    let mut record = vec![22, 3, 1];
    record.extend_from_slice(&(message.len() as u16).to_be_bytes());
    record.extend(message);
    record
}

#[test]
fn a_client_and_a_server_held_to_tls_1_0_agree_to_it_with_aes_256_in_cbc_mode() {
    let (client, server) = shake_hands(client(TLS1_0, TLS1_0), server(TLS1_0, TLS1_0));

    assert_eq!(
        (
            client.is_established(),
            server.is_established(),
            client.version(),
            server.version(),
            client.cipher_name()
        ),
        (true, true, TLS1_0, TLS1_0, "ECDHE-RSA-AES256-SHA")
    );
}

#[test]
fn a_server_agrees_to_aes_128_when_the_client_lists_it_first() {
    let hello = bare_client_hello(TLS1_0, &[0xC0, 0x13, 0xC0, 0x14]);
    let mut server = server(TLS1_0, TLS1_0);
    server.feed(&hello).unwrap();

    assert_eq!(server.cipher_name(), "ECDHE-RSA-AES128-SHA");
}

#[test]
fn a_client_refuses_a_tls_1_0_hello_naming_the_tls_1_2_suite() {
    let mut client = client(TLS1_0, TLS1_0);
    let hello = client.start();
    let flight = server(TLS1_0, TLS1_0).feed(&hello).unwrap().outgoing;
    let suite_at = flight
        .windows(2)
        .position(|pair| pair == [0xC0, 0x14])
        .unwrap();
    let mut changed = flight.clone();
    changed[suite_at + 1] = 0x2F;

    assert_eq!(
        client.feed(&changed).unwrap_err().message,
        "no shared cipher"
    );
}

#[test]
fn a_client_and_a_server_held_to_tls_1_1_agree_to_it() {
    let (client, server) = shake_hands(client(TLS1_1, TLS1_1), server(TLS1_1, TLS1_1));

    assert_eq!((client.version(), server.version()), (TLS1_1, TLS1_1));
}

#[test]
fn a_client_offering_every_version_agrees_to_the_newest_one_a_server_allows() {
    let (client, server) = shake_hands(client(TLS1_0, TLS1_3), server(TLS1_0, TLS1_1));

    assert_eq!((client.version(), server.version()), (TLS1_1, TLS1_1));
}

#[test]
fn a_server_allowing_every_version_answers_a_client_held_to_tls_1_0() {
    let (client, server) = shake_hands(client(TLS1_0, TLS1_0), server(TLS1_0, TLS1_3));

    assert_eq!((client.version(), server.version()), (TLS1_0, TLS1_0));
}

#[test]
fn a_client_allowing_tls_1_2_refuses_a_tls_1_0_hello_marked_as_a_downgrade() {
    let mut server = server(TLS1_0, TLS1_3);
    let flight = server
        .feed(&client(TLS1_0, TLS1_0).start())
        .unwrap()
        .outgoing;
    let mut client = client(TLS1_0, TLS1_2);
    client.start();

    assert_eq!(
        client.feed(&flight).unwrap_err().message,
        "inappropriate fallback"
    );
}

#[test]
fn data_each_side_writes_under_tls_1_0_reaches_the_other_across_records() {
    let (mut client, mut server) = shake_hands(client(TLS1_0, TLS1_0), server(TLS1_0, TLS1_0));
    let large = vec![b'y'; 40_000];
    let to_server = client.write(b"a001 NOOP\r\n").unwrap();
    let to_client = server.write(&large).unwrap();

    assert_eq!(
        (
            server.feed(&to_server).unwrap().plaintext,
            client.feed(&to_client).unwrap().plaintext.len()
        ),
        (b"a001 NOOP\r\n".to_vec(), 40_000)
    );
}

#[test]
fn data_each_side_writes_under_tls_1_1_reaches_the_other_across_records() {
    let (mut client, mut server) = shake_hands(client(TLS1_1, TLS1_1), server(TLS1_1, TLS1_1));
    let large = vec![b'z'; 40_000];
    let to_server = client.write(&large).unwrap();
    let to_client = server.write(b"* OK\r\n").unwrap();

    assert_eq!(
        (
            server.feed(&to_server).unwrap().plaintext.len(),
            client.feed(&to_client).unwrap().plaintext
        ),
        (40_000, b"* OK\r\n".to_vec())
    );
}

#[test]
fn a_record_whose_plaintext_was_changed_fails_its_mac() {
    let (mut server, record) = empty_record(TLS1_1);
    // The first byte after the explicit IV's first byte: the IV, flipped,
    // flips the MAC's first byte.
    let changed = flipped(&record, record.len() - 5);

    assert_eq!(record_error(&mut server, &changed), "bad record mac");
}

#[test]
fn a_record_whose_padding_bytes_disagree_fails_its_check() {
    let (mut server, record) = empty_record(TLS1_1);
    // The second block's second-to-last byte flips the plaintext's
    // second-to-last byte, which is padding.
    let changed = flipped(&record, 16 + 2);

    assert_eq!(record_error(&mut server, &changed), "bad record mac");
}

#[test]
fn a_record_naming_more_padding_than_it_holds_fails_its_check() {
    let (mut server, record) = empty_record(TLS1_1);
    // The second block's last byte flips the padding length from 11 to 10,
    // so the byte before it, which is 11, no longer matches. Flipping a
    // higher bit names more padding than the record holds.
    let mut changed = record.clone();
    let at = changed.len() - 16 - 1;
    changed[at] ^= 0x40;

    assert_eq!(record_error(&mut server, &changed), "bad record mac");
}

#[test]
fn a_record_too_short_for_a_mac_fails_its_check() {
    let (mut server, record) = empty_record(TLS1_1);

    assert_eq!(
        record_error(&mut server, &cut(&record, 16 + 16)),
        "bad record mac"
    );
}

#[test]
fn a_record_shorter_than_its_explicit_iv_fails_its_check() {
    let (mut server, record) = empty_record(TLS1_1);

    assert_eq!(
        record_error(&mut server, &cut(&record, 8)),
        "bad record mac"
    );
}

#[test]
fn a_tls_1_0_record_cut_inside_a_block_fails_its_check() {
    let (mut server, record) = empty_record(TLS1_0);

    assert_eq!(
        record_error(&mut server, &cut(&record, 24)),
        "bad record mac"
    );
}

#[test]
fn a_changed_tls_1_0_record_fails_its_check() {
    let (mut server, record) = empty_record(TLS1_0);

    assert_eq!(
        record_error(&mut server, &flipped(&record, 20)),
        "bad record mac"
    );
}

#[test]
fn a_client_refuses_a_tls_1_0_key_exchange_whose_signature_was_changed() {
    let mut server = server(TLS1_0, TLS1_0);
    let mut client = client(TLS1_0, TLS1_0);
    let flight = server.feed(&client.start()).unwrap().outgoing;
    // The flight ends with the signature, then ServerHelloDone's 4 bytes.
    let changed = flipped(&flight, 10);

    assert_eq!(client.feed(&changed).unwrap_err().message, "bad signature");
}

#[test]
fn a_client_refuses_a_tls_1_2_key_exchange_naming_no_signature_scheme() {
    let mut server = server(0, TLS1_2);
    let mut client = client(0, TLS1_2);
    let flight = server.feed(&client.start()).unwrap().outgoing;
    let parameters = flight
        .windows(4)
        .position(|window| window == [3, 0, 0x1d, 32])
        .unwrap();
    let mut changed = flight.clone();
    changed[parameters + 36..parameters + 38].copy_from_slice(&[0, 0]);

    assert_eq!(client.feed(&changed).unwrap_err().message, "bad signature");
}

#[test]
fn a_tls_1_0_server_holds_the_certificate_a_client_proves_with_md5_and_sha1() {
    let client = client(TLS1_0, TLS1_0).with_client_certificate(vec![bytes(CERTIFICATE)], key());
    let server = server(TLS1_0, TLS1_0).requesting_certificate(true);
    let (client, server) = shake_hands(client, server);

    assert_eq!(
        (
            client.is_established(),
            server.is_established(),
            server.peer_certificates.len()
        ),
        (true, true, 1)
    );
}

#[test]
fn a_tls_1_0_session_resumes_from_its_ticket() {
    let (mut first, _) = shake_hands(client(TLS1_0, TLS1_0), server(TLS1_0, TLS1_0));
    let session = first.take_new_sessions().remove(0);
    let mut client = client(TLS1_0, TLS1_0);
    client.offer_session(session);
    let (client, server) = shake_hands(client, server(TLS1_0, TLS1_0));

    assert_eq!(
        (client.is_resumed(), server.is_resumed(), client.version()),
        (true, true, TLS1_0)
    );
}

#[test]
fn a_server_refuses_a_tls_1_0_client_without_the_cbc_suite() {
    let hello = bare_client_hello(TLS1_0, &[0xC0, 0x2F]);

    assert_eq!(
        server(TLS1_0, TLS1_3).feed(&hello).unwrap_err().message,
        "no shared cipher"
    );
}

#[test]
fn a_server_answers_a_tls_1_0_hello_with_no_extensions_in_tls_1_0_records() {
    let hello = bare_client_hello(TLS1_0, &[0xC0, 0x13]);
    let flight = server(TLS1_0, TLS1_0).feed(&hello).unwrap().outgoing;

    assert_eq!(&flight[..3], &[22, 3, 1]);
}

#[test]
fn a_server_held_to_tls_1_2_refuses_a_client_held_to_tls_1_0() {
    let hello = client(TLS1_0, TLS1_0).start();

    assert_eq!(
        server(TLS1_2, TLS1_3).feed(&hello).unwrap_err().message,
        "unsupported protocol"
    );
}

#[test]
fn a_client_held_to_tls_1_0_refuses_a_server_choosing_tls_1_2() {
    let flight = server(TLS1_2, TLS1_2)
        .feed(&client(TLS1_0, TLS1_2).start())
        .unwrap()
        .outgoing;
    let mut client = client(TLS1_0, TLS1_0);
    client.start();

    assert_eq!(
        client.feed(&flight).unwrap_err().message,
        "unsupported protocol"
    );
}

#[test]
fn a_client_held_to_aes_128_shakes_hands_with_it() {
    let mut client = client(TLS1_0, TLS1_0);
    client.limit_cbc_suites(&["ECDHE-RSA-AES128-SHA".to_string()]);
    let (client, server) = shake_hands(client, server(TLS1_0, TLS1_0));

    assert_eq!(
        (server.is_established(), client.cipher_name()),
        (true, "ECDHE-RSA-AES128-SHA")
    );
}
