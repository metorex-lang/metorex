// AES, as FIPS-197 specifies it, run in CBC and CTR modes for
// OpenSSL::Cipher. In CBC mode the Ruby side keeps the bytes short of a whole
// block and adds and checks the padding, so CBC only ever runs whole blocks.

use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::Object;
use crate::object::{OptionView, View};
use crate::vm::core::VirtualMachine;

const BLOCK_BYTES: usize = 16;

const SUBSTITUTION: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

/// The substitution box run backwards, for decrypting.
fn inverse_substitution() -> [u8; 256] {
    let mut inverse = [0u8; 256];
    for (index, value) in SUBSTITUTION.iter().enumerate() {
        inverse[*value as usize] = index as u8;
    }
    inverse
}

/// Multiplication by x in GF(2^8), with AES's reducing polynomial.
fn times_x(value: u8) -> u8 {
    (value << 1) ^ if value & 0x80 != 0 { 0x1b } else { 0 }
}

/// The round keys a key of 16, 24, or 32 bytes expands to, a block each.
pub(crate) fn expand_key(key: &[u8]) -> Option<Vec<[u8; BLOCK_BYTES]>> {
    let words_in_key = match key.len() {
        16 => 4,
        24 => 6,
        32 => 8,
        _ => return None,
    };
    let rounds = words_in_key + 6;
    let total_words = 4 * (rounds + 1);
    let mut words: Vec<[u8; 4]> = key
        .chunks(4)
        .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]])
        .collect();
    let mut round_constant = 1u8;
    for index in words_in_key..total_words {
        let mut word = words[index - 1];
        if index % words_in_key == 0 {
            word.rotate_left(1);
            for byte in &mut word {
                *byte = SUBSTITUTION[*byte as usize];
            }
            word[0] ^= round_constant;
            round_constant = times_x(round_constant);
        } else if words_in_key > 6 && index % words_in_key == 4 {
            for byte in &mut word {
                *byte = SUBSTITUTION[*byte as usize];
            }
        }
        let earlier = words[index - words_in_key];
        words.push([
            earlier[0] ^ word[0],
            earlier[1] ^ word[1],
            earlier[2] ^ word[2],
            earlier[3] ^ word[3],
        ]);
    }
    Some(
        words
            .chunks(4)
            .map(|four| {
                let mut block = [0u8; BLOCK_BYTES];
                for (column, word) in four.iter().enumerate() {
                    block[column * 4..column * 4 + 4].copy_from_slice(word);
                }
                block
            })
            .collect(),
    )
}

fn add_round_key(state: &mut [u8; BLOCK_BYTES], round_key: &[u8; BLOCK_BYTES]) {
    for (byte, key_byte) in state.iter_mut().zip(round_key) {
        *byte ^= key_byte;
    }
}

/// The inverse of ShiftRows. The state is held column by column, so row
/// `row` of column `column` is byte `column * 4 + row`.
fn unshift_rows(state: &mut [u8; BLOCK_BYTES]) {
    let held = *state;
    for row in 1..4 {
        for column in 0..4 {
            state[column * 4 + row] = held[(column + 4 - row) % 4 * 4 + row];
        }
    }
}

/// Each column times the polynomial {03}x^3 + {01}x^2 + {01}x + {02}, with
/// 2a + 3b + c + d written as a + (a + b + c + d) + 2(a + b).
fn mix_columns(state: &mut [u8; BLOCK_BYTES]) {
    for column in state.chunks_mut(4) {
        let [a, b, c, d] = [column[0], column[1], column[2], column[3]];
        let all = a ^ b ^ c ^ d;
        column[0] = a ^ all ^ times_x(a ^ b);
        column[1] = b ^ all ^ times_x(b ^ c);
        column[2] = c ^ all ^ times_x(c ^ d);
        column[3] = d ^ all ^ times_x(d ^ a);
    }
}

