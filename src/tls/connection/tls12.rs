// The TLS 1.2 handshake (RFC 5246) with ECDHE over X25519 (RFC 8422) and
// AES-128-GCM records (RFC 5288), and the TLS 1.0 and 1.1 handshakes (RFC
// 2246 and 4346) it grew from, with AES-128-CBC records and HMAC-SHA1. The
// hellos are read in connection.rs, which hands over here once both sides
// agree to one of them.

use super::*;

/// The bytes of the master secret and of each Finished's verify_data.
const MASTER_SECRET_LENGTH: usize = 48;
const VERIFY_DATA_LENGTH: usize = 12;
/// A key block holds two 16-byte keys and two 4-byte salts. Under TLS 1.0
/// and 1.1 it holds two MAC keys first, and the IVs TLS 1.0 starts each
/// direction's chain from last.
const KEY_LENGTH: usize = 16;
const SALT_LENGTH: usize = 4;
/// The certificate_type a CertificateRequest asks for RSA keys by.
const RSA_SIGN: u8 = 1;

impl Connection {
    pub(super) fn handle_tls12_handshake(
        &mut self,
        message: &[u8],
        progress: &mut Progress,
    ) -> Result<(), TlsError> {
        let kind = message[0];
        let body = &message[4..];
        match (self.stage, kind) {
            (Stage::WaitCertificate, CERTIFICATE) => {
                let chain = Self::tls12_certificate_chain(body)?;
                if chain.is_empty() {
                    return Err(failure(
                        alert::BAD_CERTIFICATE,
                        "peer did not return a certificate",
                    ));
                }
                self.peer_certificates = chain;
                self.transcript.extend_from_slice(message);
                self.stage = Stage::WaitServerKeyExchange;
                Ok(())
            }
            (Stage::WaitServerKeyExchange, SERVER_KEY_EXCHANGE) => {
                self.read_server_key_exchange(message, body)
            }
            (Stage::WaitServerHelloDone, CERTIFICATE_REQUEST) => {
                self.certificate_request = Some(Vec::new());
                self.transcript.extend_from_slice(message);
                Ok(())
            }
            (Stage::WaitServerHelloDone, SERVER_HELLO_DONE) => {
                self.transcript.extend_from_slice(message);
                self.send_tls12_client_flight(progress)
            }
            (Stage::WaitServerFinished, NEW_SESSION_TICKET) if self.ticket_expected => {
                let mut reader = Reader::new(body);
                let lifetime = reader.number(4)? as u32;
                let ticket = reader.vector(2)?.to_vec();
                self.tls12_ticket = Some((lifetime, ticket));
                self.transcript.extend_from_slice(message);
                Ok(())
            }
            (Stage::WaitServerFinished, FINISHED) => {
                self.check_tls12_finished(message, "server finished")?;
                if self.resumed {
                    self.send_tls12_change_and_finished("client finished", progress);
                }
                self.stage = Stage::Established;
                self.hold_tls12_session();
                Ok(())
            }
            (Stage::WaitClientCertificate, CERTIFICATE) => {
                let chain = Self::tls12_certificate_chain(body)?;
                if chain.is_empty() && self.require_certificate {
                    return Err(failure(
                        alert::HANDSHAKE_FAILURE,
                        "peer did not return a certificate",
                    ));
                }
                self.peer_certificates = chain;
                self.transcript.extend_from_slice(message);
                self.stage = Stage::WaitClientKeyExchange;
                Ok(())
            }
            (Stage::WaitClientKeyExchange, CLIENT_KEY_EXCHANGE) => {
                self.read_client_key_exchange(message, body)
            }
            (Stage::WaitClientCertificateVerify, CERTIFICATE_VERIFY) => {
                let mut reader = Reader::new(body);
                let scheme = self.signed_scheme(&mut reader)?;
                let signature = reader.vector(2)?;
                let signed = self.transcript.clone();
                self.check_signature(scheme, &signed, signature)?;
                self.transcript.extend_from_slice(message);
                self.stage = Stage::WaitCertificateDecision;
                self.after_decision = Stage::WaitClientFinished;
                Ok(())
            }
            (Stage::WaitClientFinished, FINISHED) => {
                self.check_tls12_finished(message, "client finished")?;
                if !self.resumed {
                    if self.ticket_expected {
                        let ticket = self.tls12_ticket_message();
                        self.transcript.extend_from_slice(&ticket);
                        progress
                            .outgoing
                            .extend(self.plain_record(HANDSHAKE, &ticket));
                    }
                    self.send_tls12_change_and_finished("server finished", progress);
                }
                self.stage = Stage::Established;
                self.hold_tls12_session();
                Ok(())
            }
            _ => Err(failure(alert::UNEXPECTED_MESSAGE, "unexpected message")),
        }
    }

    /// A client takes the server's TLS 1.2 answer, which a server able to
    /// speak TLS 1.3 marks in its random when the client offered TLS 1.3.
    pub(super) fn read_tls12_server_hello(
        &mut self,
        message: &[u8],
        suite: u16,
        version: u16,
    ) -> Result<(), TlsError> {
        self.version = version;
        let spoken = if version < TLS1_2 {
            self.suite = suite;
            self.cbc_suites.contains(&suite)
        } else {
            suite == TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
        };
        if !spoken {
            return Err(failure(alert::HANDSHAKE_FAILURE, "no shared cipher"));
        }
        let marked = &self.server_random[24..];
        if (self.max_version >= TLS1_3 && marked == DOWNGRADE_TO_TLS1_2)
            || (self.max_version >= TLS1_2 && version < TLS1_2 && marked == DOWNGRADE_TO_TLS1_1)
        {
            return Err(failure(alert::ILLEGAL_PARAMETER, "inappropriate fallback"));
        }
        self.transcript.extend_from_slice(message);
        if let Some(session) = self
            .offered_session
            .clone()
            .filter(|held| held.version == version)
            && self.server_session_id == self.sent_session_id
        {
            self.resumed = true;
            self.master_secret = session.secret.clone();
            self.peer_certificates = session.peer_certificates.clone();
            self.session = Some(session);
            let (client, server) = self.tls12_directions();
            self.pending_reading = Some(server);
            self.pending_writing = Some(client);
            self.stage = Stage::WaitServerFinished;
            return Ok(());
        }
        self.stage = Stage::WaitCertificate;
        Ok(())
    }

    /// This side's ChangeCipherSpec, then its Finished under the new keys.
    fn send_tls12_change_and_finished(&mut self, label: &str, progress: &mut Progress) {
        progress
            .outgoing
            .extend(self.plain_record(CHANGE_CIPHER_SPEC, &[1]));
        self.writing = self.pending_writing.take();
        let finished = self.tls12_finished(label);
        self.transcript.extend_from_slice(&finished);
        progress
            .outgoing
            .extend(self.sealed_records(HANDSHAKE, &finished));
    }

    /// A server resumes the session a client's ticket holds: its hello
    /// echoes the client's session id, and its ChangeCipherSpec and
    /// Finished follow at once.
    pub(super) fn resume_tls12_session(
        &mut self,
        session: Session,
        session_id: Vec<u8>,
        progress: &mut Progress,
    ) -> Result<(), TlsError> {
        self.version = session.version;
        self.suite = session.suite;
        self.resumed = true;
        self.ticket_expected = false;
        self.master_secret = session.secret.clone();
        self.peer_certificates = session.peer_certificates.clone();
        self.session = Some(session);
        let hello = self.tls12_server_hello(&session_id);
        self.transcript.extend_from_slice(&hello);
        progress
            .outgoing
            .extend(self.plain_record(HANDSHAKE, &hello));
        let (client, server) = self.tls12_directions();
        self.pending_reading = Some(client);
        self.pending_writing = Some(server);
        self.send_tls12_change_and_finished("server finished", progress);
        self.stage = Stage::WaitClientFinished;
        Ok(())
    }