/// The inverse of `mix_columns`: its polynomial is the forward one times
/// {04}x^2 + {05}, so each column takes that factor first.
fn unmix_columns(state: &mut [u8; BLOCK_BYTES]) {
    for column in state.chunks_mut(4) {
        let even = times_x(times_x(column[0] ^ column[2]));
        let odd = times_x(times_x(column[1] ^ column[3]));
        column[0] ^= even;
        column[1] ^= odd;
        column[2] ^= even;
        column[3] ^= odd;
    }
    mix_columns(state);
}

/// SubBytes and MixColumns for one byte at the top of a column: the column
/// {02}s, s, s, {03}s as a big-endian word. The byte at each other row
/// gives the same word rotated right by 8 bits a row.
const ROUND_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut index = 0;
    while index < 256 {
        let substituted = SUBSTITUTION[index];
        let doubled = (substituted << 1) ^ if substituted & 0x80 != 0 { 0x1b } else { 0 };
        let tripled = doubled ^ substituted;
        table[index] = u32::from_be_bytes([doubled, substituted, substituted, tripled]);
        index += 1;
    }
    table
};

fn round_words(round_key: &[u8; BLOCK_BYTES]) -> [u32; 4] {
    std::array::from_fn(|column| {
        u32::from_be_bytes([
            round_key[column * 4],
            round_key[column * 4 + 1],
            round_key[column * 4 + 2],
            round_key[column * 4 + 3],
        ])
    })
}

/// A round of SubBytes, ShiftRows, and MixColumns over the state's columns
/// as words, each output column taking row `row` from the column `row`
/// places along.
fn mixed_round(columns: [u32; 4]) -> [u32; 4] {
    std::array::from_fn(|column| {
        ROUND_TABLE[(columns[column] >> 24) as usize]
            ^ ROUND_TABLE[(columns[(column + 1) % 4] >> 16) as usize & 0xff].rotate_right(8)
            ^ ROUND_TABLE[(columns[(column + 2) % 4] >> 8) as usize & 0xff].rotate_right(16)
            ^ ROUND_TABLE[columns[(column + 3) % 4] as usize & 0xff].rotate_right(24)
    })
}

/// The last round's SubBytes and ShiftRows, which leaves out MixColumns.
fn last_round(columns: [u32; 4]) -> [u32; 4] {
    std::array::from_fn(|column| {
        u32::from_be_bytes([
            SUBSTITUTION[(columns[column] >> 24) as usize],
            SUBSTITUTION[(columns[(column + 1) % 4] >> 16) as usize & 0xff],
            SUBSTITUTION[(columns[(column + 2) % 4] >> 8) as usize & 0xff],
            SUBSTITUTION[columns[(column + 3) % 4] as usize & 0xff],
        ])
    })
}

fn with_round_key(columns: [u32; 4], round_key: &[u8; BLOCK_BYTES]) -> [u32; 4] {
    let key = round_words(round_key);
    std::array::from_fn(|column| columns[column] ^ key[column])
}