    /// A NewSessionTicket holding the session, sealed with the server's
    /// ticket key.
    fn tls12_ticket_message(&self) -> Vec<u8> {
        let session = Session {
            version: self.version,
            suite: self.tls12_suite(),
            id: Vec::new(),
            secret: self.master_secret.clone(),
            ticket: Vec::new(),
            age_add: 0,
            issued_at: now_in_milliseconds(),
            lifetime: TICKET_LIFETIME,
            peer_certificates: self.peer_certificates.clone(),
        };
        let mut body = TICKET_LIFETIME.to_be_bytes().to_vec();
        body.extend(with_length(2, &Self::seal_ticket(&session)));
        handshake_message(NEW_SESSION_TICKET, &body)
    }

    /// The session a TLS 1.2 connection runs in, which a client hands to
    /// the program when the server gave it a way to resume.
    fn hold_tls12_session(&mut self) {
        // A resumed session goes on with the ticket it was offered with.
        let ticket = self.tls12_ticket.take();
        if self.resumed {
            return;
        }
        let (lifetime, ticket) = ticket.unwrap_or((TICKET_LIFETIME, Vec::new()));
        // A client names a session it has only a ticket for by the ticket's
        // hash, as OpenSSL does.
        let id = Some(self.server_session_id.clone())
            .filter(|id| !id.is_empty() || ticket.is_empty())
            .unwrap_or_else(|| sha256(&ticket).to_vec());
        let resumable = !id.is_empty();
        let session = Session {
            version: self.version,
            suite: self.tls12_suite(),
            id,
            secret: self.master_secret.clone(),
            ticket,
            age_add: 0,
            issued_at: now_in_milliseconds(),
            lifetime,
            peer_certificates: self.peer_certificates.clone(),
        };
        if self.is_client && resumable {
            self.new_sessions.push(session.clone());
        }
        self.session = Some(session);
    }

    /// The certificates of a TLS 1.2 Certificate message, leaf first.
    fn tls12_certificate_chain(body: &[u8]) -> Result<Vec<Vec<u8>>, TlsError> {
        let mut list = Reader::new(Reader::new(body).vector(3)?);
        let mut chain = Vec::new();
        while !list.done() {
            chain.push(list.vector(3)?.to_vec());
        }
        Ok(chain)
    }

    fn tls12_certificate_message(&self) -> Vec<u8> {
        let list: Vec<u8> = self
            .certificates
            .iter()
            .flat_map(|certificate| with_length(3, certificate))
            .collect();
        handshake_message(CERTIFICATE, &with_length(3, &list))
    }

    /// Check what the peer signed with the key of the leaf it sent.
    fn check_signature(
        &self,
        scheme: u16,
        signed: &[u8],
        signature: &[u8],
    ) -> Result<(), TlsError> {
        let Some(key) = self
            .peer_certificates
            .first()
            .and_then(|leaf| super::super::certificate::rsa_public_key(leaf))
        else {
            return Err(failure(
                alert::BAD_CERTIFICATE,
                "unsupported certificate key",
            ));
        };
        let proved = match scheme {
            RSA_PSS_RSAE_SHA256 => key.verify_pss(signed, signature),
            RSA_PKCS1_SHA256 => {
                key.verify_pkcs1(&crypto::SHA256_DIGEST_INFO, &sha256(signed), signature)
            }
            RSA_PKCS1_MD5_SHA1 if self.version < TLS1_2 => {
                key.verify_pkcs1(&[], &crypto::md5_sha1(signed), signature)
            }
            _ => false,
        };
        if proved {
            Ok(())
        } else {
            Err(failure(alert::DECRYPT_ERROR, "bad signature"))
        }
    }