pub(crate) fn encrypt_block(block: &mut [u8; BLOCK_BYTES], round_keys: &[[u8; BLOCK_BYTES]]) {
    let rounds = round_keys.len() - 1;
    let mut columns = with_round_key(round_words(block), &round_keys[0]);
    for round_key in &round_keys[1..rounds] {
        columns = with_round_key(mixed_round(columns), round_key);
    }
    columns = with_round_key(last_round(columns), &round_keys[rounds]);
    for (column, word) in columns.iter().enumerate() {
        block[column * 4..column * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
}

fn decrypt_block(
    block: &mut [u8; BLOCK_BYTES],
    round_keys: &[[u8; BLOCK_BYTES]],
    inverse: &[u8; 256],
) {
    let rounds = round_keys.len() - 1;
    add_round_key(block, &round_keys[rounds]);
    for round in (0..rounds).rev() {
        unshift_rows(block);
        for byte in block.iter_mut() {
            *byte = inverse[*byte as usize];
        }
        add_round_key(block, &round_keys[round]);
        if round != 0 {
            unmix_columns(block);
        }
    }
}

/// Run whole blocks of `data` through AES in CBC mode from `chain`, the
/// initialization vector or the block before, answering the output and the
/// block the next call chains from.
pub(crate) fn cbc(
    key: &[u8],
    chain: &[u8],
    data: &[u8],
    encrypting: bool,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let round_keys = expand_key(key)?;
    if chain.len() != BLOCK_BYTES || !data.len().is_multiple_of(BLOCK_BYTES) {
        return None;
    }
    let inverse = inverse_substitution();
    let mut previous = [0u8; BLOCK_BYTES];
    previous.copy_from_slice(chain);
    let mut output = Vec::with_capacity(data.len());
    for chunk in data.chunks(BLOCK_BYTES) {
        let mut block = [0u8; BLOCK_BYTES];
        block.copy_from_slice(chunk);
        if encrypting {
            add_round_key(&mut block, &previous);
            encrypt_block(&mut block, &round_keys);
            previous = block;
        } else {
            decrypt_block(&mut block, &round_keys, &inverse);
            add_round_key(&mut block, &previous);
            previous.copy_from_slice(chunk);
        }
        output.extend_from_slice(&block);
    }
    Some((output, previous.to_vec()))
}

/// Runs `data` through AES in CTR mode from the block `counter`, answering the
/// output, the counter of the block after the last one used, and the bytes of
/// the last block's keystream that `data` left unused. The counter steps in
/// its last `counting_bytes` bytes, all 16 in CTR mode and 4 in GCM.
fn ctr(
    key: &[u8],
    counter: &[u8],
    data: &[u8],
    counting_bytes: usize,
) -> Option<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let round_keys = expand_key(key)?;
    if counter.len() != BLOCK_BYTES {
        return None;
    }
    let mut current = [0u8; BLOCK_BYTES];
    current.copy_from_slice(counter);
    let mut output = Vec::with_capacity(data.len());
    let mut unused = Vec::new();
    for chunk in data.chunks(BLOCK_BYTES) {
        let mut keystream = current;
        encrypt_block(&mut keystream, &round_keys);
        output.extend(
            chunk
                .iter()
                .zip(keystream.iter())
                .map(|(byte, key)| byte ^ key),
        );
        unused = keystream[chunk.len()..].to_vec();
        for byte in current.iter_mut().rev().take(counting_bytes) {
            *byte = byte.wrapping_add(1);
            if *byte != 0 {
                break;
            }
        }
    }
    Some((output, current.to_vec(), unused))
}

/// The product of two elements of GCM's field, GF(2^128), with the bits of
/// each block read from the first byte's high bit.
fn gcm_multiply(left: u128, right: u128) -> u128 {
    const REDUCTION: u128 = 0xe1 << 120;
    let mut product = 0u128;
    let mut shifted = right;
    for bit in 0..128 {
        if (left >> (127 - bit)) & 1 == 1 {
            product ^= shifted;
        }
        shifted = if shifted & 1 == 1 {
            (shifted >> 1) ^ REDUCTION
        } else {
            shifted >> 1
        };
    }
    product
}

/// GHASH under `hash_key` over `data`, whose length is a whole number of
/// blocks, continued from `state`.
fn ghash(hash_key: &[u8], state: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let hash_key = u128::from_be_bytes(hash_key.try_into().ok()?);
    let mut sum = u128::from_be_bytes(state.try_into().ok()?);
    if !data.len().is_multiple_of(BLOCK_BYTES) {
        return None;
    }
    for chunk in data.chunks(BLOCK_BYTES) {
        sum = gcm_multiply(sum ^ u128::from_be_bytes(chunk.try_into().ok()?), hash_key);
    }
    Some(sum.to_be_bytes().to_vec())
}

impl VirtualMachine {
    /// `OpenSSL.__aes_ctr__(key, counter, data, counting_bytes = 16)` answers
    /// the output, the next counter, and the unused keystream, as a triple.
    pub(crate) fn aes_ctr(
        &mut self,
        arguments: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        let (Some(View::String(key)), Some(View::String(counter)), Some(View::String(data))) = (
            arguments.first().view(),
            arguments.get(1).view(),
            arguments.get(2).view(),
        ) else {
            return Err(crate::vm::errors::argument_count_error(
                crate::vm::errors::Arity::Exact(3),
                arguments.len(),
                position,
            ));
        };
        let counting_bytes = match arguments.get(3).view() {
            Some(View::Int(width)) if (1..=16).contains(&width) => width as usize,
            _ => BLOCK_BYTES,
        };
        let Some((output, next, unused)) = ctr(
            &key.bytes(),
            &counter.bytes(),
            &data.bytes(),
            counting_bytes,
        ) else {
            return Err(MetorexError::runtime_error(
                "AES runs a key of 16, 24, or 32 bytes from a counter of one block".to_string(),
                crate::vm::utils::position_to_location(position),
            ));
        };
        Ok(Object::array(vec![
            super::pack_format::bytes_to_string(&output),
            super::pack_format::bytes_to_string(&next),
            super::pack_format::bytes_to_string(&unused),
        ]))
    }

    /// `OpenSSL.__aes_cbc__(key, chain, data, encrypting)` answers the output
    /// of whole blocks and the block the next call chains from, as a pair.
    pub(crate) fn aes_cbc(
        &mut self,
        arguments: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        let (Some(View::String(key)), Some(View::String(chain)), Some(View::String(data))) = (
            arguments.first().view(),
            arguments.get(1).view(),
            arguments.get(2).view(),
        ) else {
            return Err(crate::vm::errors::argument_count_error(
                crate::vm::errors::Arity::Exact(4),
                arguments.len(),
                position,
            ));
        };
        let encrypting = arguments.get(3).is_some_and(crate::vm::utils::is_truthy);
        let Some((output, next)) = cbc(&key.bytes(), &chain.bytes(), &data.bytes(), encrypting)
        else {
            return Err(MetorexError::runtime_error(
                "AES runs a key of 16, 24, or 32 bytes over whole blocks".to_string(),
                crate::vm::utils::position_to_location(position),
            ));
        };
        Ok(Object::array(vec![
            super::pack_format::bytes_to_string(&output),
            super::pack_format::bytes_to_string(&next),
        ]))
    }

    /// `OpenSSL.__ghash__(hash_key, state, data)` answers GHASH over `data`,
    /// whole blocks, continued from the block `state`.
    pub(crate) fn gcm_ghash(
        &mut self,
        arguments: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        let (Some(View::String(hash_key)), Some(View::String(state)), Some(View::String(data))) = (
            arguments.first().view(),
            arguments.get(1).view(),
            arguments.get(2).view(),
        ) else {
            return Err(crate::vm::errors::argument_count_error(
                crate::vm::errors::Arity::Exact(3),
                arguments.len(),
                position,
            ));
        };
        let Some(sum) = ghash(&hash_key.bytes(), &state.bytes(), &data.bytes()) else {
            return Err(MetorexError::runtime_error(
                "GHASH runs a key and state of one block over whole blocks".to_string(),
                crate::vm::utils::position_to_location(position),
            ));
        };
        Ok(super::pack_format::bytes_to_string(&sum))
    }

    /// `OpenSSL.__aes_block__(key, block)` answers one block encrypted.
    pub(crate) fn aes_block(
        &mut self,
        arguments: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        let (Some(View::String(key)), Some(View::String(block))) =
            (arguments.first().view(), arguments.get(1).view())
        else {
            return Err(crate::vm::errors::argument_count_error(
                crate::vm::errors::Arity::Exact(2),
                arguments.len(),
                position,
            ));
        };
        let (Some(round_keys), Ok(mut held)) = (
            expand_key(&key.bytes()),
            <[u8; BLOCK_BYTES]>::try_from(&block.bytes()[..]),
        ) else {
            return Err(MetorexError::runtime_error(
                "AES runs a key of 16, 24, or 32 bytes over one block".to_string(),
                crate::vm::utils::position_to_location(position),
            ));
        };
        encrypt_block(&mut held, &round_keys);
        Ok(super::pack_format::bytes_to_string(&held))
    }
}