    /// The scheme and signature over `signed`, made with this side's key.
    /// TLS 1.0 and 1.1 name no scheme, and sign the MD5 and SHA-1 digests
    /// with no DigestInfo.
    fn tls12_signature(&self, scheme: u16, signed: &[u8]) -> Result<Vec<u8>, TlsError> {
        let legacy = self.version < TLS1_2;
        let signature = self
            .private_key
            .as_ref()
            .and_then(|key| match scheme {
                _ if legacy => key.sign_pkcs1(&[], &crypto::md5_sha1(signed)),
                RSA_PSS_RSAE_SHA256 => key.sign_pss(signed, &random_bytes::<HASH_LENGTH>()),
                _ => key.sign_pkcs1(&crypto::SHA256_DIGEST_INFO, &sha256(signed)),
            })
            .ok_or_else(|| failure(alert::INTERNAL_ERROR, "the key could not sign"))?;
        let mut written = if legacy {
            Vec::new()
        } else {
            scheme.to_be_bytes().to_vec()
        };
        written.extend(with_length(2, &signature));
        Ok(written)
    }

    /// The scheme a signature is made with: the one it names under TLS 1.2,
    /// and MD5 and SHA-1 under TLS 1.0 and 1.1, which name none.
    fn signed_scheme(&self, reader: &mut Reader) -> Result<u16, TlsError> {
        if self.version < TLS1_2 {
            return Ok(RSA_PKCS1_MD5_SHA1);
        }
        Ok(reader.number(2)? as u16)
    }

    /// The cipher suite agreed on: the CBC suite chosen under TLS 1.0 and
    /// 1.1, and the one GCM suite TLS 1.2 speaks.
    pub(super) fn tls12_suite(&self) -> u16 {
        if self.version < TLS1_2 {
            self.suite
        } else {
            TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
        }
    }

    /// The PRF of the version agreed on.
    fn version_prf(&self, secret: &[u8], label: &str, seed: &[u8], length: usize) -> Vec<u8> {
        if self.version < TLS1_2 {
            crypto::legacy_prf(secret, label, seed, length)
        } else {
            crypto::prf(secret, label, seed, length)
        }
    }

    /// The ECDHE parameters of a ServerKeyExchange: the curve and the
    /// server's public key.
    fn key_exchange_parameters(&self) -> Vec<u8> {
        let mut parameters = vec![NAMED_CURVE];
        push_u16(&mut parameters, GROUP_X25519);
        parameters.extend(with_length(1, &x25519::public_key(&self.secret_key)));
        parameters
    }

    /// What a ServerKeyExchange signs: both randoms, then the parameters.
    fn key_exchange_signed(&self, parameters: &[u8]) -> Vec<u8> {
        let mut signed = self.client_random.to_vec();
        signed.extend_from_slice(&self.server_random);
        signed.extend_from_slice(parameters);
        signed
    }

    fn read_server_key_exchange(&mut self, message: &[u8], body: &[u8]) -> Result<(), TlsError> {
        let mut reader = Reader::new(body);
        let curve_type = reader.number(1)? as u8;
        let group = reader.number(2)? as u16;
        let point = reader.vector(1)?;
        if curve_type != NAMED_CURVE || group != GROUP_X25519 || point.len() != 32 {
            return Err(failure(alert::ILLEGAL_PARAMETER, "wrong curve"));
        }
        let parameters = &body[..reader.at];
        let scheme = self.signed_scheme(&mut reader)?;
        let signature = reader.vector(2)?;
        self.check_signature(scheme, &self.key_exchange_signed(parameters), signature)?;
        self.server_share.copy_from_slice(point);
        self.transcript.extend_from_slice(message);
        self.stage = Stage::WaitCertificateDecision;
        self.after_decision = Stage::WaitServerHelloDone;
        Ok(())
    }

    /// Derive the master secret from the X25519 secret, then the keys each
    /// side writes with. Answers the client's and the server's directions.
    fn enter_tls12_keys(&mut self, peer_share: &[u8; 32]) -> (Direction, Direction) {
        let premaster = x25519::x25519(&self.secret_key, peer_share);
        let mut randoms = self.client_random.to_vec();
        randoms.extend_from_slice(&self.server_random);
        self.master_secret =
            self.version_prf(&premaster, "master secret", &randoms, MASTER_SECRET_LENGTH);
        self.tls12_directions()
    }

    /// The keys each side writes with, from the master secret and both
    /// randoms. Answers the client's and the server's directions.
    fn tls12_directions(&self) -> (Direction, Direction) {
        let mut seed = self.server_random.to_vec();
        seed.extend_from_slice(&self.client_random);
        if self.version < TLS1_2 {
            let key_length = if self.suite == TLS_ECDHE_RSA_WITH_AES_256_CBC_SHA {
                2 * KEY_LENGTH
            } else {
                KEY_LENGTH
            };
            let block = crypto::legacy_prf(
                &self.master_secret,
                "key expansion",
                &seed,
                2 * (MAC_LENGTH + key_length + CBC_BLOCK),
            );
            let (macs, rest) = block.split_at(2 * MAC_LENGTH);
            let (keys, ivs) = rest.split_at(2 * key_length);
            let direction = |at: usize| {
                Direction::legacy(
                    self.version,
                    &macs[at * MAC_LENGTH..(at + 1) * MAC_LENGTH],
                    &keys[at * key_length..(at + 1) * key_length],
                    &ivs[at * CBC_BLOCK..(at + 1) * CBC_BLOCK],
                )
            };
            return (direction(0), direction(1));
        }
        let block = crypto::prf(
            &self.master_secret,
            "key expansion",
            &seed,
            2 * (KEY_LENGTH + SALT_LENGTH),
        );
        let (keys, salts) = block.split_at(2 * KEY_LENGTH);
        (
            Direction::tls12(&keys[..KEY_LENGTH], &salts[..SALT_LENGTH]),
            Direction::tls12(&keys[KEY_LENGTH..], &salts[SALT_LENGTH..]),
        )
    }

    fn tls12_finished(&self, label: &str) -> Vec<u8> {
        let digest = if self.version < TLS1_2 {
            crypto::md5_sha1(&self.transcript)
        } else {
            sha256(&self.transcript)
        };
        let verify_data = self.version_prf(&self.master_secret, label, &digest, VERIFY_DATA_LENGTH);
        handshake_message(FINISHED, &verify_data)
    }

    /// Check the peer's Finished, which must come after its ChangeCipherSpec.
    fn check_tls12_finished(&mut self, message: &[u8], label: &str) -> Result<(), TlsError> {
        if self.pending_reading.is_some() {
            return Err(failure(alert::UNEXPECTED_MESSAGE, "unexpected message"));
        }
        if message != self.tls12_finished(label) {
            return Err(failure(alert::DECRYPT_ERROR, "digest check failed"));
        }
        self.transcript.extend_from_slice(message);
        Ok(())
    }

    /// After ServerHelloDone a client sends its certificate when asked, its
    /// key share, its proof of the certificate, then ChangeCipherSpec and
    /// its Finished.
    fn send_tls12_client_flight(&mut self, progress: &mut Progress) -> Result<(), TlsError> {
        let mut flight = Vec::new();
        let asked = self.certificate_request.take().is_some();
        if asked {
            let certificate = self.tls12_certificate_message();
            self.transcript.extend_from_slice(&certificate);
            flight.extend(certificate);
        }
        let exchange = handshake_message(
            CLIENT_KEY_EXCHANGE,
            &with_length(1, &x25519::public_key(&self.secret_key)),
        );
        self.transcript.extend_from_slice(&exchange);
        flight.extend(exchange);
        if asked && !self.certificates.is_empty() {
            let signed = self.tls12_signature(RSA_PSS_RSAE_SHA256, &self.transcript)?;
            let verify = handshake_message(CERTIFICATE_VERIFY, &signed);
            self.transcript.extend_from_slice(&verify);
            flight.extend(verify);
        }
        let server_share = self.server_share;
        let (client, server) = self.enter_tls12_keys(&server_share);
        progress
            .outgoing
            .extend(self.plain_record(HANDSHAKE, &flight));
        progress
            .outgoing
            .extend(self.plain_record(CHANGE_CIPHER_SPEC, &[1]));
        self.writing = Some(client);
        let finished = self.tls12_finished("client finished");
        self.transcript.extend_from_slice(&finished);
        progress
            .outgoing
            .extend(self.sealed_records(HANDSHAKE, &finished));
        self.pending_reading = Some(server);
        self.stage = Stage::WaitServerFinished;
        Ok(())
    }

    /// A server answers a TLS 1.2 ClientHello with its hello, certificate,
    /// key share, any certificate request, and ServerHelloDone.
    pub(super) fn send_tls12_server_flight(
        &mut self,
        version: u16,
        progress: &mut Progress,
    ) -> Result<(), TlsError> {
        self.version = version;
        if version < TLS1_2 && self.max_version >= TLS1_2 {
            self.server_random[24..].copy_from_slice(DOWNGRADE_TO_TLS1_1);
        } else if version == TLS1_2 && self.max_version >= TLS1_3 {
            self.server_random[24..].copy_from_slice(DOWNGRADE_TO_TLS1_2);
        }
        let mut flight = self.tls12_server_hello(&[]);
        flight.extend(self.tls12_certificate_message());
        let parameters = self.key_exchange_parameters();
        let mut exchange = parameters.clone();
        exchange.extend(self.tls12_signature(
            self.signature_scheme,
            &self.key_exchange_signed(&parameters),
        )?);
        flight.extend(handshake_message(SERVER_KEY_EXCHANGE, &exchange));
        if self.request_certificate {
            let mut request = with_length(1, &[RSA_SIGN]);
            if version == TLS1_2 {
                let mut algorithms = RSA_PSS_RSAE_SHA256.to_be_bytes().to_vec();
                push_u16(&mut algorithms, RSA_PKCS1_SHA256);
                request.extend(with_length(2, &algorithms));
            }
            request.extend(with_length(2, &[]));
            flight.extend(handshake_message(CERTIFICATE_REQUEST, &request));
        }
        flight.extend(handshake_message(SERVER_HELLO_DONE, &[]));
        self.transcript.extend_from_slice(&flight);
        progress
            .outgoing
            .extend(self.plain_record(HANDSHAKE, &flight));
        self.stage = if self.request_certificate {
            Stage::WaitClientCertificate
        } else {
            Stage::WaitClientKeyExchange
        };
        Ok(())
    }

    fn tls12_server_hello(&self, session_id: &[u8]) -> Vec<u8> {
        let mut hello = Vec::new();
        push_u16(&mut hello, self.version);
        hello.extend_from_slice(&self.server_random);
        hello.extend(with_length(1, session_id));
        push_u16(&mut hello, self.tls12_suite());
        hello.push(0);
        let mut listed = Vec::new();
        if self.renegotiation_info_offered {
            listed.extend(extension(
                EXTENSION_RENEGOTIATION_INFO,
                &with_length(1, &[]),
            ));
        }
        if self.point_formats_offered {
            listed.extend(extension(EXTENSION_EC_POINT_FORMATS, &with_length(1, &[0])));
        }
        if self.ticket_expected {
            listed.extend(extension(EXTENSION_SESSION_TICKET, &[]));
        }
        if !listed.is_empty() {
            hello.extend(with_length(2, &listed));
        }
        handshake_message(SERVER_HELLO, &hello)
    }

    fn read_client_key_exchange(&mut self, message: &[u8], body: &[u8]) -> Result<(), TlsError> {
        let point = Reader::new(body).vector(1)?;
        if point.len() != 32 {
            return Err(failure(alert::DECODE_ERROR, "bad ecpoint"));
        }
        let mut share = [0u8; 32];
        share.copy_from_slice(point);
        self.transcript.extend_from_slice(message);
        let (client, server) = self.enter_tls12_keys(&share);
        self.pending_reading = Some(client);
        self.pending_writing = Some(server);
        self.stage = if self.peer_certificates.is_empty() {
            Stage::WaitClientFinished
        } else {
            Stage::WaitClientCertificateVerify
        };
        Ok(())
    }
}
